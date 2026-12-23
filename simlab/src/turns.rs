//! The turns that check the physics. Each compares what the car does with `bicycle`.

use crate::bicycle::{Bicycle, rise_time};
use crate::drive::{Driver, Run, cruising_gear, rolling, speed, yaw_rate};
use crate::estimate::{Estimate, GRAVITY};
use crate::report::{Report, shown};
use sim::Car;
use tb_types::{DT, Plane};

struct Cornering {
    speed: f64,
    /// Yaw rate by speed, which is the lateral acceleration in a steady turn.
    turning: f64,
    felt: f64,
    to_left: f64,
    rack_force: f64,
    has_fault: bool,
}

/// The same car with an open differential and tyres that have no trail. Nothing then turns it back, so
/// this shows an error of the tyres or the suspension that the differential would hide.
fn freed(car: &Car) -> Car {
    let mut free = car.clone();
    free.powertrain.differential_preload = 0.0;
    free.powertrain.differential_ramp = 0.0;
    free.powertrain.differential_coast_ramp = 0.0;
    free.front_tyre.trail = 0.0;
    free.rear_tyre.trail = 0.0;
    free
}

pub fn corner(car: &Car, report: &mut Report) {
    // By geometry, 0.2 g at 20 m/s, where the tyres are still linear.
    let estimate = Estimate::of(car);
    let angle = estimate.wheelbase * 0.2 * GRAVITY / 400.0;
    report.title("corner: steady steering to the left at 20 m/s");
    let left = turn(car, report, angle);
    report.near("speed held", left.speed, 20.0, 0.5, "m/s");
    let signs = format!("{} and {} m/s^2", shown(left.turning), shown(left.felt));
    let is_to_left = left.turning > 0.0 && left.felt > 0.0;
    report.holds("sign, by yaw rate and as felt", is_to_left, &signs, "both to the left, above 0");
    compare(car, report, &left, angle);
    // The body leans outwards by a few degrees per g, so it feels a few percent more, from gravity.
    report.within_percent("lateral acceleration felt", left.felt, left.turning, 15.0, "m/s^2");
    // The overturning moment over half the track.
    let half_track = 0.25 * (car.chassis.front.track + car.chassis.rear.track);
    let surplus = estimate.mass * left.turning * estimate.mass_height / half_track;
    report.within_percent("right side's surplus load", -left.to_left, surplus, 15.0, "N");
    // It has to pull the wheels back to the right, and with a force that a driver can feel.
    report.of("Steering torque").at_most("rack force in a turn to the left", left.rack_force, -50.0, "N");

    report.title("corner: the same to the right");
    let right = turn(car, report, -angle);
    if !left.has_fault && !right.has_fault {
        let slack = 0.01 * left.turning.abs();
        report.near("yaw rate by speed, mirrored", right.turning, -left.turning, slack, "m/s^2");
        report.of("Steering torque").at_least("rack force in a turn to the right", right.rack_force, 50.0, "N");
    }

    report.title("corner: twice the angle");
    let more = turn(car, report, 2.0 * angle);
    compare(car, report, &more, 2.0 * angle);
    // At one angle, the differential is just at its limit and could hide what else is wrong.
    let free = freed(car);
    for share in [1.0, 2.0] {
        report.title(&format!("corner: {share} times the angle, with an open differential and no trail"));
        let seen = turn(&free, report, share * angle);
        compare(&free, report, &seen, share * angle);
    }
}

fn compare(car: &Car, report: &mut Report, seen: &Cornering, angle: f64) {
    let expected = Bicycle::of(car).respond(seen.speed, angle);
    report.note(&format!("the road wheels turn by {} rad", shown(angle)));
    report.within_percent("yaw rate by speed", seen.turning, expected.yaw_rate * seen.speed, 5.0, "m/s^2");
}

/// Averages over the last of six seconds.
fn turn(car: &Car, report: &mut Report, angle: f64) -> Cornering {
    let target = 20.0;
    let mut run = Run::new(car, Plane::FLAT, rolling(car, target, cruising_gear(car, target)));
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

pub const RADIUS: f64 = 50.0;

pub struct Circle {
    /// The most lateral acceleration while the car was still on the circle, to 2% of its radius.
    pub peak: f64,
    /// Of the road wheels in rad, when the lateral acceleration first got to 8 m/s^2.
    steering: f64,
}

pub fn skidpad(car: &Car, report: &mut Report) {
    report.title("skidpad: a circle of 50 m, ever faster");
    let seen = circle(car, report);
    report.of("Skidpad").within_percent("peak lateral acceleration", seen.peak, Bicycle::of(car).peak(RADIUS), 5.0, "m/s^2");

    // More of the load transfer then is in front, where the tyres lose grip by it.
    report.title("skidpad: the same with twice the anti-roll bar in front");
    let mut stiff = car.clone();
    stiff.chassis.front.anti_roll *= 2.0;
    let stiffer = circle(&stiff, report);
    report.of("Skidpad").within_percent("peak with a stiffer front bar", stiffer.peak, Bicycle::of(&stiff).peak(RADIUS), 5.0, "m/s^2");
    report.at_most("the same, against the car as it is", stiffer.peak, seen.peak, "m/s^2");
    report.of("Skidpad").at_least("steering at 8 m/s^2, stiffer front bar", stiffer.steering, seen.steering, "rad");
}

/// Speeds up by 0.05 m/s each second and steers so that the path stays on the circle, until it can't.
pub fn circle(car: &Car, report: &mut Report) -> Circle {
    let start = 18.0;
    let wheelbase = Estimate::of(car).wheelbase;
    let mut run = Run::new(car, Plane::FLAT, rolling(car, start, cruising_gear(car, start)));
    let driver = Driver::new(car);
    let mut seen = Circle { peak: 0.0, steering: f64::NAN };
    let (mut angle, mut turning, mut curvature) = (0.0, 0.0, 0.0);
    while run.seconds() < 150.0 {
        let input = driver.input(
            angle / car.chassis.steering_lock,
            driver.hold(&run.state, start + 0.05 * run.seconds()),
            0.0,
        );
        if !run.step(&input) {
            break;
        }
        let (now, rate) = (speed(&run.state), yaw_rate(&run.state));
        // Averaged over a quarter of a second.
        turning += (now * rate - turning) * 4.0 * DT;
        curvature += (rate / now - curvature) * 4.0 * DT;
        angle += 6.0 * wheelbase * (1.0 / RADIUS - rate / now) * DT;
        if run.seconds() < 5.0 {
            continue;
        }
        if curvature * RADIUS < 0.98 {
            break;
        }
        seen.peak = seen.peak.max(turning);
        if turning >= 8.0 && seen.steering.is_nan() {
            seen.steering = angle;
        }
    }
    run.check_fault(report);
    report.note(&format!("left the circle after {:.1} s at {:.2} m/s", run.seconds(), speed(&run.state)));
    seen
}

/// A textbook bicycle has no differential, so at 30 m/s it turns this car half as much again as it does.
/// The car as it is goes against a bicycle with the differential's friction. The car without it is the
/// one that a linear model describes, and it is checked too.
pub fn step_steer(car: &Car, report: &mut Report) {
    report.title("step steer: 0.012 rad at 30 m/s");
    step(car, report, "");
    report.title("step steer: the same with an open differential and no trail");
    step(&freed(car), report, ", open differential");
    report.title("step steer: 0.08 rad at 30 m/s, beyond what the tyres hold");
    for (side, name) in [(1.0, "left"), (-1.0, "right")] {
        overdo(car, report, side, name);
    }
}

/// The front tyres slide, and the car has to settle into a wide turn instead of spinning or swinging.
fn overdo(car: &Car, report: &mut Report, side: f64, name: &str) {
    let (target, angle) = (30.0, 0.08);
    let mut run = Run::new(car, Plane::FLAT, rolling(car, target, cruising_gear(car, target)));
    let driver = Driver::new(car);
    while run.seconds() < 2.0 && run.step(&driver.input(0.0, driver.hold(&run.state, target), 0.0)) {}
    let steering = side * angle / car.chassis.steering_lock;
    let (mut most_drift, mut low, mut high) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
    while run.seconds() < 8.0 && run.step(&driver.input(steering, driver.hold(&run.state, target), 0.0)) {
        let chassis = &run.state.chassis;
        let velocity = chassis.orientation.inverse().rotate(chassis.velocity);
        most_drift = most_drift.max(elementary::atan2(velocity.y, velocity.x).abs());
        if run.seconds() > 6.0 {
            let turning = side * yaw_rate(&run.state) * speed(&run.state);
            low = low.min(turning);
            high = high.max(turning);
        }
    }
    run.check_fault(report);
    report.at_least(&format!("lateral acceleration to the {name}"), low, 8.0, "m/s^2");
    let what = format!("greatest slip angle of the car, to the {name}");
    report.of("Step steer").at_most(&what, most_drift, 0.2, "rad");
    report.of("Step steer").at_most(&format!("swing after 4 s at the limit, {name}"), high - low, 0.2, "m/s^2");
}

fn step(car: &Car, report: &mut Report, name: &str) {
    let (target, angle) = (30.0, 0.012);
    let mut run = Run::new(car, Plane::FLAT, rolling(car, target, cruising_gear(car, target)));
    let driver = Driver::new(car);
    while run.seconds() < 2.0 && run.step(&driver.input(0.0, driver.hold(&run.state, target), 0.0)) {}
    let mut rates: Vec<f64> = Vec::new();
    let steering = angle / car.chassis.steering_lock;
    while run.seconds() < 8.0 && run.step(&driver.input(steering, driver.hold(&run.state, target), 0.0)) {
        rates.push(yaw_rate(&run.state));
    }
    run.check_fault(report);
    let (mut sum, mut count) = (0.0, 0.0);
    for i in rates.len() / 2..rates.len() {
        sum += rates[i];
        count += 1.0;
    }
    let steady = sum / f64::max(count, 1.0);
    let held = speed(&run.state);
    let expected = Bicycle::of(car).respond(held, angle);
    // The driver holds it loosely, and the tyres' drag takes a little.
    report.near("speed held", held, target, 1.0, "m/s");
    report.of("Step steer").within_percent(&format!("yaw rate by angle{name}"), steady / angle, expected.yaw_rate / angle, 10.0, "1/s");
    report.of("Step steer").within_percent(&format!("time to 90% of it{name}"), rise_time(&rates, steady), expected.rise_time, 10.0, "s");
}
