//! What the powertrain and the air decide: how the car coasts, how fast each gear is, and driving backwards.

use crate::drive::{Driver, Run, rolling, speed, yaw_rate};
use crate::estimate::{Estimate, SHIFT_POINT};
use crate::report::{Report, shown};
use sim::Car;
use tb_types::{ControlInput, Plane};

pub fn coast(car: &Car, report: &mut Report) {
    let estimate = Estimate::of(car);
    let start = 30.0;
    for (gear, name) in [(0, "in neutral"), (3, "in third gear")] {
        report.title(&format!("coast: 30 m/s to rest {name}"));
        let mut run = Run::new(car, Plane::FLAT, rolling(car, start, gear));
        // A car that is set down at speed first settles onto its springs.
        while run.seconds() < 1.0 && run.step(&ControlInput::NONE) {}
        let from = run.state.chassis;
        let (first, mut slowest, mut gain) = (speed(&run.state), speed(&run.state), 0.0_f64);
        while run.seconds() < 400.0 && slowest > 0.0 && run.step(&ControlInput::NONE) {
            let now = speed(&run.state);
            gain = gain.max(now - slowest);
            slowest = slowest.min(now);
        }
        let stopped_at = run.seconds();
        let distance = (run.state.chassis.position - from.position).length();
        while run.seconds() < stopped_at + 5.0 && run.step(&ControlInput::NONE) {}
        run.check_fault(report);
        report.note(&format!("at rest after {stopped_at:.1} s and {distance:.0} m"));
        report.of("Coast-down").at_most(&format!("greatest gain of speed, {name}"), gain, 0.0001, "m/s");
        let left = speed(&run.state).abs();
        report.of("Coast-down").at_most(&format!("speed 5 s after it stops, {name}"), left, 0.001, "m/s");
        if gear == 0 {
            report.within_percent("distance", distance, estimate.coasting_distance(first), 5.0, "m");
        }
    }
}

pub fn gearing(car: &Car, report: &mut Report) {
    let estimate = Estimate::of(car);
    let limit = car.powertrain.speed_limit;
    report.title("gearing: full throttle against the limiter, without the air");
    // The top gear can't get there against the air.
    let mut airless = car.clone();
    airless.chassis.drag = 0.0;
    airless.chassis.downforce_front = 0.0;
    airless.chassis.downforce_rear = 0.0;
    for gear in 1..car.powertrain.gear_ratios.len() + 1 {
        let expected = limit / estimate.ratio(gear) * estimate.rear_radius;
        let mut run = Run::new(&airless, Plane::FLAT, rolling(&airless, SHIFT_POINT * expected, gear));
        let input = ControlInput { throttle: 1.0, ..ControlInput::NONE };
        let (mut sum, mut steps) = (0.0, 0.0);
        while run.seconds() < 8.0 && run.step(&input) {
            if run.seconds() > 7.0 {
                let spin = &run.state.powertrain.wheel_spin;
                sum += 0.5 * (spin[2] + spin[3]) * estimate.rear_radius;
                steps += 1.0;
            }
        }
        run.check_fault(report);
        report.of("Gearing").within_percent(&format!("wheel speed in gear {gear}"), sum / steps, expected, 1.0, "m/s");
    }

    let (gear, expected) = estimate.top_speed();
    report.title(&format!("gearing: top speed, which is in gear {gear}"));
    let mut run = Run::new(car, Plane::FLAT, rolling(car, 0.9 * expected, gear));
    let input = ControlInput { throttle: 1.0, ..ControlInput::NONE };
    let mut before = 0.0;
    while run.seconds() < 120.0 && run.step(&input) {
        if run.seconds() < 119.0 {
            before = speed(&run.state);
        }
    }
    run.check_fault(report);
    let top = speed(&run.state);
    report.near("gain in the last second", top - before, 0.0, 0.001, "m/s");
    report.of("Gearing").within_percent("top speed", top, expected, 3.0, "m/s");
}

pub fn reverse(car: &Car, report: &mut Report) {
    let estimate = Estimate::of(car);
    let parts = &car.powertrain;
    let radius = estimate.rear_radius;
    let driver = Driver::new(car);
    report.title("reverse: from rest to the limiter, and back to rest on a quarter of the brakes");
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    // From first through neutral.
    let into_reverse = ControlInput { shift_down: 2, ..ControlInput::NONE };
    while run.seconds() < 1.0 && run.step(&into_reverse) {}
    report.holds("gear", run.state.powertrain.gear == -1, &format!("{}", run.state.powertrain.gear), "-1");
    while run.seconds() < 15.0 {
        let throttle = driver.accelerate_backwards(&run.state);
        if !run.step(&ControlInput { throttle, ..into_reverse }) {
            break;
        }
    }
    let fastest = -speed(&run.state);
    let expected = parts.speed_limit / (parts.reverse_ratio * parts.final_ratio) * radius;
    report.of("Reverse").within_percent("speed backwards at the limiter", fastest, expected, 1.0, "m/s");

    // In neutral, so that the engine doesn't brake too.
    let neutral = ControlInput { shift_up: 1, ..into_reverse };
    let shifted_at = run.seconds();
    while run.seconds() < shifted_at + 0.5 && run.step(&neutral) {}
    // Backwards, the load moves off the front wheels, which have most of the brakes. Half the pedal locks them.
    let brakes = ControlInput { brake: 0.25, ..neutral };
    let (from, begun) = (run.state.chassis.position, -speed(&run.state));
    let braked_at = run.seconds();
    while speed(&run.state) < -0.01 && run.seconds() < braked_at + 20.0 && run.step(&brakes) {}
    let distance = (run.state.chassis.position - from).length();
    let stopped_at = run.seconds();
    while run.seconds() < stopped_at + 2.0 && run.step(&brakes) {}
    let expected = estimate.easy_braking_distance(begun, 0.25);
    report.of("Reverse").within_percent("distance to rest on a quarter of the brakes", distance, expected, 5.0, "m");
    report.of("Reverse").at_most("speed 2 s after", speed(&run.state).abs(), 0.001, "m/s");
    report.near("sideways drift", run.state.chassis.position.y, 0.0, 0.01, "m");
    run.check_fault(report);

    report.title("reverse: a turn at 3 m/s, steered to the left");
    let angle = 0.1;
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    while run.seconds() < 1.0 && run.step(&into_reverse) {}
    while run.seconds() < 8.0 {
        let throttle = driver.hold_backwards(&run.state, 3.0);
        let steering = angle / car.chassis.steering_lock;
        if !run.step(&ControlInput { throttle, steering, ..into_reverse }) {
            break;
        }
    }
    let now = speed(&run.state);
    // The nose goes to the right. The rack turns both wheels alike, so the path follows from their angle.
    let expected = now * angle / estimate.wheelbase;
    report.note(&format!("at {} m/s", shown(now)));
    report.of("Reverse").within_percent("yaw rate, steered to the left", yaw_rate(&run.state), expected, 10.0, "rad/s");
    run.check_fault(report);
}
