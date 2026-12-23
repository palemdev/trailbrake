use super::*;
use play::{RawInput, Snapshot, Source};
use s2_chassis::ChassisState;
use s2_math::{vec3, IDENTITY, ZERO};
use s2_powertrain::PowertrainState;
use s2_sim::{ControlInput, Fault, Feedback, State};
use s2_tyre::TyreState;

const LOCK: f64 = 0.5585;
/// 100 km/h.
const FAST: f64 = 27.777777777777778;
const TICK: f64 = 0.001;
/// More than the quickest rate of the steering takes per tick, and of a pedal.
const STEERING_STEP: f64 = 3.15 * TICK / LOCK;
const PEDAL_STEP: f64 = 12.6 * TICK;

fn raw(source: Source, steering: f64, throttle: f64, brake: f64) -> RawInput {
    RawInput { steering, throttle, brake, source, ..RawInput::NONE }
}

fn stick(steering: f64) -> RawInput {
    raw(Source::Gamepad, steering, 0.0, 0.0)
}

fn key(steering: f64) -> RawInput {
    raw(Source::Keyboard, steering, 0.0, 0.0)
}

fn run(filter: &mut Filter, raw: &RawInput, speed: f64, seconds: f64) -> ControlInput {
    let mut control = filter.step(raw, speed, TICK);
    for _ in 1..(seconds / TICK + 0.5) as u32 {
        control = filter.step(raw, speed, TICK);
    }
    control
}

fn after(raw: &RawInput, speed: f64, seconds: f64) -> ControlInput {
    run(&mut Filter::new(), raw, speed, seconds)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn is_in_range(control: &ControlInput) -> bool {
    control.steering >= -1.0
        && control.steering <= 1.0
        && control.throttle >= 0.0
        && control.throttle <= 1.0
        && control.brake >= 0.0
        && control.brake <= 1.0
}

#[test]
fn full_lock_at_walking_speed() {
    for speed in [0.0, 1.5, 3.0, -1.5] {
        for side in [1.0, -1.0] {
            assert!(after(&stick(side), speed, 1.0).steering == side);
            assert!(after(&key(side), speed, 1.5).steering == side);
        }
    }
}

/// 2.35 * 9.4 / 27.78^2 + 0.0785 = 0.10713 rad for the grip, and 0.3 * 9.4 / 27.78 = 0.10152 for a slide.
#[test]
fn limits_at_100_km_h() {
    assert!(near(after(&key(1.0), FAST, 2.0).steering * LOCK, 0.10712952));
    assert!(near(after(&stick(1.0), FAST, 2.0).steering * LOCK, 0.10712952 + 0.10152));
}

#[test]
fn stick_is_gentle_around_the_centre() {
    // 0.35 * 0.1 + 0.65 * 0.001 of the grip's 0.10713 rad, and next to nothing of the reserve.
    let tenth = after(&stick(0.1), FAST, 1.0).steering * LOCK;
    assert!((tenth - 0.03565 * 0.10713).abs() < 1e-5);
    let mut before = 0.0;
    for i in 1..101 {
        let now = after(&stick(0.01 * i as f64), FAST, 1.0).steering;
        assert!(now > before);
        before = now;
    }
}

#[test]
fn faster_means_less_lock() {
    for source in [Source::Gamepad, Source::Keyboard] {
        let mut before = 2.0;
        for speed in [11.0, 15.0, 20.0, 30.0, 40.0, 60.0, 90.0] {
            let now = after(&raw(source, 1.0, 0.0, 0.0), speed, 3.0).steering;
            assert!(now < before && now * LOCK > 0.0785);
            before = now;
        }
    }
}

#[test]
fn turning_in_takes_its_time() {
    // 0.10713 rad in 0.4 s and 0.7 s.
    assert!(near(after(&stick(1.0), FAST, 0.1).steering * LOCK, 0.10712952 / 4.0));
    assert!(near(after(&key(1.0), FAST, 0.1).steering * LOCK, 0.10712952 / 7.0));
}

#[test]
fn return_and_countersteer_are_quicker() {
    // 45 km/h, where second gear throws the tail out.
    let speed = 12.5;
    for source in [Source::Gamepad, Source::Keyboard] {
        let (left, right) = (raw(source, 1.0, 0.0, 0.0), raw(source, -1.0, 0.0, 0.0));
        let mut filter = Filter::new();
        let turned = run(&mut filter, &left, speed, 1.0).steering;
        let mut to_centre = 0;
        while filter.step(&right, speed, TICK).steering > 0.0 {
            to_centre += 1;
        }
        // 25 degrees at 180 degrees/s, and less than that with a key.
        assert!(turned > 0.35 && to_centre < 150);
        // From there on at least twice as quick as into a turn.
        let countered = run(&mut filter, &right, speed, 0.1).steering;
        assert!(countered < 2.0 * after(&right, speed, 0.1).steering);
        // 20 degrees within a third of a second.
        assert!(run(&mut filter, &right, speed, 0.23).steering * LOCK < -0.349);
    }
}

/// 0.10713 rad is the limit of the grip at 100 km/h, and 0.10152 the reserve on top of it.
#[test]
fn held_countersteer_keeps_its_lock() {
    let mut filter = Filter::new();
    run(&mut filter, &key(1.0), FAST, 1.0);
    // Much longer than the filter remembers the turn to the left.
    for _ in 0..4 {
        assert!(near(run(&mut filter, &key(-1.0), FAST, 1.0).steering * LOCK, -0.10712952 - 0.10152));
    }
    // It is over once the key is up, and the next turn is an ordinary one to either side.
    for side in [-1.0, 1.0] {
        run(&mut filter, &key(0.0), FAST, 1.2);
        assert!(near(run(&mut filter, &key(side), FAST, 2.0).steering * LOCK, side * 0.10712952));
    }
}

#[test]
fn hands_off_ends_at_zero() {
    for source in [Source::Gamepad, Source::Keyboard] {
        for speed in [0.0, 12.5, FAST, 70.0] {
            let mut filter = Filter::new();
            run(&mut filter, &raw(source, -0.83, 0.77, 0.91), speed, 1.0);
            let control = run(&mut filter, &raw(source, 0.0, 0.0, 0.0), speed, 0.6);
            assert!(control.steering == 0.0 && control.throttle == 0.0 && control.brake == 0.0);
            // Nothing of the past is left either.
            run(&mut filter, &raw(source, 0.0, 0.0, 0.0), speed, 0.6);
            assert!(filter == Filter::new());
        }
    }
}

#[test]
fn keys_build_up_the_pedals() {
    let pedals = raw(Source::Keyboard, 0.0, 1.0, 1.0);
    let quarter = after(&pedals, FAST, 0.25);
    assert!(near(quarter.throttle, 0.5) && near(quarter.brake, 0.5));
    let full = after(&pedals, FAST, 1.0);
    assert!(full.throttle == 1.0 && full.brake == 0.66);
    let mut filter = Filter::new();
    run(&mut filter, &pedals, FAST, 1.0);
    assert!(near(run(&mut filter, &key(0.0), FAST, 0.1).throttle, 0.4));
}

#[test]
fn triggers_are_nearly_direct() {
    let control = after(&raw(Source::Gamepad, 0.0, 0.7, 1.0), FAST, 0.08);
    assert!(control.throttle == 0.7 && near(control.brake, 1.0));
}

#[test]
fn left_mirrors_right() {
    for source in [Source::Gamepad, Source::Keyboard] {
        let (mut one, mut other) = (Filter::new(), Filter::new());
        for i in 0..4000 {
            let hand = [1.0, -0.6, 0.0, -1.0, 0.3][i / 170 % 5];
            let speed = 5.0 + 0.01 * i as f64;
            let left = one.step(&raw(source, hand, 0.0, 0.0), speed, TICK).steering;
            assert!(left == -other.step(&raw(source, -hand, 0.0, 0.0), speed, TICK).steering);
        }
    }
}

/// Every tick has another source, speed or place of the hands, and many of them are nonsense.
#[test]
fn never_jumps_or_leaves_its_range() {
    let odd = [0.0, 1.0, -1.0, 0.4, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, -0.0, 1e-300, 55.0];
    let mut filter = Filter::new();
    let mut before = filter.step(&key(0.0), 0.0, 0.0);
    let mut random: u32 = 1;
    let mut value = 0.0;
    for i in 0..60_000 {
        if i % 40 < 6 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            value = odd[(random >> 16) as usize % odd.len()];
        }
        let source = if random & 0x1000_0000 == 0 { Source::Gamepad } else { Source::Keyboard };
        let input = RawInput {
            steering: value,
            throttle: if i % 3 == 0 { value } else { 1.0 },
            brake: if i % 5 == 0 { value } else { 0.3 },
            shift_up: i,
            shift_down: i / 2,
            source,
        };
        let speed = if i % 7 == 0 { value } else { 20.0 };
        let now = filter.step(&input, speed, TICK);
        assert!(is_in_range(&now) && now.shift_up == i && now.shift_down == i / 2);
        assert!((now.steering - before.steering).abs() < STEERING_STEP);
        assert!((now.throttle - before.throttle).abs() < PEDAL_STEP && (now.brake - before.brake).abs() < PEDAL_STEP);
        before = now;
    }
}

#[test]
fn odd_ticks_do_no_harm() {
    for dt in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e300] {
        let mut filter = Filter::new();
        for _ in 0..100 {
            assert!(is_in_range(&filter.step(&raw(Source::Gamepad, 1.0, 1.0, 1.0), FAST, dt)));
        }
        // Time that doesn't pass or isn't a number moves nothing.
        assert!(dt == 1e300 || filter == Filter::new());
        run(&mut filter, &stick(0.0), FAST, 2.0);
        assert!(filter == Filter::new());
    }
}

/// Left, right against it, and hands off.
#[test]
fn tick_length_hardly_matters() {
    for source in [Source::Gamepad, Source::Keyboard] {
        for speed in [12.5, FAST, 50.0] {
            let (mut fine, mut coarse) = (Filter::new(), Filter::new());
            for i in 0..240 {
                let hand = if i < 100 { 1.0 } else if i < 160 { -1.0 } else { 0.0 };
                let input = raw(source, hand, hand.abs(), 0.0);
                let slow = coarse.step(&input, speed, 0.01);
                let mut quick = slow;
                for _ in 0..10 {
                    quick = fine.step(&input, speed, 0.001);
                }
                // One long tick of the quickest rate is 0.056 of the lock.
                assert!((slow.steering - quick.steering).abs() < 0.06);
                assert!((slow.throttle - quick.throttle).abs() < 1e-9);
            }
        }
    }
}

fn snapshot(speed: f64, slips: [(f64, f64); 4]) -> Snapshot {
    let mut tyres = [TyreState { slip_ratio: 0.0, slip_tangent: 0.0 }; 4];
    for wheel in 0..4 {
        tyres[wheel] = TyreState { slip_ratio: slips[wheel].0, slip_tangent: slips[wheel].1 };
    }
    Snapshot {
        state: State {
            tick: 0,
            chassis: ChassisState {
                position: ZERO,
                velocity: vec3(speed, 0.0, 0.0),
                orientation: IDENTITY,
                angular_velocity: ZERO,
                travel: [0.0; 4],
                travel_speed: [0.0; 4],
            },
            tyres,
            powertrain: PowertrainState {
                engine_speed: 100.0,
                is_stalled: false,
                gear: 1,
                next_gear: 1,
                shift_left: 0.0,
                queued_shift: 0,
                seen_up: 0,
                seen_down: 0,
                wheel_spin: [0.0; 4],
            },
            fault: None,
        },
        epoch: 0,
        wheel_angle: [0.0; 4],
        control: ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 },
        feedback: Feedback { rack_force: 0.0, loads: [2500.0; 4], acceleration: ZERO },
    }
}

const ROLLS: (f64, f64) = (0.01, -0.03);

#[test]
fn rumble_tells_the_axles_apart() {
    assert!(rumble(&snapshot(30.0, [ROLLS; 4])) == (0.0, 0.0));
    // Locked wheels in front, which is 8 times the peak.
    assert!(rumble(&snapshot(30.0, [(-1.0, 0.0), ROLLS, ROLLS, ROLLS])) == (1.0, 0.0));
    // 1.95 times the peak is halfway from 0.9 to 3.
    let (low, high) = rumble(&snapshot(30.0, [ROLLS, ROLLS, ROLLS, (0.0, 1.95 * 0.16)]));
    assert!(low == 0.0 && near(high, 0.5));
    // Halfway from creeping to moving.
    let (low, _) = rumble(&snapshot(2.5, [(-1.0, 0.0); 4]));
    assert!(near(low, 0.5));
}

#[test]
fn rumble_is_off_when_nothing_slides() {
    let sliding = snapshot(30.0, [(-1.0, 0.5); 4]);
    assert!(rumble(&sliding) == (1.0, 1.0));
    // At rest, in the air and after a fault.
    assert!(rumble(&snapshot(0.0, [(-1.0, 0.5); 4])) == (0.0, 0.0));
    let mut flying = sliding;
    flying.feedback.loads = [0.0; 4];
    assert!(rumble(&flying) == (0.0, 0.0));
    let mut faulted = sliding;
    faulted.state.fault = Some(Fault::NotFinite);
    assert!(rumble(&faulted) == (0.0, 0.0));
}

#[test]
fn rumble_survives_bad_numbers() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
        for case in 0..3 {
            let mut odd = snapshot(30.0, [(0.5, 0.5); 4]);
            match case {
                0 => odd.state.tyres[0].slip_ratio = bad,
                1 => odd.state.chassis.velocity.x = bad,
                _ => odd.feedback.loads[2] = bad,
            }
            let (low, high) = rumble(&odd);
            assert!(low >= 0.0 && low <= 1.0 && high >= 0.0 && high <= 1.0);
        }
    }
}
