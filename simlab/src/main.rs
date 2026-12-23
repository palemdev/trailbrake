//! The headless simulator: it drives the car through manoeuvres and checks them against estimates that
//! come from the car's data.
//!
//!     simlab MANOEUVRE [CAR_FILE]
//!     simlab csv FILE [CAR_FILE]
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod abs;
mod aided;
mod bicycle;
mod bumps;
mod drive;
mod estimate;
mod gaps;
mod lap;
mod manoeuvres;
mod numbers;
mod replay;
mod report;
mod roads;
mod speeds;
mod threads;
mod traction;
mod turns;

use report::Report;
use sim::Car;
use std::process::ExitCode;

const USAGE: &str = "usage: simlab MANOEUVRE [CAR_FILE]
       simlab csv FILE [CAR_FILE]
manoeuvres: rest, symmetry, coast, launch, gearing, brake, abs, traction, skidpad, step, corner, bumps, reverse,
            timestep, determinism, threads, bench,
            or all (the default), which includes csv and ends with the table of the vehicle test suite,
            or hashes, to compare what two compilers make of the simulation,
            or numbers, for simlab/check/handling.py,
            or gaps, for what the aids don't do well yet";

const CAR_FILE: &str = "content/cars/roadster.car";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let name = word(&words, 1, "all");
    let car_at = if name == "csv" { 3 } else { 2 };
    if !is_manoeuvre(name) || words.len() > car_at + 1 || (name == "csv" && words.len() < 3) {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let path = word(&words, car_at, CAR_FILE);
    let car = match load(path) {
        Ok(car) => car,
        Err(message) => {
            eprintln!("{path}: {message}");
            return ExitCode::from(2);
        }
    };
    let mut report = Report::new();
    if name == "all" {
        all(&car, &mut report);
    } else {
        run(name, word(&words, 2, ""), &car, &mut report);
    }
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn word<'a>(words: &'a [String], at: usize, default: &'a str) -> &'a str {
    if at < words.len() { words[at].as_str() } else { default }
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

/// In the order of the suite's table. `csv` comes with them, and has an argument of its own.
const ALL: [&str; 18] = [
    "rest", "symmetry", "coast", "launch", "gearing", "brake", "abs", "traction", "skidpad", "step", "corner", "bumps", "reverse",
    "timestep", "determinism", "csv", "threads", "bench",
];

fn is_manoeuvre(name: &str) -> bool {
    let mut is_known = name == "all" || name == "hashes" || name == "numbers" || name == "gaps";
    for known in ALL {
        is_known = is_known || name == known;
    }
    is_known
}

fn run(name: &str, csv_path: &str, car: &Car, report: &mut Report) {
    match name {
        "rest" => manoeuvres::rest(car, report),
        "symmetry" => lap::symmetry(car, report),
        "coast" => speeds::coast(car, report),
        "launch" => manoeuvres::launch(car, report),
        "brake" => manoeuvres::brake(car, report),
        "abs" => abs::abs(car, report),
        "traction" => traction::traction(car, report),
        "corner" => turns::corner(car, report),
        "skidpad" => turns::skidpad(car, report),
        "step" => turns::step_steer(car, report),
        "gearing" => speeds::gearing(car, report),
        "bumps" => bumps::bumps(car, report),
        "reverse" => speeds::reverse(car, report),
        "timestep" => lap::timestep(car, report),
        "determinism" => replay::determinism(car, report),
        "csv" => replay::csv(car, report, csv_path),
        "threads" => threads::threads(car, report),
        "numbers" => numbers::numbers(car, report),
        "gaps" => gaps::gaps(car, report),
        "hashes" => replay::hashes(car, report),
        _ => replay::bench(car, report),
    }
}

fn all(car: &Car, report: &mut Report) {
    let csv_path = format!("/tmp/simlab_{}.csv", std::process::id());
    for name in ALL {
        run(name, &csv_path, car, report);
    }
    if let Err(error) = std::fs::remove_file(&csv_path) {
        report.note(&format!("{csv_path} is left behind: {error}"));
    }
    report.table();
}
