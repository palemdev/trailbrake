//! The manoeuvres that check the physics. Each compares what the car does with `estimate`.

use crate::drive::{Driver, FLAT, NO_INPUT, Run, cruising_gear, rolling, speed, standing_on, yaw_rate};
use crate::estimate::{Estimate, GRAVITY, KMH};
use crate::report::{Report, shown};
use s2_math::{Vec3, vec3};
use s2_sim::{Car, ControlInput, Plane};

const SETTLING: f64 = 2.0;

pub fn rest(car: &Car, report: &mut Report) {
    let level = vec3(0.0, 0.0, 1.0);
    let run = stand(car, report, "flat ground, no brakes", level, 0.0);
    let estimate = Estimate::of(car);
    let chassis = &run.state.chassis;
    report.near("height of the centre of mass", chassis.position.z, car.chassis.mass_height, 0.001, "m");
    let mut most_travel = 0.0_f64;
    for i in 0..4 {
        most_travel = most_travel.max(chassis.travel[i].abs());
    }
    report.at_most("travel from the design position", most_travel, 0.001, "m");
    let loads = &run.feedback.loads;
    report.within_percent("front axle's load", loads[0] + loads[1], estimate.front_load, 1.0, "N");
    report.within_percent("rear axle's load", loads[2] + loads[3], estimate.rear_load, 1.0, "N");
    // A left side as heavy as the right one is what the symmetric data gives.
    report.near("left side's surplus load", run.load_to_left(), 0.0, 0.001 * estimate.weight(), "N");

    stand(car, report, "10% slope, brakes held", vec3(-0.1, 0.0, 1.0).normalized_or(level), 1.0);
    stand(car, report, "10% bank, brakes held", vec3(0.0, -0.1, 1.0).normalized_or(level), 1.0);
}

/// Lets the car settle, and then watches for 60 s whether it moves.
fn stand<'a>(car: &'a Car, report: &mut Report, name: &str, normal: Vec3, brake: f64) -> Run<'a> {
    report.title(&format!("rest: {name}"));
    let input = ControlInput { brake, ..NO_INPUT };
    let mut run = Run::new(car, Plane { normal, grip: 1.0 }, standing_on(car, normal));
    let start = run.state.chassis.position;
    while run.seconds() < SETTLING && run.step(&input) {}
    let settled = run.state.chassis.position;
    let mut drift = 0.0_f64;
    while run.seconds() < SETTLING + 60.0 && run.step(&input) {
        drift = drift.max((run.state.chassis.position - settled).length());
    }
    run.check_fault(report);
    let moved = shown((settled - start).length());
    report.note(&format!("settling moved it by {moved} m in the first {SETTLING} s"));
    report.at_most("greatest drift in 60 s", drift, 0.01, "m");
    let weight = Estimate::of(car).weight() * normal.z;
    report.within_percent("sum of the wheel loads", run.load(), weight, 0.1, "N");
    run
}

pub fn launch(car: &Car, report: &mut Report) {
    report.title("launch: 0 to 100 km/h, with a driver who limits the slip");
    pull_away(car, report, true);
    report.title("launch: 0 to 100 km/h at plain full throttle");
    pull_away(car, report, false);
}

fn pull_away(car: &Car, report: &mut Report, is_limited: bool) {
    let target = 100.0 * KMH;
    let mut run = Run::new(car, FLAT, s2_sim::initial(car));
    let mut driver = Driver::new(car);
    let mut shifts = 0;
    let mut most_slip = 0.0_f64;
    while speed(&run.state) < target && run.seconds() < 30.0 {
        if driver.shift_up_if_due(&run.state) {
            shifts += 1;
            let (at, gear) = (speed(&run.state) / KMH, run.state.powertrain.gear);
            report.note(&format!("{:.3} s  {at:.1} km/h  shift up from gear {gear}", run.seconds()));
        }
        let throttle = if is_limited { driver.accelerate(&run.state) } else { 1.0 };
        if !run.step(&driver.input(0.0, throttle, 0.0)) {
            break;
        }
        most_slip = most_slip.max(driver.drive_slip(&run.state));
    }
    run.check_fault(report);
    let expected = Estimate::of(car).launch(target);
    let reached = speed(&run.state);
    report.at_least("speed reached within 30 s", reached / KMH, 100.0, "km/h");
    if reached >= target {
        report.within_percent("time to 100 km/h", run.seconds(), expected.seconds, 5.0, "s");
        report.note(&format!("{shifts} shifts, and {} in the estimate", expected.shifts));
        report.at_most("rear tyres' greatest slip", most_slip, 1.4 * driver.rear_slip, "");
        report.near("sideways drift", run.state.chassis.position.y, 0.0, 0.01, "m");
    }
}

pub fn brake(car: &Car, report: &mut Report) {
    let best = Estimate::of(car).braking_distance(100.0 * KMH);
    report.title("brake: 100 km/h to rest at the limit, in neutral");
    if let Some(distance) = stop(car, report, false) {
        report.within_percent("distance", distance, best, 5.0, "m");
    }
    report.title("brake: 100 km/h to rest with the pedal down");
    if let Some(distance) = stop(car, report, true) {
        report.at_least("distance, against the best one", distance, 0.95 * best, "m");
    }
}

/// The distance from 100 km/h. The car brakes from a little more, so that it has pitched by then.
fn stop(car: &Car, report: &mut Report, locks: bool) -> Option<f64> {
    let mut run = Run::new(car, FLAT, rolling(car, 115.0 * KMH, 0));
    let driver = Driver::new(car);
    let mut start = run.state.chassis.position;
    let mut is_timed = false;
    while speed(&run.state) > 0.05 && run.seconds() < 20.0 {
        if !is_timed && speed(&run.state) <= 100.0 * KMH {
            is_timed = true;
            start = run.state.chassis.position;
        }
        let pedal = if locks { 1.0 } else { driver.brake(&run.state) };
        if !run.step(&driver.input(0.0, 0.0, pedal)) {
            break;
        }
    }
    let has_stopped = speed(&run.state) <= 0.05 && is_timed;
    let stopped_at = run.seconds();
    let end = run.state.chassis.position;
    while run.seconds() < stopped_at + 2.0 && run.step(&driver.input(0.0, 0.0, 1.0)) {}
    run.check_fault(report);
    report.at_most("speed at the end", speed(&run.state).abs(), 0.05, "m/s");
    if !has_stopped {
        report.holds("stop", false, &format!("not from 100 km/h to 0.05 m/s in {stopped_at:.1} s"));
        return None;
    }
    let slid = (run.state.chassis.position - end).length();
    report.at_most("movement in the 2 s after", slid, 0.05, "m");
    let nose = run.state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
    report.near("change in heading", nose.y.atan2(nose.x), 0.0, 0.02, "rad");
    Some((end - start).length())
}

struct Cornering {
    speed: f64,
    /// Yaw rate by speed, which is the lateral acceleration in a steady turn.
    turning: f64,
    felt: f64,
    to_left: f64,
    rack_force: f64,
    has_fault: bool,
}

pub fn corner(car: &Car, report: &mut Report) {
    // By geometry, 0.2 g at 20 m/s, where the tyres are still linear.
    let estimate = Estimate::of(car);
    let angle = estimate.wheelbase * 0.2 * GRAVITY / 400.0;
    report.title("corner: steady steering to the left at 20 m/s");
    report.note(&format!("the road wheels turn by {} rad", shown(angle)));
    let left = turn(car, report, angle);
    let expected = estimate.lateral_acceleration(left.speed, angle);
    report.near("speed held", left.speed, 20.0, 0.5, "m/s");
    let signs = format!("{} and {} m/s^2, expected both to the left, above 0", shown(left.turning), shown(left.felt));
    report.holds("sign, by yaw rate and as felt", left.turning > 0.0 && left.felt > 0.0, &signs);
    report.within_percent("yaw rate by speed", left.turning, expected, 10.0, "m/s^2");
    // The body leans outwards by a few degrees per g, so it feels a few percent more, from gravity.
    report.within_percent("lateral acceleration felt", left.felt, left.turning, 15.0, "m/s^2");
    // The overturning moment over half the track.
    let half_track = 0.25 * (car.chassis.front.track + car.chassis.rear.track);
    let surplus = estimate.mass * left.turning * estimate.mass_height / half_track;
    report.within_percent("right side's surplus load", -left.to_left, surplus, 15.0, "N");
    report.at_most("rack force, which centres", left.rack_force, 0.0, "N");

    report.title("corner: the same to the right");
    let right = turn(car, report, -angle);
    if !left.has_fault && !right.has_fault {
        let slack = 0.01 * left.turning.abs();
        report.near("yaw rate by speed, mirrored", right.turning, -left.turning, slack, "m/s^2");
        report.holds("rack force, mirrored", right.rack_force >= 0.0, &format!("{} N", shown(right.rack_force)));
    }
}

/// Averages over the last of six seconds.
fn turn(car: &Car, report: &mut Report, angle: f64) -> Cornering {
    let target = 20.0;
    let mut run = Run::new(car, FLAT, rolling(car, target, cruising_gear(car, target)));
    let driver = Driver::new(car);
    let steering = angle / car.chassis.steering_lock;
    let mut sum = Cornering { speed: 0.0, turning: 0.0, felt: 0.0, to_left: 0.0, rack_force: 0.0, has_fault: false };
    let mut steps = 0.0;
    while run.seconds() < 6.0 {
        // It steers in over half a second.
        let share = (2.0 * run.seconds()).min(1.0);
        let input = driver.input(steering * share, driver.hold(&run.state, target), 0.0);
        if !run.step(&input) {
            break;
        }
        if run.seconds() > 5.0 {
            let now = speed(&run.state);
            steps += 1.0;
            sum.speed += now;
            sum.turning += now * yaw_rate(&run.state);
            sum.felt += run.feedback.acceleration.y;
            sum.to_left += run.load_to_left();
            sum.rack_force += run.feedback.rack_force;
        }
    }
    run.check_fault(report);
    let share = 1.0 / f64::max(steps, 1.0);
    Cornering {
        speed: sum.speed * share,
        turning: sum.turning * share,
        felt: sum.felt * share,
        to_left: sum.to_left * share,
        rack_force: sum.rack_force * share,
        has_fault: run.fault.is_some(),
    }
}
