//! What the car does in a few plain manoeuvres, as numbers and with no verdict. `simlab/check/handling.py` compares them
//! with a model of its own.

use crate::drive::{Driver, Run, cruising_gear, rolling, speed, yaw_rate};
use crate::report::Report;
use sim::Car;
use tb_types::{ControlInput, Plane};

/// One line for each, with words between spaces: what was done, and then a name before each number.
pub fn numbers(car: &Car, report: &mut Report) {
    let mut has_fault = false;
    for (target, angle) in [(20.0, 0.02), (20.0, 0.04), (20.0, 0.08), (20.0, -0.08), (30.0, 0.012), (30.0, 0.03), (30.0, 0.08)] {
        has_fault |= corner(car, target, angle);
    }
    for pedal in [0.2, 0.4, 0.55, 1.0] {
        has_fault |= brake(car, pedal);
    }
    for angle in [0.012, 0.03] {
        has_fault |= step(car, angle);
    }
    report.holds("fault", !has_fault, if has_fault { "some" } else { "none" }, "none");
}

/// Steered in over a second, held for nine, and averaged over the last.
fn corner(car: &Car, target: f64, angle: f64) -> bool {
    let mut run = Run::new(car, Plane::FLAT, rolling(car, target, cruising_gear(car, target)));
    let driver = Driver::new(car);
    let (mut now, mut turning, mut slip, mut steps) = (0.0, 0.0, 0.0, 0.0);
    let mut loads = [0.0; 4];
    while run.seconds() < 10.0 {
        let steering = angle / car.chassis.steering_lock * run.seconds().min(1.0);
        if !run.step(&driver.input(steering, driver.hold(&run.state, target), 0.0)) {
            break;
        }
        if run.seconds() > 9.0 {
            let chassis = &run.state.chassis;
            let velocity = chassis.orientation.inverse().rotate(chassis.velocity);
            steps += 1.0;
            now += velocity.x;
            turning += yaw_rate(&run.state);
            slip += elementary::atan2(velocity.y, velocity.x);
            for i in 0..4 {
                loads[i] += run.feedback.loads[i];
            }
        }
    }
    let share = 1.0 / f64::max(steps, 1.0);
    print!("corner angle {angle} speed {:.6} yaw_rate {:.6} slip {:.6}", now * share, turning * share, slip * share);
    println!(
        " load_fl {:.3} load_fr {:.3} load_rl {:.3} load_rr {:.3}",
        loads[0] * share,
        loads[1] * share,
        loads[2] * share,
        loads[3] * share
    );
    run.fault.is_some()
}

/// In neutral from 30 m/s, with the way from 25 to 10 m/s and the front wheels' load at 15 m/s.
fn brake(car: &Car, pedal: f64) -> bool {
    let mut run = Run::new(car, Plane::FLAT, rolling(car, 30.0, 0));
    let (mut from, mut to, mut front) = (f64::NAN, f64::NAN, f64::NAN);
    while run.seconds() < 60.0 && speed(&run.state) > 10.0 {
        if !run.step(&ControlInput { brake: pedal, ..ControlInput::NONE }) {
            break;
        }
        let (now, x) = (speed(&run.state), run.state.chassis.position.x);
        if now <= 25.0 && from.is_nan() {
            from = x;
        }
        if now <= 15.0 && front.is_nan() {
            front = run.feedback.loads[0] + run.feedback.loads[1];
        }
        to = x;
    }
    println!("brake pedal {pedal} way {:.6} front_load {front:.3}", to - from);
    run.fault.is_some()
}

/// The yaw rate at some times after the steering has jumped, at 30 m/s.
fn step(car: &Car, angle: f64) -> bool {
    let target = 30.0;
    let mut run = Run::new(car, Plane::FLAT, rolling(car, target, cruising_gear(car, target)));
    let driver = Driver::new(car);
    while run.seconds() < 2.0 && run.step(&driver.input(0.0, driver.hold(&run.state, target), 0.0)) {}
    print!("step angle {angle} speed {:.6}", speed(&run.state));
    let steering = angle / car.chassis.steering_lock;
    for milliseconds in [50, 100, 150, 200, 300, 500, 1000, 2000] {
        while run.seconds() < 2.0 + milliseconds as f64 / 1000.0 {
            if !run.step(&driver.input(steering, driver.hold(&run.state, target), 0.0)) {
                break;
            }
        }
        print!(" t{milliseconds} {:.6}", yaw_rate(&run.state));
        if run.fault.is_some() {
            break;
        }
    }
    println!();
    run.fault.is_some()
}
