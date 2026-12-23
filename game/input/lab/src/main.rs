//! Drives the car through the steering filter with a scripted thumb and scripted fingers, and prints what the car
//! does. The filter's constants were chosen with it.
//!
//!     lab [map|full|lane|swerve|flick|bends|hairpin|trail|exit|slide|catch|brake|ground|kerb|mouse|rumble|abs|aided|gears|all] [CAR_FILE]
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod aids;
mod bench;
mod driver;
mod gears;
mod manoeuvres;
mod report;
mod road;
mod track;

use report::Report;
use sim::Car;
use std::process::ExitCode;

const CAR_FILE: &str = "content/cars/roadster.car";
const NAMES: [&str; 19] = [
    "map", "full", "lane", "swerve", "flick", "bends", "hairpin", "trail", "exit", "slide", "catch", "brake", "ground", "kerb", "mouse", "rumble",
    "abs", "aided", "gears",
];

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
        for name in NAMES {
            run(name, &car, &mut report);
        }
    } else if !run(name, &car, &mut report) {
        eprintln!("usage: lab [map|full|lane|swerve|flick|bends|hairpin|trail|exit|slide|catch|brake|ground|kerb|mouse|rumble|abs|aided|gears|all] [CAR_FILE]");
        return ExitCode::from(2);
    }
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn load(path: &str) -> Result<Car, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Err(format!("{error}")),
    };
    match car_file::parse_car(&text) {
        Ok(car) => Ok(car),
        Err(error) => Err(format!("{error}")),
    }
}

/// False if there is no such manoeuvre.
fn run(name: &str, car: &Car, report: &mut Report) -> bool {
    match name {
        "map" => manoeuvres::map(car, report),
        "full" => manoeuvres::full(car, report),
        "lane" => manoeuvres::lane_change(car, report),
        "swerve" => manoeuvres::swerve(car, report),
        "flick" => track::flick(car, report),
        "bends" => track::bends(car, report),
        "hairpin" => track::hairpin(car, report),
        "trail" => track::trail(car, report),
        "exit" => track::exit(car, report),
        "catch" => track::catch(car, report),
        "ground" => track::ground(car, report),
        "kerb" => track::kerb(car, report),
        "slide" => manoeuvres::slides(car, report),
        "brake" => manoeuvres::brake(car, report),
        "mouse" => manoeuvres::mouse(car, report),
        "rumble" => manoeuvres::rumble(car, report),
        "abs" => aids::keys(car, report),
        "aided" => aids::rumble(car, report),
        "gears" => gears::automatic(car, report),
        _ => return false,
    }
    true
}
