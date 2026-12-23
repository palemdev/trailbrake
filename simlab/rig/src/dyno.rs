//! The engine and the driveline alone, with a dynamometer that holds the rear wheels at a speed.

use crate::chart::{Chart, Series, Stroke};
use crate::drive::{overall_ratio, rolling_radius};
use crate::report::Report;
use powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use sim::Car;
use tb_types::DT;

const RPM: f64 = std::f64::consts::PI / 30.0;
/// N m for each rad/s that a wheel is off its speed.
const HOLD: f64 = 50.0;

pub fn run(car: &Car, report: &mut Report) {
    engine(car, report);
    gears(car, report);
    differential(car, report);
}

fn pedals(throttle: f64) -> PowertrainInput {
    PowertrainInput {
        throttle,
        throttle_cap: 1.0,
        brake: [0.0; 4],
        shift_up: 0,
        shift_down: 0,
        ground_torque: [0.0; 4],
        rolling_limit: [0.0; 4],
        road_spin: 0.0,
        dt: DT,
    }
}

/// Until all is steady, with the rear wheels at these speeds.
fn held(car: &Car, gear: i32, wheels: [f64; 2], throttle: f64) -> (PowertrainState, PowertrainOutput) {
    let params = &car.powertrain;
    let cage = 0.5 * (wheels[0] + wheels[1]);
    let mut state = powertrain::initial(params);
    state.gear = gear;
    state.next_gear = gear;
    state.engine_speed = (cage * overall_ratio(car, gear)).max(params.idle_speed);
    state.wheel_spin = [cage, cage, wheels[0], wheels[1]];
    let mut input = pedals(throttle);
    let mut out = powertrain::step(params, &mut state, &input);
    for _ in 0..2500 {
        for side in 0..2 {
            let wheel = 2 + side;
            input.ground_torque[wheel] = HOLD * (wheels[side] - state.wheel_spin[wheel]) - out.drive_torque[wheel];
        }
        out = powertrain::step(params, &mut state, &input);
    }
    (state, out)
}

fn at_wheels(out: &PowertrainOutput) -> f64 {
    out.drive_torque[2] + out.drive_torque[3]
}

fn engine(car: &Car, report: &mut Report) {
    report.title("dyno: full and closed throttle in fourth gear");
    let params = &car.powertrain;
    let ratio = overall_ratio(car, 4);
    let mut torque = Series::new("crankshaft", Stroke::Line(0));
    let mut wheel_torque = Series::new("wheels / overall ratio", Stroke::Line(1));
    let mut closed = Series::new("wheels / overall ratio, closed throttle", Stroke::Line(2));
    let mut power = Series::new("crankshaft", Stroke::Line(0));
    let mut wheel_power = Series::new("wheels", Stroke::Line(1));
    let (mut best_torque, mut best_power, mut best_wheels) = ((0.0, 0.0), (0.0, 0.0), 0.0f64);
    let mut worst = 0.0f64;
    let last = params.speed_limit / RPM;
    for i in 0..61 {
        let rpm = 1500.0 + (last - 1500.0) * i as f64 / 60.0;
        let cage = rpm * RPM / ratio;
        let (state, out) = held(car, 4, [cage, cage], 1.0);
        let speed = state.engine_speed;
        let on_shafts = at_wheels(&out);
        torque.add(rpm, out.clutch_torque);
        wheel_torque.add(rpm, on_shafts / ratio);
        power.add(rpm, out.clutch_torque * speed / 1000.0);
        wheel_power.add(rpm, on_shafts * cage / 1000.0);
        best_torque = if out.clutch_torque > best_torque.1 { (rpm, out.clutch_torque) } else { best_torque };
        let kilowatts = out.clutch_torque * speed / 1000.0;
        best_power = if kilowatts > best_power.1 { (rpm, kilowatts) } else { best_power };
        best_wheels = best_wheels.max(on_shafts * cage / 1000.0);
        worst = worst.max((on_shafts / (out.clutch_torque * ratio) - params.efficiency).abs());
        let (_, out) = held(car, 4, [cage, cage], 0.0);
        closed.add(rpm, at_wheels(&out) / ratio);
    }
    // 200 hp is 149.1 kW.
    report.near("peak torque", best_torque.1, 215.0, 0.5, "N m");
    report.within("at", best_torque.0, 5300.0, 5700.0, "rpm");
    report.near("peak power", best_power.1, 149.1, 0.5, "kW");
    report.within("at", best_power.0, 6800.0, 7200.0, "rpm");
    report.near("peak power at the wheels", best_wheels, 149.1 * params.efficiency, 0.5, "kW");
    report.at_most("losses that aren't the efficiency's", worst, 1e-4, "of the torque");
    let title = "The driveline takes 8% of the torque under power, and adds to the engine's braking";
    let lines = vec![torque, wheel_torque, closed];
    report.plot(&Chart::new("engine_torque", title, "engine speed, rpm", "torque, N m", lines));
    let title = "Power peaks at 7000 rpm";
    report.plot(&Chart::new("engine_power", title, "engine speed, rpm", "power, kW", vec![power, wheel_power]));
}

fn gears(car: &Car, report: &mut Report) {
    report.title("dyno: gears");
    let params = &car.powertrain;
    let radius = rolling_radius(car);
    // From the car's data file, whose author worked them out by hand.
    let written = [63.0, 93.0, 124.0, 158.0, 200.0, 260.0];
    let shifts = params.shift_speeds();
    let mut lines = Vec::new();
    for i in 0..params.gear_ratios.len() {
        let gear = i as i32 + 1;
        let ratio = overall_ratio(car, gear);
        let top = params.speed_limit / ratio * radius * 3.6;
        let shift = if i < shifts.len() { format!("shift up at {:.0} rpm", shifts[i] / RPM) } else { "top gear".to_string() };
        let (_, out) = held(car, gear, [576.0 / ratio, 576.0 / ratio], 1.0);
        let push = at_wheels(&out) / radius;
        report.note(&format!("gear {gear}: {ratio:.2} to 1, {push:.0} N at 5500 rpm, {top:.0} km/h at the limiter, {shift}"));
        if i < written.len() {
            report.near(&format!("gear {gear}: speed at the limiter"), top, written[i], 1.0, "km/h");
            report.near(&format!("gear {gear}: pull"), push, 215.0 * ratio * params.efficiency / radius, 0.5, "N");
        }
        let mut line = Series::new(&format!("gear {gear}"), Stroke::Line(i));
        for j in 0..41 {
            let speed = params.speed_limit * (0.2 + 0.8 * j as f64 / 40.0);
            line.add(speed / ratio * radius * 3.6, params.torque.at(speed) * ratio * params.efficiency / radius / 1000.0);
        }
        lines.push(line);
    }
    let mut resistance = Series::new("air and rolling", Stroke::Rule);
    for i in 0..53 {
        let speed = 5.0 * i as f64;
        let meters = speed / 3.6;
        resistance.add(speed, (car.chassis.drag * meters * meters + 0.013 * 9810.0) / 1000.0);
    }
    lines.push(resistance);
    let title = "Pull in each gear, against what holds the car back";
    report.plot(&Chart::new("gears", title, "speed, km/h", "force, kN", lines));
}

/// The left wheel is held a little slower than the right one, so the differential has to slip and passes on all that it
/// can.
fn differential(car: &Car, report: &mut Report) {
    report.title("dyno: differential in second gear, wheels 4 rad/s apart");
    let params: &PowertrainParams = &car.powertrain;
    let cage = 500.0 / overall_ratio(car, 2);
    let mut measured = Series::new("measured", Stroke::Line(0));
    let mut data = Series::new("preload and ramps of the car's data", Stroke::Rule);
    let mut worst = 0.0f64;
    let mut ends = [0.0; 2];
    for i in 0..41 {
        let throttle = i as f64 / 40.0;
        let (_, out) = held(car, 2, [cage - 2.0, cage + 2.0], throttle);
        let sum = at_wheels(&out);
        // What the losses leave of the torque under power, and what they add to it on the overrun.
        let on_cage = if sum > 0.0 { sum / params.efficiency } else { sum / (2.0 - params.efficiency) };
        let ramp = if on_cage > 0.0 { params.differential_ramp } else { params.differential_coast_ramp };
        let expected = params.differential_preload + ramp * on_cage.abs();
        let difference = out.drive_torque[2] - out.drive_torque[3];
        worst = worst.max((difference / expected - 1.0).abs());
        measured.add(on_cage, difference);
        data.add(on_cage, expected);
        ends[if i == 0 { 0 } else { 1 }] = difference;
    }
    report.at_most("off the preload and ramps", worst, 0.002, "of the locking torque");
    // Engine braking of 36 N m through 9.2 to 1, and 212 N m under power.
    report.within("locking torque on a closed throttle", ends[0], 110.0, 140.0, "N m");
    report.within("locking torque at full throttle", ends[1], 700.0, 780.0, "N m");
    let title = "The differential locks harder under power than on the overrun";
    let (x, y) = ("torque into the differential, N m", "slower wheel's surplus, N m");
    report.plot(&Chart::new("differential", title, x, y, vec![measured, data]));
}
