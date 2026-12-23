//! What the suspension has to take: a step in the road, and a fall.

use crate::drive::{Driver, Run, cruising_gear, rolling};
use crate::report::Report;
use crate::roads::Kerb;
use sim::{Car, State};
use tb_types::{ControlInput, Plane, Road};

const STEP: f64 = 0.05;
const DROP: f64 = 0.20;
/// The slowest motion is the body's, at 1.8 Hz and over half of critical. Its swing is gone by then.
const SETTLED_AFTER: f64 = 3.0;
/// A car that lands without rolling keeps a millimetre: its wheels move apart as it sinks, and the tyres hold them there.
const TOLERANCE: f64 = 0.002;

pub fn bumps(car: &Car, report: &mut Report) {
    for (speed, height) in [(20.0, STEP), (40.0, STEP), (40.0, -STEP)] {
        let way = if height > 0.0 { "up" } else { "down" };
        let name = format!("5 cm {way} at {speed} m/s");
        report.title(&format!("bumps: {name}"));
        let start = rolling(car, speed, cruising_gear(car, speed));
        // The nose of the car gets there after half a second.
        let road = Kerb { at: 0.5 * speed, height };
        settle(car, report, &name, road, start, height, speed);
    }
    for speed in [0.0, 20.0] {
        let name = format!("20 cm drop at {speed} m/s");
        report.title(&format!("bumps: {name}"));
        let gear = if speed > 0.0 { cruising_gear(car, speed) } else { 0 };
        let mut start = rolling(car, speed, gear);
        start.chassis.position.z += DROP;
        settle(car, report, &name, Plane::FLAT, start, 0.0, speed);
    }
}

/// Compares with the same car at the same speed that nothing happens to, whose ground is lower by `raised`.
fn settle<R: Road>(car: &Car, report: &mut Report, name: &str, road: R, start: State, raised: f64, speed: f64) {
    let mut run = Run::new(car, road, start);
    let mut level = Run::new(car, Plane::FLAT, rolling(car, speed, start.powertrain.gear as usize));
    let driver = Driver::new(car);
    let (mut most_load, mut highest, mut lowest) = (0.0_f64, 0.0_f64, 1.0_f64);
    let (mut off, mut swing) = (0.0_f64, 0.0_f64);
    let end = 0.5 + SETTLED_AFTER;
    while run.seconds() < end + 0.5 {
        let input = held(&driver, &run.state, speed);
        let level_input = held(&driver, &level.state, speed);
        if !run.step(&input) || !level.step(&level_input) {
            break;
        }
        for load in run.feedback.loads {
            most_load = most_load.max(load);
        }
        let height = run.state.chassis.position.z;
        highest = highest.max(height);
        lowest = lowest.min(height);
        if run.seconds() > end {
            off = off.max((height - raised - level.state.chassis.position.z).abs());
            let turning = run.state.chassis.angular_velocity;
            swing = swing.max(turning.x.abs().max(turning.y.abs()));
        }
    }
    run.check_fault(report);
    let has_settled = run.fault.is_none() && level.fault.is_none();
    report.note(&format!("the most on one wheel is {most_load:.0} N, and the body is {lowest:.3} to {highest:.3} m high"));
    let off = if has_settled { off } else { f64::NAN };
    report.of("Bump and landing").at_most(&format!("height off after {SETTLED_AFTER} s, {name}"), off, TOLERANCE, "m");
    report.at_most("roll and pitch by then", swing, 0.005, "rad/s");
}

fn held(driver: &Driver, state: &State, speed: f64) -> ControlInput {
    let throttle = if speed > 0.0 { driver.hold(state, speed) } else { 0.0 };
    driver.input(0.0, throttle, 0.0)
}
