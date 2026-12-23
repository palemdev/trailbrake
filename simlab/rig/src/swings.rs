//! What hostile driving could bring out: swings that feed themselves, and faults.

use crate::bench::{RADIUS, UNSTRESSED};
use crate::drive::{Run, overall_ratio, speed};
use crate::report::Report;
use crate::surfaces::{GRASS, GRAVEL, KERB};
use powertrain::PowertrainInput;
use sim::Car;
use tb_types::{ControlInput, DT, Plane, Surface};
use tyre::{TyreInput, TyreModel};

pub fn run(car: &Car, report: &mut Report) {
    steady(car, report);
    wild(car, report);
}

/// Holds the car's speed and the pedals, and looks at whether clutch and wheels come to rest.
fn steady(car: &Car, report: &mut Report) {
    report.title("swings: 3 s at a held speed and throttle, in every gear");
    let (mut cases, mut swinging) = (0, 0);
    let mut worst = 0.0f64;
    let mut at = String::from("none");
    for gear in [-1, 1, 2, 3, 4, 5, 6] {
        for i in 0..22 {
            // Close together where the clutch closes, and then up to the speed of a fast bend.
            let speed = if i < 18 { 0.5 * i as f64 } else { 10.0 * (i - 16) as f64 };
            let speed = if gear < 0 { -0.25 * speed } else { speed };
            if speed / RADIUS * overall_ratio(car, gear) > car.powertrain.speed_limit {
                continue;
            }
            for j in 0..22 {
                let (throttle, brake) = (0.1 * (j / 2) as f64, 0.3 * (j % 2) as f64);
                let swing = clutch_swing(car, gear, speed, throttle, brake);
                cases += 1;
                if swing > 10.0 {
                    swinging += 1;
                }
                if swing > worst {
                    worst = swing;
                    at = format!("gear {gear}, {speed:.1} m/s, throttle {throttle:.1}, brake {brake:.1}");
                }
            }
        }
    }
    report.note(&format!("the widest swing of the clutch's torque is {worst:.1} N m, at {at}"));
    // It was 0.85% before the clutch closed by the speed of the front wheels.
    let share = 100.0 * swinging as f64 / cases as f64;
    report.at_most(&format!("cases of {cases} that swing"), share, 0.2, "%");
}

/// From the lowest to the highest torque of the clutch in the last half second, in N m.
fn clutch_swing(car: &Car, gear: i32, speed: f64, throttle: f64, brake: f64) -> f64 {
    let params = &car.powertrain;
    let mut state = powertrain::initial(params);
    state.gear = gear;
    state.next_gear = gear;
    state.wheel_spin = [speed / RADIUS; 4];
    let mut tyres = [UNSTRESSED; 4];
    let mut input = PowertrainInput {
        throttle,
        throttle_cap: 1.0,
        brake: [brake; 4],
        shift_up: 0,
        shift_down: 0,
        ground_torque: [0.0; 4],
        rolling_limit: [0.0; 4],
        road_spin: speed / RADIUS,
        dt: DT,
    };
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for step in 0..3000 {
        for wheel in 0..4 {
            let motion = TyreInput {
                load: 2600.0,
                forward: speed,
                left: 0.0,
                spin: state.wheel_spin[wheel],
                radius: RADIUS,
                camber: 0.0,
                dt: DT,
            };
            let tyre = if wheel < 2 { &car.front_tyre } else { &car.rear_tyre };
            let out = tyre.step(&mut tyres[wheel], &motion);
            input.ground_torque[wheel] = -out.forward * RADIUS;
            input.rolling_limit[wheel] = out.rolling;
        }
        let out = powertrain::step(params, &mut state, &input);
        if step >= 2500 {
            low = low.min(out.clutch_torque);
            high = high.max(out.clutch_torque);
        }
    }
    high - low
}

/// Numbers from 0 to 1 that look random and are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f64 / 16_777_216.0
    }
}

/// Random pedals, steering and shifts on every ground.
fn wild(car: &Car, report: &mut Report) {
    report.title("swings: random driving, 6 drives of 30 s on each ground");
    let mut dice = Dice(5);
    let limit = car.powertrain.speed_limit;
    let (mut fastest_engine, mut slowest_engine) = (0.0f64, f64::MAX);
    let mut stalls = 0;
    let mut in_reverse = 0.0f64;
    let mut gears = [0u32; 8];
    for surface in [Surface::ASPHALT, KERB, GRASS, GRAVEL] {
        for _ in 0..6 {
            let mut run = Run::new(car, Plane { surface, ..Plane::FLAT }, sim::initial(car));
            let mut input = ControlInput::NONE;
            while run.seconds() < 30.0 {
                if run.steps() % 200 == 0 {
                    let pick = dice.next();
                    input.throttle = if pick < 0.2 { 0.0 } else if pick < 0.7 { 1.0 } else { dice.next() };
                    input.brake = if dice.next() < 0.75 { 0.0 } else { dice.next() };
                    input.steering = 0.4 * (dice.next() - dice.next());
                    let shift = dice.next();
                    input.shift_up += if shift < 0.12 { 1 } else { 0 };
                    input.shift_down += if shift > 0.92 { 1 + (run.steps() / 200 % 3) as u32 } else { 0 };
                }
                if !run.step(&input) {
                    break;
                }
                let engine = &run.state.powertrain;
                fastest_engine = fastest_engine.max(engine.engine_speed);
                slowest_engine = slowest_engine.min(engine.engine_speed);
                stalls += if engine.is_stalled { 1 } else { 0 };
                gears[(engine.gear + 1) as usize] += 1;
                if engine.gear < 0 {
                    in_reverse = in_reverse.max(speed(&run.state));
                }
            }
            run.check_fault(report);
        }
    }
    report.at_most("fastest engine", fastest_engine / limit, 1.05, "of the limiter's speed");
    report.within("slowest engine", slowest_engine / car.powertrain.idle_speed, 0.7, 1.0, "of idling");
    report.at_most("steps with a stalled engine", stalls as f64, 0.0, "");
    report.at_most("fastest forward in reverse gear", in_reverse, 5.0, "m/s");
    let used = gears.iter().filter(|count| **count > 0).count();
    report.holds("gears that were used", used >= 5, &format!("{used} of 8, with neutral and reverse"));
}
