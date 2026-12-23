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
}
