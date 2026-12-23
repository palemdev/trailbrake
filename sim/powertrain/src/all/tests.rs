use super::friction::{solve, Hold, Joint, JOINTS};
use super::*;

const DT: f64 = 0.001;
const RADIUS: f64 = 0.3;
const MASS: f64 = 1000.0;

fn car() -> PowertrainParams {
    let torque = vec![
        (0.0, 60.0),
        (105.0, 120.0),
        (210.0, 160.0),
        (315.0, 185.0),
        (420.0, 200.0),
        (525.0, 208.0),
        (630.0, 208.0),
        (735.0, 202.0),
        (785.0, 190.0),
        (840.0, 165.0),
    ];
    PowertrainParams {
        torque: Lut::new(torque).unwrap(),
        engine_braking: Lut::new(vec![(0.0, 12.0), (105.0, 15.0), (420.0, 28.0), (785.0, 45.0)]).unwrap(),
        engine_inertia: 0.12,
        cylinders: 4,
        idle_speed: 95.0,
        speed_limit: 785.0,
        clutch_capacity: 320.0,
        gear_ratios: vec![3.13, 2.05, 1.48, 1.16, 0.97, 0.81],
        reverse_ratio: 3.1,
        final_ratio: 4.1,
        efficiency: 0.93,
        shift_time: 0.08,
        differential_preload: 60.0,
        differential_ramp: 0.35,
        differential_coast_ramp: 0.2,
        brake_torque: 4200.0,
        brake_bias: 0.68,
        wheel_inertia: 0.9,
    }
}

fn pedals(throttle: f64, brake: f64) -> PowertrainInput {
    PowertrainInput { throttle, throttle_cap: 1.0, brake: [brake; 4], shift_up: 0, shift_down: 0, ground_torque: [0.0; 4], rolling_limit: [0.0; 4], road_spin: 0.0, dt: DT }
}

fn in_gear(params: &PowertrainParams, gear: i32, cage: f64) -> PowertrainState {
    let speed = cage * gearbox::ratio(params, gear);
    PowertrainState { gear, next_gear: gear, engine_speed: speed, wheel_spin: [cage; 4], ..initial(params) }
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn energy(params: &PowertrainParams, state: &PowertrainState) -> f64 {
    let mut sum = 0.5 * params.engine_inertia * state.engine_speed * state.engine_speed;
    for spin in state.wheel_spin {
        sum += 0.5 * params.wheel_inertia * spin * spin;
    }
    sum
}

/// Runs with a dynamometer that holds the rear wheels at `cage`, until all is steady.
fn on_dyno(params: &PowertrainParams, gear: i32, cage: f64, throttle: f64) -> (PowertrainState, PowertrainOutput) {
    let mut state = in_gear(params, gear, cage);
    let mut input = pedals(throttle, 0.0);
    let mut out = step(params, &mut state, &input);
    for _ in 0..3000 {
        for i in 2..4 {
            input.ground_torque[i] = -out.drive_torque[i] + 50.0 * (cage - state.wheel_spin[i]);
        }
        out = step(params, &mut state, &input);
    }
    (state, out)
}

/// Rolls a car along a straight line on tyres that slip in proportion to force, up to `grip`.
struct Road {
    speed: f64,
    distance: f64,
    grip: [f64; 4],
    slope: f64,
}

fn roll(params: &PowertrainParams, state: &mut PowertrainState, road: &mut Road, input: &PowertrainInput) -> PowertrainOutput {
    let mut input = *input;
    let mut push = -MASS * 9.81 * road.slope;
    for i in 0..4 {
        let slide = state.wheel_spin[i] * RADIUS - road.speed;
        let force = clamp(4000.0 * slide, -road.grip[i], road.grip[i]);
        input.ground_torque[i] = -force * RADIUS;
        push += force;
    }
    let out = step(params, state, &input);
    road.speed += DT * push / MASS;
    road.distance += DT * road.speed;
    out
}

fn dry(speed: f64) -> Road {
    Road { speed, distance: 0.0, grip: [2700.0, 2700.0, 3000.0, 3000.0], slope: 0.0 }
}

#[test]
fn parameters_are_checked() {
    assert!(car().is_valid());
    assert!(!PowertrainParams { wheel_inertia: 0.0, ..car() }.is_valid());
    assert!(!PowertrainParams { gear_ratios: vec![], ..car() }.is_valid());
    assert!(!PowertrainParams { gear_ratios: vec![2.0, 3.0], ..car() }.is_valid());
    assert!(!PowertrainParams { efficiency: f64::NAN, ..car() }.is_valid());
    assert!(!PowertrainParams { torque: Lut::new(vec![(0.0, 100.0), (500.0, -1.0)]).unwrap(), ..car() }.is_valid());
}

#[test]
fn engine_idles_and_does_not_creep() {
    let params = car();
    // From a rev in neutral, and from a dip.
    for speed in [400.0, 60.0] {
        let mut state = PowertrainState { engine_speed: speed, gear: 0, next_gear: 0, ..initial(&params) };
        for _ in 0..5_000 {
            step(&params, &mut state, &pedals(0.0, 0.0));
        }
        assert!(near(state.engine_speed, 95.0, 0.5) && !state.is_stalled);
    }
    let mut state = initial(&params);
    let before = state;
    for _ in 0..60_000 {
        let out = step(&params, &mut state, &pedals(0.0, 0.0));
        assert_eq!(out.clutch_torque, 0.0);
    }
    assert_eq!(state.wheel_spin, before.wheel_spin);
}

#[test]
fn dyno_shows_the_torque_curve_and_the_gearing() {
    let params = car();
    let mut best_power: f64 = 0.0;
    for (gear, overall) in [(1, 3.13 * 4.1), (3, 1.48 * 4.1), (6, 0.81 * 4.1), (-1, -3.1 * 4.1)] {
        for speed in [250.0, 420.0, 600.0, 735.0] {
            let (state, out) = on_dyno(&params, gear, speed / overall, 1.0);
            let engine = params.torque.at(speed);
            let shafts = out.drive_torque[2] + out.drive_torque[3];
            assert!(near(state.engine_speed, speed, 1e-3 * speed), "{gear} {speed} {}", state.engine_speed);
            assert!(near(out.clutch_torque, engine, 0.5), "{gear} {speed} {}", out.clutch_torque);
            assert!(near(shafts, 0.93 * overall * engine, 0.01 * shafts.abs()), "{gear} {speed} {shafts}");
            assert!(near(out.drive_torque[2], out.drive_torque[3], 1e-6));
            best_power = best_power.max(out.clutch_torque * state.engine_speed);
        }
    }
    // 200 hp.
    assert!(near(best_power, 149_100.0, 1_500.0), "{best_power}");
}

#[test]
fn closed_throttle_brakes_the_wheels_through_the_losses() {
    let params = car();
    let (_, out) = on_dyno(&params, 3, 420.0 / (1.48 * 4.1), 0.0);
    let shafts = out.drive_torque[2] + out.drive_torque[3];
    assert!(near(out.clutch_torque, -28.0, 0.1));
    assert!(near(shafts, -28.0 * 1.48 * 4.1 * 1.07, 1.0), "{shafts}");
}

#[test]
fn limiter_holds_the_engine_in_every_gear() {
    let params = car();
    for gear in 1..7 {
        let mut state = in_gear(&params, gear, 60.0);
        state.engine_speed = 700.0;
        state.wheel_spin = [700.0 / gearbox::ratio(&params, gear); 4];
        for _ in 0..8_000 {
            step(&params, &mut state, &pedals(1.0, 0.0));
        }
        let expected = 785.0 / (params.gear_ratios[(gear - 1) as usize] * 4.1);
        assert!(near(state.wheel_spin[2], expected, 0.01 * expected), "{gear} {}", state.wheel_spin[2]);
        let before = state;
        step(&params, &mut state, &pedals(1.0, 0.0));
        assert!(near(state.engine_speed, before.engine_speed, 1e-6));
    }
}

/// With the clutch locked, engine and wheels turn as one inertia.
#[test]
fn acceleration_matches_the_effective_inertia() {
    let params = PowertrainParams { efficiency: 1.0, ..car() };
    for gear in [1, 2, 6] {
        let ratio = gearbox::ratio(&params, gear);
        let mut state = in_gear(&params, gear, 420.0 / ratio);
        let input = PowertrainInput { ground_torque: [0.0, 0.0, -300.0, -300.0], ..pedals(1.0, 0.0) };
        let before = state;
        step(&params, &mut state, &input);
        let inertia = 2.0 * 0.9 + 0.12 * ratio * ratio;
        let expected = (200.0 * ratio - 600.0) / inertia;
        assert!(near((state.wheel_spin[2] - before.wheel_spin[2]) / DT, expected, 1e-4 * expected.abs()));
        assert!(near(state.engine_speed, state.wheel_spin[3] * ratio, 1e-6));
    }
}

#[test]
fn brakes_split_by_the_bias_and_oppose_the_spin() {
    let params = car();
    let mut state = PowertrainState { gear: 0, next_gear: 0, wheel_spin: [50.0, 50.0, 50.0, 50.0], ..initial(&params) };
    let out = step(&params, &mut state, &pedals(0.0, 0.5));
    assert!(near(out.brake_torque[0], -0.5 * 4200.0 * 0.68 / 2.0, 1e-6));
    assert!(near(out.brake_torque[3], -0.5 * 4200.0 * 0.32 / 2.0, 1e-6));
    assert!(near(state.wheel_spin[0], 50.0 - DT * 714.0 / 0.9, 1e-9));
    state.wheel_spin = [-50.0; 4];
    assert!(step(&params, &mut state, &pedals(0.0, 0.5)).brake_torque[1] > 700.0);
}

#[test]
fn each_brake_has_its_own_pedal() {
    let params = car();
    let mut state = PowertrainState { gear: 0, next_gear: 0, wheel_spin: [50.0; 4], ..initial(&params) };
    let input = PowertrainInput { brake: [0.0, 0.5, 1.0, 0.25], ..pedals(0.0, 0.0) };
    let out = step(&params, &mut state, &input);
    let (front, rear) = (4200.0 * 0.68 / 2.0, 4200.0 * 0.32 / 2.0);
    assert!(out.brake_torque[0] == 0.0 && near(out.brake_torque[1], -0.5 * front, 1e-6));
    // The differential's preload hands some torque from one to the other, but no brake gives more than it has.
    assert!(near(out.brake_torque[2], -rear, 1e-6) && near(out.brake_torque[3], -0.25 * rear, 1e-6));
}

/// Traction control may take the engine's push, but not make it brake, and leaves the shifts and the starter alone.
#[test]
fn a_cap_on_the_throttle_only_takes_push_away() {
    let params = car();
    let pull = |state: PowertrainState, throttle: f64, throttle_cap: f64| {
        let mut state = state;
        let out = step(&params, &mut state, &PowertrainInput { throttle_cap, ..pedals(throttle, 0.0) });
        (out.drive_torque[2] + out.drive_torque[3], state)
    };
    // Free wheels get only the little that turns them faster.
    let rolling = in_gear(&params, 2, 60.0);
    let (open, all) = pull(rolling, 1.0, 1.0);
    let (half, _) = pull(rolling, 1.0, 0.5);
    let (none, _) = pull(rolling, 1.0, 0.0);
    let (lifted, _) = pull(rolling, 0.0, 1.0);
    assert!(open > 2.0 * half && half > none + 100.0);
    assert!(none.abs() < 1.0 && lifted < -30.0);
    // A clutch that slips at a launch passes on less too, and not what the flywheel could give.
    let launching = PowertrainState { engine_speed: 400.0, ..initial(&params) };
    let (free, held) = (pull(launching, 1.0, 1.0).0, pull(launching, 1.0, 0.3).0);
    assert!(free > 500.0 && held < 0.5 * free);
    // One above the pedal changes nothing.
    assert!(pull(rolling, 0.4, 1.0).1 == pull(rolling, 0.4, 0.7).1);
    assert!(all.gear == 2);
    // A stalled engine starts all the same.
    let mut stalled = PowertrainState { engine_speed: 0.0, is_stalled: true, ..initial(&params) };
    for _ in 0..2000 {
        step(&params, &mut stalled, &PowertrainInput { throttle_cap: 0.0, ..pedals(1.0, 0.0) });
    }
    assert!(!stalled.is_stalled);
}

#[test]
fn locked_wheel_holds_until_the_ground_is_stronger() {
    let params = car();
    let mut state = initial(&params);
    let mut input = pedals(0.0, 0.5);
    input.ground_torque = [600.0, -600.0, 300.0, -300.0];
    for _ in 0..10_000 {
        let out = step(&params, &mut state, &input);
        for i in 0..4 {
            assert!(state.wheel_spin[i].abs() < 1e-8);
        }
        assert!(near(out.brake_torque[0], -600.0, 1e-6) && near(out.brake_torque[1], 600.0, 1e-6));
        for i in 2..4 {
            // The differential may carry some, but nothing is left over.
            assert!(near(out.brake_torque[i] + out.drive_torque[i], -input.ground_torque[i], 1e-3));
        }
    }
    input.ground_torque = [800.0, 0.0, 0.0, 0.0];
    let out = step(&params, &mut state, &input);
    assert!(near(out.brake_torque[0], -714.0, 1e-9));
    assert!(near(state.wheel_spin[0], DT * 86.0 / 0.9, 1e-9));
}

#[test]
fn rolling_resistance_holds_a_wheel_and_lets_it_go() {
    let params = car();
    let neutral = PowertrainState { gear: 0, next_gear: 0, ..initial(&params) };
    let mut input = PowertrainInput { rolling_limit: [10.0; 4], ..pedals(0.0, 0.0) };
    // The rear wheels turn as one, since the differential holds them together.
    input.ground_torque = [9.9, -9.9, 9.9, 9.9];
    let mut state = neutral;
    for _ in 0..1_000 {
        let out = step(&params, &mut state, &input);
        // Nothing reaches the uprights.
        assert!(out.brake_torque == [0.0; 4] && out.drive_torque[2].abs() < 1e-6);
    }
    for wheel in 0..4 {
        assert!(state.wheel_spin[wheel].abs() < 1e-8);
    }
    input.ground_torque = [12.0, -12.0, 12.0, 12.0];
    step(&params, &mut state, &input);
    for wheel in 0..4 {
        let expected = if wheel == 1 { -DT * 2.0 / 0.9 } else { DT * 2.0 / 0.9 };
        assert!(near(state.wheel_spin[wheel], expected, 1e-8));
    }
    // Against a wheel that turns, all of it acts, in either direction.
    input.ground_torque = [0.0; 4];
    for spin in [20.0, -20.0] {
        state = PowertrainState { wheel_spin: [spin; 4], ..neutral };
        step(&params, &mut state, &input);
        for wheel in 0..4 {
            assert!(near(state.wheel_spin[wheel], spin - spin.signum() * DT * 10.0 / 0.9, 1e-9));
        }
    }
}

#[test]
fn rolling_resistance_adds_to_the_brakes_only_when_they_give_all() {
    let params = car();
    let neutral = PowertrainState { gear: 0, next_gear: 0, ..initial(&params) };
    let mut input = PowertrainInput { rolling_limit: [10.0; 4], ..pedals(0.0, 0.1) };
    // The brakes give 142.8 N m in front and 67.2 N m at the rear.
    input.ground_torque = [100.0, 150.0, 60.0, 70.0];
    let mut state = neutral;
    let out = step(&params, &mut state, &input);
    for wheel in 0..4 {
        assert!(state.wheel_spin[wheel].abs() < 1e-8);
    }
    assert!(near(out.brake_torque[0], -100.0, 1e-6) && near(out.brake_torque[1], -142.8, 1e-6));
    state = PowertrainState { wheel_spin: [30.0; 4], ..neutral };
    input.ground_torque = [0.0; 4];
    let out = step(&params, &mut state, &input);
    assert!(near(out.brake_torque[1], -142.8, 1e-9) && near(out.brake_torque[3], -67.2, 1e-6));
    assert!(near(state.wheel_spin[1], 30.0 - DT * 152.8 / 0.9, 1e-9));
    assert!(near(state.wheel_spin[3], 30.0 - DT * 77.2 / 0.9, 1e-8));
}

#[test]
fn car_stands_on_a_slope_and_brakes_to_rest() {
    let params = car();
    let mut state = in_gear(&params, 4, 100.0);
    let mut road = Road { slope: 0.1, ..dry(30.0) };
    let mut least: f64 = 0.0;
    for _ in 0..6_000 {
        roll(&params, &mut state, &mut road, &pedals(0.0, 1.0));
        least = least.min(road.speed);
    }
    assert!(!state.is_stalled && near(state.engine_speed, 95.0, 1.0));
    assert!(least > -0.1);
    // Only the viscous stand-in for the tyre lets it creep, at 981 N over 4 x 4000 N s/m.
    for _ in 0..1_000 {
        let before = road.speed;
        roll(&params, &mut state, &mut road, &pedals(0.0, 1.0));
        assert!(near(road.speed, before, 1e-9) && near(road.speed, -981.0 / 16_000.0, 1e-6));
        assert!(state.wheel_spin[0] == 0.0 && state.wheel_spin[2].abs() < 1e-8);
    }
}

#[test]
fn differential_sends_torque_to_the_wheel_with_grip() {
    let params = car();
    let mut state = in_gear(&params, 2, 20.0);
    let mut last = [0.0; 4];
    // The right wheel is on ice, and a dynamometer holds the left one.
    for _ in 0..1_500 {
        let mut input = pedals(0.6, 0.0);
        input.ground_torque[2] = -last[2] + 50.0 * (20.0 - state.wheel_spin[2]);
        last = step(&params, &mut state, &input).drive_torque;
    }
    assert!(state.wheel_spin[3] > state.wheel_spin[2] + 1.0);
    // It gives the left one more, by the preload and the ramp.
    let sum = last[2] + last[3];
    let difference = last[2] - last[3];
    assert!(near(difference, 60.0 + 0.35 * sum / 0.93, 0.005 * difference), "{difference} {sum}");
}

/// The cage pushes the ramps' other faces when the engine brakes, and when it drives in reverse.
#[test]
fn differential_locks_less_against_a_backward_torque() {
    let params = car();
    let mut seen = [0.0; 2];
    for (i, gear) in [2, -1].into_iter().enumerate() {
        let cage = 420.0 / gearbox::ratio(&params, gear);
        let mut state = in_gear(&params, gear, cage);
        let mut last = [0.0; 4];
        for _ in 0..1_500 {
            let mut input = pedals(if gear > 0 { 0.0 } else { 0.8 }, 0.0);
            // The right wheel meets no resistance, but the left one is held a little slower.
            input.ground_torque[2] = -last[2] + 50.0 * (cage - 4.0 - state.wheel_spin[2]);
            input.ground_torque[3] = -last[3] + 50.0 * (cage + 4.0 - state.wheel_spin[3]);
            last = step(&params, &mut state, &input).drive_torque;
        }
        assert!(state.wheel_spin[3] > state.wheel_spin[2] + 7.0);
        let sum = last[2] + last[3];
        // The losses take from what drives, and add to what brakes.
        let cage_torque = if gear > 0 { sum / 1.07 } else { sum / 0.93 };
        assert!(cage_torque < -100.0, "{cage_torque}");
        let expected = 60.0 - 0.2 * cage_torque;
        assert!(near(last[2] - last[3], expected, 0.001 * expected), "{gear}: {last:?}, {expected}");
        seen[i] = last[2] - last[3];
    }
    assert!(seen[1] > seen[0]);
}

/// With nothing on the wheels but their inertia, the clutch torque is far from the engine's, which the
/// first pass assumes.
#[test]
fn differential_limit_holds_without_a_load() {
    let params = car();
    let mut state = in_gear(&params, 1, 30.0);
    state.wheel_spin = [0.0, 0.0, 20.0, 40.0];
    let out = step(&params, &mut state, &pedals(1.0, 0.0));
    let sum = out.drive_torque[2] + out.drive_torque[3];
    let expected = 60.0 + 0.35 * sum / 0.93;
    let difference = out.drive_torque[2] - out.drive_torque[3];
    assert!(near(difference, expected, 0.01 * expected), "{difference} {expected}");
}

#[test]
fn differential_turns_as_one_until_it_breaks_away() {
    let params = car();
    let mut state = PowertrainState { gear: 0, next_gear: 0, wheel_spin: [30.0; 4], ..initial(&params) };
    let mut input = pedals(0.0, 0.0);
    input.ground_torque = [0.0, 0.0, 29.0, -29.0];
    step(&params, &mut state, &input);
    assert!(near(state.wheel_spin[2], state.wheel_spin[3], 1e-6));
    input.ground_torque = [0.0, 0.0, 40.0, -40.0];
    let out = step(&params, &mut state, &input);
    // The preload is the difference between the shafts, so each gets half.
    assert!(near(out.drive_torque[2], -30.0, 1e-6) && near(out.drive_torque[3], 30.0, 1e-6));
    assert!(near(state.wheel_spin[2] - state.wheel_spin[3], 2.0 * DT * 10.0 / 0.9, 1e-6));
}

#[test]
fn shifts_take_their_time_and_queue_one() {
    let params = car();
    let mut state = in_gear(&params, 1, 30.0);
    let mut input = pedals(1.0, 0.0);
    input.shift_up = 1;
    let out = step(&params, &mut state, &input);
    assert!(state.gear == 1 && state.next_gear == 2 && out.clutch_torque == 0.0);
    for i in 1..80 {
        // Two more requests come during the shift. The second is dropped.
        input.shift_up = if i > 40 { 3 } else if i > 20 { 2 } else { 1 };
        step(&params, &mut state, &input);
        assert!(state.gear == 1);
    }
    step(&params, &mut state, &input);
    assert!(state.gear == 2 && state.next_gear == 3 && state.queued_shift == 0);
    for _ in 0..80 {
        step(&params, &mut state, &input);
    }
    assert!(state.gear == 3 && state.next_gear == 3 && state.shift_left == 0.0);
    for _ in 0..500 {
        step(&params, &mut state, &input);
    }
    assert!(state.gear == 3);
}

#[test]
fn shift_counters_wrap() {
    let params = car();
    let mut state = PowertrainState { seen_up: u32::MAX, seen_down: u32::MAX, ..in_gear(&params, 2, 20.0) };
    let mut input = pedals(0.0, 0.0);
    input.shift_up = 0;
    input.shift_down = u32::MAX;
    step(&params, &mut state, &input);
    assert!(state.next_gear == 3 && state.queued_shift == 0);
    // From MAX to 1 is two requests.
    let mut state = PowertrainState { seen_down: u32::MAX, ..in_gear(&params, 3, 10.0) };
    let input = PowertrainInput { shift_down: 1, ..pedals(0.0, 0.0) };
    for _ in 0..200 {
        step(&params, &mut state, &input);
    }
    assert!(state.gear == 1 && state.next_gear == 1);
}

#[test]
fn gears_run_from_reverse_to_top() {
    let params = car();
    let mut state = initial(&params);
    let mut input = pedals(0.0, 0.0);
    for expected in [0, -1, -1] {
        input.shift_down += 1;
        for _ in 0..100 {
            step(&params, &mut state, &input);
        }
        assert_eq!(state.gear, expected);
    }
    for expected in [0, 1, 2, 3, 4, 5, 6, 6] {
        input.shift_up += 1;
        for _ in 0..100 {
            step(&params, &mut state, &input);
        }
        assert_eq!(state.gear, expected);
    }
    // At speed, neither a gear that would over-rev the engine nor reverse goes in.
    let mut state = in_gear(&params, 3, 120.0);
    step(&params, &mut state, &PowertrainInput { shift_down: 1, ..pedals(0.0, 0.0) });
    assert_eq!(state.next_gear, 3);
    let mut state = in_gear(&params, 0, 20.0);
    step(&params, &mut state, &PowertrainInput { shift_down: 1, ..pedals(0.0, 0.0) });
    assert_eq!(state.next_gear, 0);
    // One downshift too many stays in first gear, also with the rear wheels locked.
    let mut state = in_gear(&params, 2, 60.0);
    for _ in 0..200 {
        step(&params, &mut state, &PowertrainInput { shift_down: 2, ..pedals(0.0, 0.0) });
    }
    assert!(state.gear == 1 && state.next_gear == 1);
    let mut state = PowertrainState { wheel_spin: [40.0, 40.0, 0.0, 0.0], ..in_gear(&params, 1, 0.0) };
    step(&params, &mut state, &PowertrainInput { shift_down: 1, ..pedals(0.0, 0.0) });
    assert_eq!(state.next_gear, 1);
}

#[test]
fn throttle_is_blipped_down_and_cut_up() {
    let params = car();
    for (gear, up, down) in [(4, 0, 1), (3, 1, 0)] {
        let mut state = in_gear(&params, gear, 75.0);
        let start = state.engine_speed;
        // The driver does the opposite.
        let input = PowertrainInput { shift_up: up, shift_down: down, ..pedals(up as f64, 0.0) };
        while state.next_gear == state.gear {
            step(&params, &mut state, &input);
        }
        while state.next_gear != state.gear {
            step(&params, &mut state, &input);
        }
        if down == 1 {
            let wanted = 75.0 * gearbox::ratio(&params, 3);
            assert!(near(state.engine_speed, wanted, 0.05 * wanted), "{} {wanted}", state.engine_speed);
        } else {
            assert!(state.engine_speed < start - 15.0);
        }
    }
}

#[test]
fn stalled_engine_stops_and_starts_again() {
    let params = car();
    let mut state = PowertrainState { engine_speed: 30.0, ..initial(&params) };
    step(&params, &mut state, &pedals(0.0, 0.0));
    assert!(state.is_stalled);
    for _ in 0..1_000 {
        step(&params, &mut state, &pedals(0.0, 0.0));
    }
    assert!(state.is_stalled && state.engine_speed == 0.0);
    // It doesn't hold the wheels.
    state.wheel_spin = [10.0; 4];
    assert!(step(&params, &mut state, &pedals(0.0, 0.0)).clutch_torque == 0.0);
    state.wheel_spin = [0.0; 4];
    let mut time = 0.0;
    while state.is_stalled && time < 2.0 {
        step(&params, &mut state, &pedals(0.2, 1.0));
        time += DT;
    }
    assert!(time > 0.1 && time < 0.6, "{time}");
    for _ in 0..1_000 {
        step(&params, &mut state, &pedals(0.0, 1.0));
    }
    assert!(!state.is_stalled && near(state.engine_speed, 95.0, 1.0));
}

#[test]
fn hard_braking_in_any_gear_does_not_stall() {
    let params = car();
    for gear in [1, 3, 6, -1] {
        let ratio = gearbox::ratio(&params, gear);
        let mut state = in_gear(&params, gear, 600.0 / ratio);
        for _ in 0..3_000 {
            step(&params, &mut state, &pedals(0.0, 1.0));
            assert!(!state.is_stalled && state.engine_speed > 60.0);
        }
        assert!(state.wheel_spin[2].abs() < 1e-8);
    }
}

#[test]
fn car_launches_and_changes_up_to_speed() {
    let params = car();
    let mut state = initial(&params);
    let mut road = dry(0.0);
    let mut input = pedals(1.0, 0.0);
    let mut time = 0.0;
    while road.speed < 100.0 / 3.6 && time < 20.0 {
        if state.engine_speed > 760.0 && state.gear == state.next_gear && state.gear < 6 {
            input.shift_up += 1;
        }
        roll(&params, &mut state, &mut road, &input);
        time += DT;
        assert!(!state.is_stalled);
    }
    // At best 6000 N of grip, or 149 kW less losses. Both give over 4.6 s together.
    assert!(time > 4.6 && time < 6.5, "{time}");
}

/// The flywheel's surplus must not reach the tyres, at a launch or after an upshift.
#[test]
fn clutch_passes_on_no_more_than_the_engine_makes() {
    let params = car();
    let mut state = initial(&params);
    let mut road = dry(0.0);
    let mut input = pedals(1.0, 0.0);
    let mut slipped = [0.0; 7];
    for _ in 0..8_000 {
        if state.engine_speed > 760.0 && state.gear == state.next_gear && state.gear < 6 {
            input.shift_up += 1;
        }
        let before = state;
        let out = roll(&params, &mut state, &mut road, &input);
        let gear = state.gear;
        let lead = before.engine_speed - 0.5 * (before.wheel_spin[2] + before.wheel_spin[3]) * gearbox::ratio(&params, gear);
        if lead > 10.0 && before.gear == gear && gear == state.next_gear {
            slipped[gear as usize] += DT;
            let made = params.torque.at(before.engine_speed);
            assert!(out.clutch_torque <= made + 1e-6, "gear {gear}: {} of {made}", out.clutch_torque);
        }
    }
    // It takes a second at the launch, and a quarter of one after a shift.
    assert!(slipped[1] > 0.3 && slipped[1] < 1.5, "{}", slipped[1]);
    assert!(slipped[2] > 0.0 && slipped[2] < 0.25 && slipped[3] < 0.25, "{} {}", slipped[2], slipped[3]);
    assert!(state.gear >= 3);
}

#[test]
fn clutch_stays_closed_at_low_revs() {
    let params = car();
    let ratio = gearbox::ratio(&params, 3);
    let (state, out) = on_dyno(&params, 3, 150.0 / ratio, 1.0);
    assert!(near(state.engine_speed, 150.0, 0.5), "{}", state.engine_speed);
    assert!(near(out.clutch_torque, params.torque.at(150.0), 0.5), "{}", out.clutch_torque);
}

#[test]
fn slow_engine_is_pulled_up_gently() {
    let params = car();
    let mut state = in_gear(&params, 3, 70.0);
    state.engine_speed = params.idle_speed;
    let mut road = dry(70.0 * RADIUS);
    let mut time = 0.0;
    while state.engine_speed < state.wheel_spin[2] * gearbox::ratio(&params, 3) - 10.0 && time < 2.0 {
        let out = roll(&params, &mut state, &mut road, &pedals(0.0, 0.0));
        assert!(out.clutch_torque <= 0.0 && out.clutch_torque >= -96.0 - 1e-9, "{}", out.clutch_torque);
        time += DT;
    }
    assert!(time > 0.2 && time < 0.8, "{time}");
}

#[test]
fn reverse_drives_backwards() {
    let params = car();
    let mut state = in_gear(&params, -1, 0.0);
    state.engine_speed = 95.0;
    let mut road = dry(0.0);
    let mut first = 0.0;
    for i in 0..3_000 {
        let out = roll(&params, &mut state, &mut road, &pedals(0.5, 0.0));
        if i == 500 {
            first = out.drive_torque[2];
        }
    }
    assert!(first < 0.0 && road.speed < -5.0 && state.wheel_spin[2] < 0.0);
    for _ in 0..3_000 {
        roll(&params, &mut state, &mut road, &pedals(0.0, 1.0));
    }
    assert!(road.speed.abs() < 1e-6 && !state.is_stalled);
}

/// Numbers that look random, from 0 to 1.
fn noise(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    ((*seed >> 33) as f64) / ((1u64 << 31) as f64)
}

#[test]
fn friction_only_takes_energy() {
    let params = car();
    let mut seed = 1;
    for i in 0..50_000 {
        let gear = (i % 8) - 1;
        let mut state = in_gear(&params, gear, 0.0);
        state.engine_speed = 700.0 * noise(&mut seed);
        for wheel in 0..4 {
            // Some start equal, and some at rest.
            let spin = 120.0 * noise(&mut seed) - 40.0;
            state.wheel_spin[wheel] = if noise(&mut seed) < 0.3 { 0.0 } else { spin };
        }
        let turning = driveline::Turning {
            engine_torque: 0.0,
            clutch_limit: 320.0 * noise(&mut seed),
            brake: [if i % 3 == 0 { 0.0 } else { noise(&mut seed) }; 4],
            ground_torque: [0.0; 4],
            rolling_limit: [0.0, 10.0, 300.0 * noise(&mut seed), 10.0 * noise(&mut seed)],
            dt: DT,
        };
        let before = state;
        driveline::advance(&params, &mut state, &turning);
        assert!(energy(&params, &state) <= energy(&params, &before) * (1.0 + 1e-12));
        for wheel in 0..2 {
            assert!(before.wheel_spin[wheel] * state.wheel_spin[wheel] >= 0.0);
        }
    }
}

/// Every step of a drive: what the engine puts in is stored, taken by the ground, or lost.
#[test]
fn energy_balances_over_a_drive() {
    let params = car();
    let mut state = in_gear(&params, 2, 30.0);
    let mut lost = 0.0;
    let mut seed = 7;
    for i in 0..20_000 {
        let mut input = pedals(noise(&mut seed), if i % 1000 < 200 { noise(&mut seed) } else { 0.0 });
        for wheel in 0..4 {
            input.ground_torque[wheel] = 5.0 * (30.0 + 10.0 * noise(&mut seed) - state.wheel_spin[wheel]);
        }
        input.shift_up = (i / 4000) as u32;
        let before = state;
        let out = step(&params, &mut state, &input);
        let engine = params.engine_inertia * (state.engine_speed - before.engine_speed) / DT + out.clutch_torque;
        let mut work = engine * 0.5 * (state.engine_speed + before.engine_speed);
        for wheel in 0..4 {
            let torque = input.ground_torque[wheel] + out.brake_torque[wheel] + out.drive_torque[wheel];
            let mean = 0.5 * (state.wheel_spin[wheel] + before.wheel_spin[wheel]);
            // The reported torques are all that moves a wheel.
            assert!(near(state.wheel_spin[wheel], before.wheel_spin[wheel] + DT * torque / 0.9, 1e-8));
            work += input.ground_torque[wheel] * mean;
        }
        lost += work * DT - (energy(&params, &state) - energy(&params, &before));
    }
    assert!(lost > 0.0);
}

/// Checks the answer against its definition, for joints with very different limits.
#[test]
fn friction_meets_its_definition() {
    let mut seed = 3;
    for i in 0..100_000 {
        let half = 6.0 * noise(&mut seed) * if i % 5 == 0 { -1.0 } else { 1.0 };
        let mut limits = [0.0; JOINTS];
        for j in 0..JOINTS {
            let pick = noise(&mut seed);
            limits[j] = if pick < 0.2 { 0.0 } else { 3000.0 * pick * noise(&mut seed) };
        }
        let joints = [
            Joint { arms: [-1.0, half, half], limit: limits[0] },
            Joint { arms: [0.0, 0.5, -0.5], limit: limits[1] },
            Joint { arms: [0.0, 0.5, 0.5], limit: limits[2] },
            Joint { arms: [0.0, 1.0, 0.0], limit: limits[3] },
            Joint { arms: [0.0, 0.0, 1.0], limit: limits[4] },
        ];
        let scale = if i % 2 == 0 { 100.0 } else { 1.0 };
        let speeds = [scale * noise(&mut seed), scale * (noise(&mut seed) - 0.5), scale * (noise(&mut seed) - 0.5)];
        let inertias = [0.12, 0.9, 0.9];
        let impulses = solve(&joints, &speeds, &inertias, &mut [Hold::Sticks; JOINTS], DT);
        let mut ends = speeds;
        for part in 0..3 {
            for j in 0..JOINTS {
                ends[part] += joints[j].arms[part] * impulses[j] / inertias[part];
            }
        }
        for j in 0..JOINTS {
            let limit = limits[j] * DT;
            let slip = joints[j].arms[0] * ends[0] + joints[j].arms[1] * ends[1] + joints[j].arms[2] * ends[2];
            assert!(impulses[j].abs() <= limit * (1.0 + 1e-9));
            let is_right = if slip > 1e-6 {
                near(impulses[j], -limit, 1e-9)
            } else {
                slip >= -1e-6 || near(impulses[j], limit, 1e-9)
            };
            assert!(is_right, "case {i}, joint {j}: slip {slip}, impulse {}, limit {limit}", impulses[j]);
        }
    }
}

#[test]
fn odd_states_and_inputs_do_no_harm() {
    let params = car();
    for gear in [i32::MIN, -2, 7, i32::MAX] {
        for next_gear in [i32::MIN, 0, i32::MAX] {
            let mut state = PowertrainState { gear, next_gear, queued_shift: 1, ..initial(&params) };
            for i in 0..200 {
                let input = PowertrainInput { shift_up: i * 7, shift_down: i * 3, ..pedals(9.0, -4.0) };
                step(&params, &mut state, &input);
            }
            assert!(state.engine_speed.is_finite() && state.wheel_spin[2].is_finite());
        }
    }
    let mut state = initial(&params);
    let bad = PowertrainInput { ground_torque: [f64::NAN; 4], ..pedals(f64::NAN, f64::INFINITY) };
    step(&params, &mut state, &bad);
    // The simulation has to be able to notice.
    assert!(state.wheel_spin[0].is_nan() && state.wheel_spin[2].is_nan());
    let mut state = initial(&params);
    let out = step(&params, &mut state, &PowertrainInput { dt: 0.0, ..pedals(1.0, 0.0) });
    assert!(state == initial(&params) && out.clutch_torque == 0.0);
}

#[test]
fn shifts_come_where_the_next_gear_pushes_harder() {
    const RPM: f64 = std::f64::consts::PI / 30.0;
    let mut params = car();
    params.speed_limit = 7500.0 * RPM;
    params.gear_ratios = vec![3.30, 2.25, 1.68];
    // With the same torque everywhere the lower gear is always stronger, so only the limiter calls for a shift.
    params.torque = Lut::new(vec![(0.0, 200.0)]).unwrap();
    assert!(params.shift_speeds() == vec![0.94 * params.speed_limit; 2]);

    // Torque that falls from 200 at 4000 rpm to 100 at 8000. First gives 3.3 (300 - n / 40), and second at 0.682 n
    // gives 2.25 (300 - 0.682 n / 40), if n is above 5867. They are equal at 990 - 0.0825 n = 675 - 0.0384 n, which is
    // n = 7135, and beyond the 7050 of the limiter's hint. A steeper fall to 50 comes earlier: 3.3 (350 - 3 n / 80)
    // is 2.25 (350 - 0.682 * 3 n / 80) at n = 5545, where second turns at 3781 and so gives 450: 3.3 * 142 = 469. So
    // the two meet a little later, where 3.3 (350 - 3 n / 80) = 450, at n = 5697.
    params.torque = Lut::new(vec![(4000.0 * RPM, 200.0), (8000.0 * RPM, 50.0)]).unwrap();
    assert!(near(params.shift_speeds()[0] / RPM, 5697.0, 36.0));
}

/// The driver revs the engine in neutral and then selects first gear. The most that the rear wheels outrun the road in
/// m/s, and the speeds of car and engine after `seconds`.
fn drop_into_first(throttle: f64, seconds: f64) -> (f64, f64, f64) {
    let params = car();
    let mut state = PowertrainState { engine_speed: 750.0, gear: 0, next_gear: 0, ..initial(&params) };
    // Enough grip for all that the engine makes, which is 8.3 kN here, but not for the 12.7 kN of the whole clutch.
    let mut road = Road { grip: [5000.0; 4], ..dry(0.0) };
    let mut slide: f64 = 0.0;
    for _ in 0..(seconds / DT) as i32 {
        roll(&params, &mut state, &mut road, &PowertrainInput { shift_up: 1, ..pedals(throttle, 0.0) });
        slide = slide.max(state.wheel_spin[2] * RADIUS - road.speed);
    }
    assert!(state.gear == 1 && !state.is_stalled);
    (slide, road.speed, state.engine_speed)
}

#[test]
fn first_gear_at_high_revs_is_a_launch_and_not_a_kick() {
    // The flywheel holds 0.5 * 0.12 * 750^2 = 34 kJ, which would take the car to 8 m/s, or the wheels to the limiter.
    let (slide, speed, _) = drop_into_first(1.0, 2.5);
    // Half of 8.3 kN over the 4 kN for each m/s of the stand-in for the tyre.
    assert!(slide < 1.1, "the wheels spin at {slide} m/s");
    assert!(speed > 12.0, "{speed}");
    // The engine is back at the speed of a launch before that.
    let (_, _, engine) = drop_into_first(1.0, 0.9);
    assert!(engine > 200.0 && engine < 400.0, "{engine}");
    // Without throttle nothing pulls, and the engine comes down by itself.
    let (slide, speed, engine) = drop_into_first(0.0, 1.0);
    assert!(slide < 1e-6 && speed.abs() < 1e-6 && engine < 700.0, "{slide} {speed} {engine}");
    // A little throttle moves the car a little.
    let (slide, speed, _) = drop_into_first(0.3, 1.0);
    assert!(slide < 0.2 && speed > 0.1 && speed < 2.0, "{slide} {speed}");
}

#[test]
fn reverse_waits_for_a_car_that_slides_on_locked_wheels() {
    let params = car();
    let down = PowertrainInput { shift_down: 1, ..pedals(0.0, 1.0) };
    // All wheels stand.
    for road_spin in [120.0, 11.0, -80.0, f64::NAN] {
        let mut state = initial(&params);
        step(&params, &mut state, &PowertrainInput { road_spin, ..down });
        assert!(state.next_gear == 1);
    }
    // A car that rolls backwards at 15 m/s may go on in reverse, whether its wheels are locked or not.
    for wheel_spin in [[0.0; 4], [-49.0; 4]] {
        let mut state = PowertrainState { wheel_spin, ..initial(&params) };
        step(&params, &mut state, &PowertrainInput { road_spin: -49.0, shift_down: 2, ..down });
        assert!(state.next_gear == 0 && state.queued_shift == -1);
        for _ in 0..200 {
            step(&params, &mut state, &PowertrainInput { road_spin: -49.0, shift_down: 2, ..down });
        }
        assert!(state.gear == -1 && state.next_gear == -1);
    }
    // Once the car has stopped, its tyres may stay wound up against each other for as long as the brakes hold them.
    for torque in [0.0, 234.0, 750.0] {
        let mut state = initial(&params);
        let ground_torque = [torque, torque, -torque, -torque];
        step(&params, &mut state, &PowertrainInput { ground_torque, ..down });
        assert!(state.next_gear == 0);
    }
}

#[test]
fn wheels_cannot_turn_the_engine_far_beyond_its_limit() {
    let params = car();
    // The gear went in while the wheels were locked, and now they roll again: up to twice the limit for first gear.
    for share in [1.1, 1.3, 2.0] {
        for throttle in [0.0, 1.0] {
            let mut state = in_gear(&params, 1, 0.0);
            state.engine_speed = 95.0;
            let speed = share * 785.0 * RADIUS / gearbox::ratio(&params, 1);
            let mut road = dry(speed);
            for _ in 0..3_000 {
                roll(&params, &mut state, &mut road, &pedals(throttle, 0.0));
                assert!(state.engine_speed < 1.12 * 785.0, "{share}: {}", state.engine_speed);
            }
        }
    }
    // Front wheels that roll tell it too, while the rear ones are locked.
    let mut state = PowertrainState { wheel_spin: [90.0, 90.0, 0.0, 0.0], ..in_gear(&params, 3, 0.0) };
    step(&params, &mut state, &PowertrainInput { shift_down: 1, ..pedals(0.0, 1.0) });
    assert!(state.next_gear == 2);
    let mut state = PowertrainState { wheel_spin: [120.0, 120.0, 0.0, 0.0], ..in_gear(&params, 3, 0.0) };
    step(&params, &mut state, &PowertrainInput { shift_down: 1, ..pedals(0.0, 1.0) });
    assert!(state.next_gear == 3);
    // With all of them locked, only the road does.
    for (road_spin, next) in [(90.0, 2), (120.0, 3)] {
        let mut state = in_gear(&params, 3, 0.0);
        step(&params, &mut state, &PowertrainInput { shift_down: 1, road_spin, ..pedals(0.0, 1.0) });
        assert!(state.next_gear == next);
    }
}

/// Random pedals, shifts, grip and slopes. The engine is the only one that puts energy in.
#[test]
fn long_wild_drives_do_no_harm() {
    let params = car();
    let mut seed = 11;
    for drive in 0..40 {
        let mut state = initial(&params);
        let grip = [1.0, 0.5, 0.2, 0.05][drive % 4];
        let mut road = Road { grip: [2700.0 * grip, 2700.0 * grip, 3000.0 * grip, 3000.0 * grip], ..dry(0.0) };
        let mut input = pedals(0.0, 0.0);
        let total = |state: &PowertrainState, road: &Road| {
            energy(&params, state) + 0.5 * MASS * road.speed * road.speed
        };
        let start = total(&state, &road);
        let mut given = 0.0;
        let mut gears = [false; 8];
        for i in 0..30_000 {
            if i % 150 == 0 {
                let pick = noise(&mut seed);
                input.throttle = if pick < 0.3 { 0.0 } else if pick < 0.6 { 1.0 } else { noise(&mut seed) };
                input.brake = [if noise(&mut seed) < 0.7 { 0.0 } else { noise(&mut seed) }; 4];
                let shift = noise(&mut seed);
                input.shift_up += if shift < 0.12 { 1 } else { 0 };
                input.shift_down += if shift > 0.9 { 1 + (i as u32 / 150) % 3 } else { 0 };
            }
            let before = state.engine_speed;
            let out = roll(&params, &mut state, &mut road, &input);
            given += DT * out.engine_torque * 0.5 * (before + state.engine_speed);
            gears[(state.gear + 1) as usize] = true;
            assert!(!state.is_stalled && state.engine_speed > 50.0 && state.engine_speed < 1.12 * 785.0, "{state:?}");
            assert!(road.speed.abs() < 90.0);
            // Reverse never goes in while the car runs forward at speed.
            assert!(state.gear != -1 || road.speed < 6.0, "{} m/s", road.speed);
        }
        let stored = total(&state, &road) - start;
        assert!(stored < given + 1.0, "drive {drive}: {stored} J of {given} J");
        assert!(gears[2] && gears[3] && (drive % 4 > 1 || gears[4]));
    }
}
