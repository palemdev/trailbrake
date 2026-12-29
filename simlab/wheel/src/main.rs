//! The car, driven through a steering wheel that pushes back and doesn't exist. Nobody who works on this has a real one,
//! so these are the checks that stand in for it. How it feels, no program can tell.
//!
//!     wheel check [CAR]  hands off at all speeds, standing, a wheel with the sign turned round, the setup's test of the
//!                        motor, and laps; with another car than the roadster, only what depends on the car, without laps
//!     wheel road [CAR [TRACK]]  what small bumps in the asphalt do to the rim, laps, stops and a rim that nobody holds; CAR is
//!                        roadster, gt3 or touring
//!     wheel stops [WEATHER]  how much longer bumps make stops with ABS, all around the three tracks
//!     wheel time         how long the wheel's own part of a tick takes
//!
//! It exits with 1 if a limit isn't met. The limits are in docs/M3-WHEELS.md, section 4.

mod base;
mod free;
mod laps;
mod report;
mod road;
mod trial;

use base::{tuning_of, USUAL};
use report::Report;
use sim::Car;
use std::process::ExitCode;
use tb_types::Weather;
use wheel::Steering;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("road") {
        road::road(&std::env::args().nth(2).unwrap_or("roadster".into()), &std::env::args().nth(3).unwrap_or("falkenbruch".into()));
        return ExitCode::SUCCESS;
    }
    if std::env::args().nth(1).as_deref() == Some("stops") {
        let weather = std::env::args().nth(2).unwrap_or(String::from("dry"));
        road::stops_everywhere(Weather::named(&weather).unwrap_or_else(|| panic!("{weather}: dry, damp or rain")));
        return ExitCode::SUCCESS;
    }
    let word = std::env::args().nth(1).unwrap_or_default();
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let other = std::env::args().nth(2);
    let car_text = read(other.as_deref().unwrap_or(garage::CAR_FILE));
    let car = garage::load("", &car_text).unwrap();
    match word.as_str() {
        "check" => {
            let mut report = Report::new();
            free::hands_off(&car, &mut report);
            free::standing(&car, &mut report);
            free::turned_round(&car, &mut report);
            if other.is_none() {
                trial::trials(&mut report);
                // Along the practised line, which is the roadster's.
                laps::laps(&car, &car_text, &mut report);
            }
            if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "time" => {
            time(&car);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: wheel check [CAR]|road [CAR [TRACK]]|stops [WEATHER]|time");
            ExitCode::from(2)
        }
    }
}

pub fn steering_of(car: &Car) -> Steering {
    Steering { lock: car.chassis.steering_lock, arm: car.chassis.steering_arm * car.chassis.steering_feel }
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
