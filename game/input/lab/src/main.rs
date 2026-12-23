//! Drives the car through the steering filter with a scripted thumb and scripted fingers, and prints what the car
//! does. The filter's constants were chosen with it.
//!
//!     lab [map|full|lane|swerve|slide|brake|rumble|all] [CAR_FILE]
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod bench;
mod driver;
mod manoeuvres;
mod report;

use report::Report;
use s2_sim::Car;
use std::process::ExitCode;

const CAR_FILE: &str = "spikes/s2/data/roadster.car";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let name = if words.len() > 1 { words[1].as_str() } else { "all" };
    let path = if words.len() > 2 { words[2].as_str() } else { CAR_FILE };
    let car = match load(path) {
        Ok(car) => car,
        Err(message) => {
            eprintln!("{path}: {message}");
            return ExitCode::from(2);
        }
    };
    let mut report = Report::new();
    if name == "all" {
        for name in ["map", "full", "lane", "swerve", "slide", "brake", "rumble"] {
            run(name, &car, &mut report);
        }
    } else if !run(name, &car, &mut report) {
        eprintln!("usage: lab [map|full|lane|swerve|slide|brake|rumble|all] [CAR_FILE]");
        return ExitCode::from(2);
    }
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn load(path: &str) -> Result<Car, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Err(format!("{error}")),
    };
    match s2_data::parse_car(&text) {
        Ok(car) => Ok(car),
        Err(error) => Err(format!("line {}: {}", error.line, error.message)),
    }
}

/// False if there is no such manoeuvre.
fn run(name: &str, car: &Car, report: &mut Report) -> bool {
    match name {
        "map" => manoeuvres::map(car, report),
        "full" => manoeuvres::full(car, report),
        "lane" => manoeuvres::lane_change(car, report),
        "swerve" => manoeuvres::swerve(car, report),
        "slide" => manoeuvres::slides(car, report),
        "brake" => manoeuvres::brake(car, report),
        "rumble" => manoeuvres::rumble(car, report),
        _ => return false,
    }
    true
}
