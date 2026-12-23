//! The control unit alone, with made-up sensors. How the car drives with it is tested in `simlab`.

use super::*;

const DT: f64 = 0.001;

const PARAMS: AidsParams =
    AidsParams { abs: Slips { slip: 0.1, slip_turning: 0.05 }, traction_control: Slips { slip: 0.14, slip_turning: 0.085 } };

const BUILD: Build = Build {
    ahead: [1.2, -1.2],
    aside: [0.73, 0.73],
    radius: [0.3, 0.3],
    steering_lock: 0.55,
    wheel_inertia: 1.0,
    brake_torque: [1600.0, 700.0],
    mass: 1000.0,
    drag: 0.4,
};

/// Rolling straight on in third gear with the foot off both pedals.
fn rolling(speed: f64) -> Sensors {
    Sensors {
        wheel_spin: [speed / 0.3; 4],
        yaw_rate: 0.0,
        steering: 0.0,
        throttle: 0.0,
        brake: 0.0,
        gear: 3,
        is_shifting: false,
    }
}

fn run(state: &mut AidsState, settings: Aids, sensors: &Sensors, ticks: usize) -> Caps {
    let mut caps = Caps::OPEN;
    for _ in 0..ticks {
        caps = step(&PARAMS, &BUILD, state, settings, sensors, DT);
    }
    caps
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn the_first_tick_takes_the_speed_of_the_wheels() {
    for speed in [0.0, 30.0, -5.0] {
        let mut state = initial();
        run(&mut state, Aids::NONE, &rolling(speed), 1);
        assert!(near(state.forward, speed, 1e-9));
    }
}

#[test]
fn an_aid_that_is_off_takes_nothing_away() {
    // All wheels lock at 30 m/s, and then the rear ones spin.
    for (spin, brake, throttle) in [([0.0; 4], 1.0, 0.0), ([100.0, 100.0, 300.0, 300.0], 0.0, 1.0)] {
        let mut state = initial();
        run(&mut state, Aids::NONE, &rolling(30.0), 200);
        let odd = Sensors { wheel_spin: spin, brake, throttle, ..rolling(30.0) };
        assert!(run(&mut state, Aids::NONE, &odd, 100) == Caps::OPEN);
        // Each only does its own.
        let mut other = state;
        let abs = run(&mut state, Aids { has_abs: true, ..Aids::NONE }, &odd, 100);
        let traction = run(&mut other, Aids { has_traction_control: true, ..Aids::NONE }, &odd, 100);
        assert!(abs.throttle == 1.0 && traction.brakes == [1.0; 4]);
        assert!((abs.brakes[0] < 0.1) == (brake > 0.0) && (traction.throttle < 0.1) == (throttle > 0.0));
    }
}

#[test]
fn wheels_that_lock_together_dont_take_the_speed_with_them() {
    let mut state = initial();
    run(&mut state, Aids::NONE, &rolling(30.0), 200);
    // The car slows down with 7 m/s^2, as with locked wheels.
    state.push_forward = -7.0;
    let locked = Sensors { wheel_spin: [0.0; 4], brake: 1.0, ..rolling(0.0) };
    for _ in 0..1000 {
        run(&mut state, Aids::NONE, &locked, 1);
        // Nothing here moves the accelerometer, so it stays.
        assert!(state.push_forward == -7.0);
    }
    assert!(near(state.forward, 23.0, 0.7));
}

#[test]
fn letting_go_of_a_pedal_opens_it_at_once() {
    let mut state = initial();
    run(&mut state, Aids::ALL, &rolling(30.0), 200);
    let locked = Sensors { wheel_spin: [0.0; 4], brake: 1.0, ..rolling(0.0) };
    assert!(run(&mut state, Aids::ALL, &locked, 50).brakes[1] < 0.1);
    assert!(run(&mut state, Aids::ALL, &rolling(30.0), 1).brakes == [1.0; 4]);
    let spinning = Sensors { wheel_spin: [100.0, 100.0, 200.0, 200.0], throttle: 1.0, ..rolling(0.0) };
    assert!(run(&mut state, Aids::ALL, &spinning, 100).throttle < 0.1);
    assert!(run(&mut state, Aids::ALL, &rolling(30.0), 1).throttle == 1.0);
}

#[test]
fn a_slow_car_brakes_without_abs() {
    let mut state = initial();
    run(&mut state, Aids::ALL, &rolling(1.5), 200);
    let locked = Sensors { wheel_spin: [0.0; 4], brake: 1.0, ..rolling(0.0) };
    assert!(run(&mut state, Aids::ALL, &locked, 50).brakes == [1.0; 4]);
}

#[test]
fn neutral_leaves_the_throttle_alone_and_a_shift_never_opens_it() {
    let spinning = Sensors { wheel_spin: [100.0, 100.0, 200.0, 200.0], throttle: 1.0, ..rolling(0.0) };
    let mut state = initial();
    run(&mut state, Aids::ALL, &rolling(30.0), 200);
    assert!(run(&mut state, Aids::ALL, &Sensors { gear: 0, ..spinning }, 100).throttle == 1.0);
    let held = run(&mut state, Aids::ALL, &spinning, 20).throttle;
    let calm = Sensors { throttle: 1.0, ..rolling(30.0) };
    let shifting = run(&mut state, Aids::ALL, &Sensors { is_shifting: true, ..calm }, 50).throttle;
    assert!(held < 1.0 && shifting <= held);
    assert!(run(&mut state, Aids::ALL, &calm, 50).throttle > shifting);
}

/// Left and right swapped.
fn mirrored(sensors: &Sensors) -> Sensors {
    let [a, b, c, d] = sensors.wheel_spin;
    Sensors { wheel_spin: [b, a, d, c], yaw_rate: -sensors.yaw_rate, steering: -sensors.steering, ..*sensors }
}

fn noise(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 11) as f64 / 9007199254740992.0
}

#[test]
fn any_sensors_give_caps_in_range_and_the_same_on_both_sides() {
    let mut seed = 5;
    let (mut state, mut other) = (initial(), initial());
    let mut sensors = rolling(20.0);
    for i in 0..3000 {
        if i % 20 == 0 {
            let speed = 200.0 * noise(&mut seed) - 50.0;
            for wheel in 0..4 {
                sensors.wheel_spin[wheel] = speed * (0.5 + noise(&mut seed));
            }
            sensors.yaw_rate = 6.0 * noise(&mut seed) - 3.0;
            sensors.steering = 2.0 * noise(&mut seed) - 1.0;
            sensors.throttle = (2.0 * noise(&mut seed) - 0.5).max(0.0).min(1.0);
            sensors.brake = (2.0 * noise(&mut seed) - 0.5).max(0.0).min(1.0);
            sensors.gear = (4.0 * noise(&mut seed)) as i32 - 1;
            state.push_forward = 400.0 * noise(&mut seed) - 200.0;
            state.push_left = 400.0 * noise(&mut seed) - 200.0;
            state.drive_torque = 8000.0 * noise(&mut seed) - 4000.0;
            other.push_forward = state.push_forward;
            other.push_left = -state.push_left;
            other.drive_torque = state.drive_torque;
        }
        let caps = run(&mut state, Aids::ALL, &sensors, 1);
        let there = run(&mut other, Aids::ALL, &mirrored(&sensors), 1);
        assert!(caps.throttle >= 0.0 && caps.throttle <= 1.0 && near(caps.throttle, there.throttle, 1e-6));
        for wheel in 0..4 {
            assert!(caps.brakes[wheel] >= 0.0 && caps.brakes[wheel] <= 1.0);
            assert!(near(caps.brakes[wheel], there.brakes[wheel ^ 1], 1e-6));
        }
        assert!(near(state.forward, other.forward, 1e-6) && near(state.left, -other.left, 1e-6));
    }
}

#[test]
fn slips_out_of_range_are_refused() {
    assert!(PARAMS.is_valid());
    for slip in [0.0, -0.1, 0.9, f64::NAN] {
        assert!(!AidsParams { abs: Slips { slip, slip_turning: 0.05 }, ..PARAMS }.is_valid());
        assert!(!AidsParams { traction_control: Slips { slip: 0.1, slip_turning: slip }, ..PARAMS }.is_valid());
    }
    // A turn never leaves more than a straight line.
    assert!(!AidsParams { abs: Slips { slip: 0.1, slip_turning: 0.11 }, ..PARAMS }.is_valid());
}

/// Rolling in a steady turn without slip, with another radius and track at each axle.
#[test]
fn a_turn_doesnt_mislead_it_about_the_speed() {
    let build = Build { ahead: [1.1, -1.4], aside: [0.6, 0.9], radius: [0.27, 0.34], ..BUILD };
    for (yaw_rate, steering) in [(0.9, 0.7), (-0.9, -0.7), (0.9, -0.3)] {
        let speed = 11.0;
        let angle = steering * build.steering_lock;
        let mut sensors = Sensors { yaw_rate, steering, ..rolling(0.0) };
        for wheel in 0..4 {
            let axle = wheel / 2;
            let side = if wheel % 2 == 0 { build.aside[axle] } else { -build.aside[axle] };
            let (ahead, left) = (speed - yaw_rate * side, yaw_rate * build.ahead[axle]);
            let turned = if wheel < 2 { angle } else { 0.0 };
            sensors.wheel_spin[wheel] =
                (ahead * elementary::cos(turned) + left * elementary::sin(turned)) / build.radius[axle];
        }
        for (brake, throttle) in [(0.0, 0.0), (0.05, 0.0), (0.0, 0.5)] {
            let mut state = initial();
            for _ in 0..1500 {
                state.push_left = yaw_rate * speed;
                step(&PARAMS, &build, &mut state, Aids::ALL, &Sensors { brake, throttle, ..sensors }, DT);
                assert!(near(state.forward, speed, 0.02) && near(state.left, 0.0, 0.02));
            }
            // The driven wheels roll, so they don't slip.
            assert!(near(state.drive_slip, 0.0, 0.003));
        }
    }
}

/// The same second in ticks of half the length.
#[test]
fn the_length_of_a_tick_makes_no_difference() {
    let drive = |ticks: usize| {
        let dt = 1.0 / ticks as f64;
        let mut state = initial();
        for _ in 0..200 {
            step(&PARAMS, &BUILD, &mut state, Aids::ALL, &rolling(30.0), DT);
        }
        let mut sums = [0.0; 3];
        for i in 0..ticks {
            let time = i as f64 * dt;
            let swing = 0.12 * elementary::sin(20.0 * time);
            // The left wheels slip more, and first they are braked and then driven.
            let is_braked = time < 0.5;
            let slips = if is_braked { [-0.16 + swing, -0.08, -0.08, -0.08] } else { [0.0, 0.0, 0.12 + swing, 0.08] };
            let speed = 30.0 - 8.0 * time.min(0.5);
            let sensors = Sensors {
                wheel_spin: slips.map(|slip| speed * (1.0 + slip) / 0.3),
                brake: is_braked as u32 as f64,
                throttle: 1.0 - is_braked as u32 as f64,
                ..rolling(0.0)
            };
            state.push_forward = if is_braked { -8.0 } else { 0.0 };
            let caps = step(&PARAMS, &BUILD, &mut state, Aids::ALL, &sensors, dt);
            sums[0] += caps.brakes[0] * dt;
            sums[1] += caps.brakes[1] * dt;
            sums[2] += caps.throttle * dt;
        }
        sums
    };
    let (whole, half) = (drive(1000), drive(2000));
    // Both have something to do all the time.
    assert!(whole[0] < 0.9 && whole[1] < whole[0] + 0.5 && whole[2] < 0.95);
    for i in 0..3 {
        assert!(near(whole[i], half[i], 0.004));
    }
}

#[test]
fn wheels_that_spin_backwards_are_held_too() {
    let slow = Sensors { gear: -1, throttle: 1.0, ..rolling(-3.0) };
    let mut state = initial();
    assert!(run(&mut state, Aids::ALL, &slow, 200).throttle == 1.0);
    let front = slow.wheel_spin[0];
    let spinning = Sensors { wheel_spin: [front, front, 3.0 * front, front], ..slow };
    assert!(run(&mut state, Aids::ALL, &spinning, 100).throttle < 0.1);
}

/// Whoever presses a pedal half way gives the aid that much to begin with, and not a whole pedal.
#[test]
fn an_aid_begins_where_the_foot_is() {
    let mut state = initial();
    run(&mut state, Aids::ALL, &rolling(30.0), 200);
    let mut other = state;
    let slides = Sensors { wheel_spin: [50.0; 4], brake: 0.3, ..rolling(0.0) };
    assert!(run(&mut state, Aids::ALL, &slides, 1).brakes.iter().all(|cap| *cap < 0.3));
    let spins = Sensors { wheel_spin: [100.0, 100.0, 140.0, 140.0], throttle: 0.4, ..rolling(0.0) };
    assert!(run(&mut other, Aids::ALL, &spins, 1).throttle < 0.4);
}

/// The rear brakes only let go for a look when the wheels have stood for long at a stretch.
#[test]
fn short_slides_dont_add_up() {
    let mut state = initial();
    run(&mut state, Aids::NONE, &rolling(30.0), 200);
    let locked = Sensors { wheel_spin: [0.0; 4], brake: 1.0, ..rolling(0.0) };
    let mut has_probed = false;
    for i in 0..4000 {
        // Locked for 0.1 s and rolling for 0.1 s, in turns.
        let is_locked = i / 100 % 2 == 0;
        state.push_forward = if is_locked { -7.0 } else { 0.0 };
        let sensors = if is_locked { locked } else { rolling(state.forward) };
        run(&mut state, Aids::ALL, &sensors, 1);
        has_probed = has_probed || state.probing > 0.0;
    }
    assert!(!has_probed);
}

/// At an even speed uphill the accelerometer shows gravity's part.
#[test]
fn it_learns_the_slope_from_rolling_wheels() {
    let climb = |push: f64, ticks: usize| {
        let mut state = initial();
        run(&mut state, Aids::NONE, &rolling(20.0), 200);
        state.push_forward = push;
        run(&mut state, Aids::NONE, &rolling(20.0), ticks);
        state
    };
    // It takes some tenths of a second, or each bump would be a slope.
    let soon = climb(1.0, 50).slope;
    assert!(soon > 0.02 && soon < 0.1);
    let state = climb(1.0, 4000);
    assert!(near(state.slope, 0.98, 0.01) && near(state.forward, 20.0, 0.01));
    assert!(near(climb(12.0, 4000).slope, 2.5, 1e-9) && near(climb(-12.0, 4000).slope, -2.5, 1e-9));
}

/// Once ABS has let go of a wheel, that shows how far the speed has gone wrong, and the slope that did it.
#[test]
fn a_freed_wheel_puts_the_speed_and_the_slope_right() {
    let mut state = initial();
    // However long it rolled before, only the braking counts.
    run(&mut state, Aids::NONE, &rolling(30.0), 3000);
    state.push_forward = -4.0;
    let mut speed = 30.0;
    for i in 0..2300 {
        // An unseen slope takes 1 m/s^2 more, and the wheels nearly lock until their brakes are let go.
        speed -= 5.0 * DT;
        if i == 2000 {
            assert!(near(state.forward, speed + 2.0, 0.25));
            state.caps.brakes = [0.0; 4];
        }
        let share = if i < 2000 { 0.8 } else { 1.0 };
        let sensors = Sensors { brake: if i < 2000 { 1.0 } else { 0.04 }, ..rolling(share * speed) };
        run(&mut state, Aids::NONE, &sensors, 1);
    }
    assert!(near(state.forward, speed, 0.2) && near(state.slope, 1.0, 0.2));
}

/// How loose it takes the ground to be when the car is slowed by so much more, in m/s^2, than by its tyres.
fn looseness(build: &Build, steering: f64, push_left: f64, slope: f64, more: f64) -> f64 {
    let brake = 0.9;
    let angle = steering * build.steering_lock;
    // Each front wheel pushes to the side and brakes, and both of these turn with it.
    let front = 2.0 * build.brake_torque[0] * brake / build.radius[0];
    let rear = 2.0 * build.brake_torque[1] * brake / build.radius[1];
    let share = build.ahead[1] / (build.ahead[1] - build.ahead[0]);
    let (sin, cos) = (elementary::sin(angle), elementary::cos(angle));
    let aside = (build.mass * share * push_left + front * sin) / cos;
    let mut state = initial();
    state.is_awake = true;
    state.slope = slope;
    state.forward = 20.0;
    let wheel_spin = [20.0 / build.radius[0], 20.0 / build.radius[0], 20.0 / build.radius[1], 20.0 / build.radius[1]];
    state.wheel_spin = wheel_spin;
    for _ in 0..1500 {
        // Held there, so that nothing but the balance of forces is looked at.
        (state.forward, state.left, state.slope) = (20.0, 0.0, slope);
        state.push_left = push_left;
        let air = build.drag * 400.0;
        state.push_forward = (-(front * cos + aside * sin + rear + air) / build.mass - more) / 0.98;
        step(&PARAMS, build, &mut state, Aids::NONE, &Sensors { wheel_spin, steering, brake, ..rolling(0.0) }, DT);
    }
    state.looseness
}

#[test]
fn only_ground_that_gives_way_is_loose() {
    let build = Build { ahead: [1.1, -1.4], radius: [0.27, 0.34], brake_torque: [1200.0, 300.0], ..BUILD };
    for (steering, push_left) in [(0.0, 0.0), (0.8, 6.0), (-0.8, -6.0), (1.0, 3.0)] {
        for slope in [0.0, 2.0, -2.0] {
            assert!(looseness(&build, steering, push_left, slope, 0.8) < 0.01);
            assert!(near(looseness(&build, steering, push_left, slope, 1.4), 0.5, 0.03));
            assert!(looseness(&build, steering, push_left, slope, 2.0) > 0.95);
        }
    }
}

/// A car understeers more the faster it goes, and what it turns beyond that is its tail.
#[test]
fn a_tail_that_comes_out_gets_its_tyres_back() {
    let speed = 39.0;
    let steering = 0.1;
    let steered = steering * BUILD.steering_lock * speed / (2.4 + 0.0025 * speed * speed);
    let rear_brake = |yaw_rate: f64| {
        let mut state = initial();
        let turning = Sensors { yaw_rate, steering, ..rolling(speed) };
        run(&mut state, Aids::ALL, &turning, 200);
        let slips = Sensors { wheel_spin: turning.wheel_spin.map(|spin| 0.93 * spin), brake: 1.0, ..turning };
        run(&mut state, Aids::ALL, &slips, 30).brakes[2]
    };
    assert!(near(rear_brake(steered + 0.1), rear_brake(steered), 0.05));
    assert!(rear_brake(steered + 0.45) < rear_brake(steered) - 0.1);
}

/// The slide counts, and not that the body points a little to the outside in a slow turn.
#[test]
fn traction_control_takes_back_more_when_the_tail_comes_out() {
    let throttle = |left: f64| {
        let mut state = initial();
        let sensors = Sensors { yaw_rate: 0.5, ..rolling(15.0) };
        run(&mut state, Aids::ALL, &sensors, 200);
        let mut caps = Caps::OPEN;
        for _ in 0..60 {
            state.left = left;
            let [a, b, c, d] = sensors.wheel_spin;
            let spins = Sensors { wheel_spin: [a, b, 1.08 * c, 1.08 * d], throttle: 1.0, ..sensors };
            caps = run(&mut state, Aids::ALL, &spins, 1);
        }
        caps.throttle
    };
    assert!(near(throttle(0.0), throttle(1.0), 0.02) && throttle(-1.0) < throttle(0.0) - 0.05);
}
