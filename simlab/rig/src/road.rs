//! The driveline and the brakes in the whole car, on dry asphalt.

use crate::chart::{Chart, Series, Stroke};
use crate::drive::{Run, overall_ratio, rolling, rolling_radius, slip_ratio, speed};
use crate::report::{Report, shown};
use sim::Car;
use tb_types::{ControlInput, DT, Plane};

const RPM: f64 = std::f64::consts::PI / 30.0;

pub fn run(car: &Car, report: &mut Report) {
    launches(car, report);
    coast_down(car, report);
    engine_braking(car, report);
    brakes(car, report);
    to_rest_in_gear(car, report);
}

struct Launch {
    /// To 100 km/h, from the moment when first gear is selected.
    seconds: f64,
    most_slip: f64,
    speed: Series,
    engine: Series,
}

/// Full throttle to 100 km/h. With `from_neutral` the driver has the engine at the limiter in neutral first.
fn launch(car: &Car, from_neutral: bool, name: &str, stroke: Stroke, report: &mut Report) -> Launch {
    let mut state = sim::initial(car);
    if from_neutral {
        state.powertrain.gear = 0;
        state.powertrain.next_gear = 0;
        state.powertrain.engine_speed = car.powertrain.speed_limit;
    }
    let mut run = Run::new(car, Plane::FLAT, state);
    let mut input = ControlInput { throttle: 1.0, shift_up: if from_neutral { 1 } else { 0 }, ..ControlInput::NONE };
    let mut launch =
        Launch { seconds: 0.0, most_slip: 0.0, speed: Series::new(name, stroke), engine: Series::new(name, stroke) };
    let shift_speeds = car.powertrain.shift_speeds();
    let mut before = 0.0;
    // The gear that a shift leaves, when it began, and the car's acceleration then.
    let mut waits: Option<(i32, f64, f64)> = None;
    while run.seconds() < 12.0 && speed(&run.state) < 100.0 / 3.6 {
        let engine = &run.state.powertrain;
        let is_free = engine.gear == engine.next_gear && engine.seen_up == input.shift_up;
        let gear = engine.gear;
        if waits.is_none() && is_free && gear >= 1 && engine.engine_speed >= shift_speeds[gear as usize - 1] {
            input.shift_up += 1;
            waits = Some((gear, run.seconds(), before));
        }
        if !run.step(&input) {
            break;
        }
        let pull = run.feedback.acceleration.x;
        if let Some((left, since, pulled)) = waits {
            let gears = (overall_ratio(car, left), overall_ratio(car, left + 1));
            // Back to nine tenths of what the next gear should give.
            if run.state.powertrain.gear > left && pull > 0.9 * pulled * gears.1 / gears.0 {
                let gap = run.seconds() - since;
                if !from_neutral {
                    report.within(&format!("shift from gear {left}: time without pull"), gap, 0.15, 0.35, "s");
                }
                waits = None;
            }
        } else {
            before = pull;
        }
        launch.most_slip = launch.most_slip.max(slip_ratio(car, &run.state, 2)).max(slip_ratio(car, &run.state, 3));
        if run.steps() % 20 == 0 {
            launch.speed.add(run.seconds(), 3.6 * speed(&run.state));
            launch.engine.add(run.seconds(), run.state.powertrain.engine_speed / RPM);
        }
    }
    run.check_fault(report);
    launch.seconds = run.seconds();
    launch
}

fn launches(car: &Car, report: &mut Report) {
    report.title("road: full throttle to 100 km/h");
    let plain = launch(car, false, "from idle", Stroke::Line(0), report);
    let dropped = launch(car, true, "first gear at the limiter", Stroke::Line(1), report);
    report.within("from idle", plain.seconds, 5.5, 7.0, "s");
    report.within("first gear selected at the limiter", dropped.seconds, plain.seconds - 0.3, plain.seconds + 0.5, "s");
    // First gear pulls harder than the tyres can, so they go a little past their peak at 0.12.
    let most = 1.05 * plain.most_slip;
    report.at_most("rear tyres' greatest slip from idle", plain.most_slip, 0.2, "");
    report.at_most("the same for first gear at the limiter", dropped.most_slip, most, "");
    let title = "First gear at the limiter ends up as a normal launch";
    let lines = vec![plain.engine, dropped.engine];
    report.plot(&Chart::new("launch_engine", title, "time, s", "engine speed, rpm", lines));
    let title = "Speed at full throttle";
    report.plot(&Chart::new("launch_speed", title, "time, s", "speed, km/h", vec![plain.speed, dropped.speed]));
}

/// What a car's motion takes besides its mass: the wheels, and the engine if a gear is in.
fn moving_mass(car: &Car, gear: i32) -> f64 {
    let chassis = &car.chassis;
    let mass = chassis.sprung_mass + 2.0 * chassis.front.unsprung_mass + 2.0 * chassis.rear.unsprung_mass;
    let radius = rolling_radius(car);
    let ratio = overall_ratio(car, gear);
    mass + (4.0 * car.powertrain.wheel_inertia + car.powertrain.engine_inertia * ratio * ratio) / (radius * radius)
}

/// With `m v' = -(a v^2 + b)`, the time between two speeds is a difference of arctangents.
fn coast_down(car: &Car, report: &mut Report) {
    report.title("road: coasting in neutral");
    let mut run = Run::new(car, Plane::FLAT, rolling(car, 125.0 / 3.6, 0));
    let mut neutral = Series::new("neutral", Stroke::Line(0));
    let mut times = [0.0; 3];
    let marks = [120.0 / 3.6, 80.0 / 3.6, 40.0 / 3.6];
    while speed(&run.state) > marks[2] && run.seconds() < 200.0 && run.step(&ControlInput::NONE) {
        for i in 0..3 {
            if speed(&run.state) > marks[i] {
                times[i] = run.seconds();
            }
        }
        if run.steps() % 200 == 0 {
            neutral.add(run.seconds(), 3.6 * speed(&run.state));
        }
    }
    run.check_fault(report);
    let (loads_front, loads_rear) = chassis::loads_at_rest(&car.chassis);
    let a = car.chassis.drag;
    let b = 2.0 * (car.front_tyre.rolling_resistance * loads_front + car.rear_tyre.rolling_resistance * loads_rear);
    let angle = |speed: f64| elementary::atan(speed * (a / b).sqrt());
    let time = |from: f64, to: f64| moving_mass(car, 0) / (a * b).sqrt() * (angle(from) - angle(to));
    report.near("from 120 to 80 km/h", times[1] - times[0], time(marks[0], marks[1]), 2.0, "s");
    report.near("from 80 to 40 km/h", times[2] - times[1], time(marks[1], marks[2]), 2.0, "s");

    let mut lines = vec![neutral];
    for (i, gear) in [6, 4, 3].into_iter().enumerate() {
        let mut run = Run::new(car, Plane::FLAT, rolling(car, 125.0 / 3.6, gear));
        let mut line = Series::new(&format!("gear {gear}"), Stroke::Line(i + 1));
        while speed(&run.state) > marks[2] && run.seconds() < 200.0 && run.step(&ControlInput::NONE) {
            if run.steps() % 200 == 0 {
                line.add(run.seconds(), 3.6 * speed(&run.state));
            }
        }
        lines.push(line);
    }
    let title = "Coasting: the lower the gear, the harder the engine brakes";
    report.plot(&Chart::new("coast_down", title, "time, s", "speed, km/h", lines));
}

fn engine_braking(car: &Car, report: &mut Report) {
    report.title("road: lifting off at 90 km/h");
    let params = &car.powertrain;
    let start = 25.0;
    for gear in 2..7 {
        let mut run = Run::new(car, Plane::FLAT, rolling(car, start, gear));
        while run.seconds() < 1.0 && run.step(&ControlInput::NONE) {}
        let first = speed(&run.state);
        while run.seconds() < 1.5 && run.step(&ControlInput::NONE) {}
        run.check_fault(report);
        let measured = (first - speed(&run.state)) / 0.5 / 9.81;
        let middle = 0.5 * (first + speed(&run.state));
        let radius = rolling_radius(car);
        let ratio = overall_ratio(car, gear);
        let braking = params.engine_braking.at(middle / radius * ratio) * ratio * (2.0 - params.efficiency) / radius;
        let rolling = 0.013 * 9810.0;
        let expected = (braking + car.chassis.drag * middle * middle + rolling) / moving_mass(car, gear) / 9.81;
        report.near(&format!("gear {gear}"), measured, expected, 3.0, "g");
    }
}

/// The pedal goes down over 3 s, from 40 m/s.
fn brakes(car: &Car, report: &mut Report) {
    report.title("road: brakes, pressed slowly from 144 km/h in neutral");
    let mut run = Run::new(car, Plane::FLAT, rolling(car, 40.0, 0));
    let mut lines = [Series::new("front wheels", Stroke::Line(0)), Series::new("rear wheels", Stroke::Line(1))];
    let mut locked = [None; 2];
    let mut most = 0.0f64;
    let mut pedal = 0.0;
    while pedal < 1.0 && speed(&run.state) > 3.0 && run.step(&ControlInput { brake: pedal, ..ControlInput::NONE }) {
        let pull = -run.feedback.acceleration.x / 9.81;
        for axle in 0..2 {
            let slip = -slip_ratio(car, &run.state, 2 * axle);
            if run.steps() % 10 == 0 {
                lines[axle].add(100.0 * pedal, slip);
            }
            // Past the peak, a wheel locks within a tenth of a second.
            if slip > 0.15 && locked[axle].is_none() {
                locked[axle] = Some((pedal, pull));
            }
        }
        most = most.max(pull);
        pedal += DT / 3.0;
    }
    run.check_fault(report);
    let front = locked[0].unwrap_or((9.0, 0.0));
    // The data has its author's hand calculation: all wheels at about three quarters of the pedal, the front ones first.
    report.within("front wheels lock at", 100.0 * front.0, 65.0, 85.0, "% of the pedal");
    let (is_first, rear) = match locked[1] {
        Some((pedal, _)) => (front.0 < pedal, format!("the rear ones at {}%", shown(100.0 * pedal))),
        None => (true, "the rear ones never do".to_string()),
    };
    report.holds("they lock before the rear ones", is_first, &rear);
    report.within("most deceleration", most, 1.0, 1.2, "g");
    let title = "The front wheels lock first, at about three quarters of the pedal";
    let [a, b] = lines;
    report.plot(&Chart::new("brakes", title, "pedal, %", "slip, 1 is locked", vec![a, b]));
}

/// Full brakes in gear to rest, and away again.
fn to_rest_in_gear(car: &Car, report: &mut Report) {
    report.title("road: braking to rest in gear, and away again");
    let idle = car.powertrain.idle_speed;
    let mut slowest = f64::MAX;
    let mut creep = 0.0f64;
    let mut away = f64::MAX;
    for gear in [-1, 1, 2, 3, 4, 5, 6] {
        let ratio = overall_ratio(car, gear);
        let mut run = Run::new(car, Plane::FLAT, rolling(car, 500.0 / ratio * rolling_radius(car), gear));
        while run.seconds() < 9.0 && run.step(&ControlInput { brake: 1.0, ..ControlInput::NONE }) {
            slowest = slowest.min(run.state.powertrain.engine_speed);
        }
        creep = creep.max(speed(&run.state).abs());
        while run.seconds() < 13.0 && run.step(&ControlInput { throttle: 1.0, ..ControlInput::NONE }) {
            slowest = slowest.min(run.state.powertrain.engine_speed);
        }
        run.check_fault(report);
        away = away.min(speed(&run.state) * ratio.signum());
    }
    report.within("slowest engine in all gears", slowest / idle, 0.8, 1.01, "of idling");
    report.at_most("speed at rest", creep, 1e-3, "m/s");
    report.within("slowest speed after 4 s of throttle", away, 3.0, 30.0, "m/s");
}
