//! The car, driven through a steering wheel that pushes back and doesn't exist. Nobody who works on this has a real one,
//! so these are the checks that stand in for it. How it feels, no program can tell.
//!
//!     wheel check       hands off at all speeds, standing, a wheel with the sign turned round, the setup's test of the
//!                       motor, and laps
//!     wheel time        how long the wheel's own part of a tick takes
//!
//! It exits with 1 if a limit isn't met. The limits are in docs/M3-WHEELS.md, section 4.

mod base;
mod free;
mod laps;
mod report;
mod trial;

use base::{tuning_of, USUAL};
use report::Report;
use sim::Car;
use std::process::ExitCode;
use wheel::Steering;

fn main() -> ExitCode {
    let word = std::env::args().nth(1).unwrap_or_default();
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let car_text = read(garage::CAR_FILE);
    let car = garage::load("", &car_text).unwrap();
    match word.as_str() {
        "check" => {
            let mut report = Report::new();
            free::hands_off(&car, &mut report);
            free::standing(&car, &mut report);
            free::turned_round(&car, &mut report);
            trial::trials(&mut report);
            laps::laps(&car, &car_text, &mut report);
            if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "time" => {
            time(&car);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: wheel check|time");
            ExitCode::from(2)
        }
    }
}

pub fn steering_of(car: &Car) -> Steering {
    Steering { lock: car.chassis.steering_lock, arm: car.chassis.steering_arm }
}

fn time(car: &Car) {
    let mut wheel = base::Wheel::new(USUAL, tuning_of(&USUAL, 0.4), steering_of(car));
    let began = std::time::Instant::now();
    const TICKS: u32 = 10_000_000;
    for i in 0..TICKS {
        wheel.step((i % 2000) as f64 - 1000.0, 30.0, 0.0);
    }
    println!("{:.3} us a tick, with the made-up wheel; it ends at {:.3}", began.elapsed().as_secs_f64() * 1e6 / TICKS as f64, wheel.device.angle);
}
