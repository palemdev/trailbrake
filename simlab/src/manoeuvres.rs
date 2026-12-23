//! The manoeuvres along a straight line that check the physics. Each compares what the car does with `estimate`.

use crate::drive::{Driver, Run, rolling, speed, standing_on};
use crate::estimate::{Estimate, KMH};
use crate::report::{Report, shown};
use math::{Vec3, vec3};
use sim::Car;
use tb_types::{ControlInput, Plane};

const SETTLING: f64 = 2.0;

pub fn rest(car: &Car, report: &mut Report) {
    let level = vec3(0.0, 0.0, 1.0);
    let run = stand(car, report, "flat, no brakes", level, 0.0);
    let estimate = Estimate::of(car);
    let chassis = &run.state.chassis;
    report.of("Static").near("height of the centre of mass", chassis.position.z, car.chassis.mass_height, 0.001, "m");
    let mut most_travel = 0.0_f64;
    for i in 0..4 {
        most_travel = most_travel.max(chassis.travel[i].abs());
    }
    report.of("Static").at_most("travel from the design position", most_travel, 0.001, "m");
    let loads = &run.feedback.loads;
    report.within_percent("front axle's load", loads[0] + loads[1], estimate.front_load, 1.0, "N");
    report.within_percent("rear axle's load", loads[2] + loads[3], estimate.rear_load, 1.0, "N");
    // A left side as heavy as the right one is what the symmetric data gives.
    report.near("left side's surplus load", run.load_to_left(), 0.0, 0.001 * estimate.weight(), "N");

    stand(car, report, "10% slope, braked", vec3(-0.1, 0.0, 1.0).normalized_or(level), 1.0);
    stand(car, report, "10% bank, braked", vec3(0.0, -0.1, 1.0).normalized_or(level), 1.0);
}

/// Lets the car settle, and then watches for 60 s whether it moves.
fn stand<'a>(car: &'a Car, report: &mut Report, name: &str, normal: Vec3, brake: f64) -> Run<'a, Plane> {
    report.title(&format!("rest: {name}"));
    let input = ControlInput { brake, ..ControlInput::NONE };
    let mut run = Run::new(car, Plane { normal, ..Plane::FLAT }, standing_on(car, normal));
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
    report.of("Standstill").at_most(&format!("drift in 60 s, {name}"), drift, 0.01, "m");
    let weight = Estimate::of(car).weight() * normal.z;
    report.of("Static").within_percent(&format!("wheel loads, {name}"), run.load(), weight, 0.1, "N");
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
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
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
        let name = if is_limited { "0 to 100 km/h, slip limited" } else { "0 to 100 km/h, full throttle" };
        report.of("Launch and acceleration").within_percent(name, run.seconds(), expected.seconds, 5.0, "s");
        report.note(&format!("{shifts} shifts, and {} in the estimate", expected.shifts));
        report.at_most("rear tyres' greatest slip", most_slip, 1.4 * driver.rear_slip, "");
        report.near("sideways drift", run.state.chassis.position.y, 0.0, 0.01, "m");
    }
}

pub fn brake(car: &Car, report: &mut Report) {
    let best = Estimate::of(car).braking_distance(100.0 * KMH);
    report.title("brake: 100 km/h to rest at the limit, in neutral");
    if let Some(distance) = stop(car, report, false) {
        report.of("Braking").within_percent("100 to 0 km/h at the limit", distance, best, 5.0, "m");
    }
    report.title("brake: 100 km/h to rest with the pedal down");
    if let Some(distance) = stop(car, report, true) {
        report.at_least("distance, against the best one", distance, 0.95 * best, "m");
    }
}

/// The distance from 100 km/h. The car brakes from a little more, so that it has pitched by then.
fn stop(car: &Car, report: &mut Report, locks: bool) -> Option<f64> {
    let mut start_state = rolling(car, 115.0 * KMH, 0);
    // A locked wheel has no direction, so nothing but the car's own balance answers a nudge.
    start_state.chassis.angular_velocity.z = if locks { 0.02 } else { 0.0 };
    let mut run = Run::new(car, Plane::FLAT, start_state);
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
        report.of("Braking").holds("stop", false, &format!("none in {stopped_at:.1} s"), "from 100 km/h to 0.05 m/s");
        return None;
    }
    let slid = (run.state.chassis.position - end).length();
    report.at_most("movement in the 2 s after", slid, 0.05, "m");
    let heading = if locks { "heading after a nudge with locked wheels" } else { "heading after a stop at the limit" };
    let nose = run.state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
    report.of("Braking").near(heading, elementary::atan2(nose.y, nose.x), 0.0, 0.02, "rad");
    Some((end - start).length())
}
