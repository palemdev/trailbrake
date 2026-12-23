//! The headless simulator: it drives the car through manoeuvres and checks them against estimates that
//! come from the car's data.
//!
//!     s2_simlab MANOEUVRE [CAR_FILE]
//!     s2_simlab csv FILE [CAR_FILE]
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod bicycle;
mod drive;
mod estimate;
mod manoeuvres;
mod replay;
mod report;
mod threads;
mod turns;

use report::Report;
use s2_sim::Car;
use std::process::ExitCode;

const USAGE: &str = "usage: s2_simlab MANOEUVRE [CAR_FILE]
       s2_simlab csv FILE [CAR_FILE]
manoeuvres: rest, launch, brake, corner, skidpad, step, determinism, threads, bench,
            or all (the default), which includes csv,
            or hashes, to compare what two compilers make of the simulation";

const CAR_FILE: &str = "data/roadster.car";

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
    match s2_data::parse_car(&text) {
        Ok(car) => Ok(car),
        Err(error) => {
            let place = if error.line == 0 { String::new() } else { format!("line {}: ", error.line) };
            Err(format!("{place}{}", error.message))
        }
    }
}

fn is_manoeuvre(name: &str) -> bool {
    match name {
        "rest" | "launch" | "brake" | "corner" | "skidpad" | "step" | "determinism" | "csv" | "threads" | "bench" | "hashes" | "all" => true,
        _ => false,
    }
}

fn run(name: &str, csv_path: &str, car: &Car, report: &mut Report) {
    match name {
        "rest" => manoeuvres::rest(car, report),
        "launch" => manoeuvres::launch(car, report),
        "brake" => manoeuvres::brake(car, report),
        "corner" => turns::corner(car, report),
        "skidpad" => turns::skidpad(car, report),
        "step" => turns::step_steer(car, report),
        "determinism" => replay::determinism(car, report),
        "csv" => replay::csv(car, report, csv_path),
        "threads" => threads::threads(car, report),
        "hashes" => replay::hashes(car, report),
        _ => replay::bench(car, report),
    }
}

fn all(car: &Car, report: &mut Report) {
    let csv_path = format!("/tmp/s2_simlab_{}.csv", std::process::id());
    for name in ["rest", "launch", "brake", "corner", "skidpad", "step", "determinism", "csv", "threads", "bench"] {
        run(name, &csv_path, car, report);
    }
    if let Err(error) = std::fs::remove_file(&csv_path) {
        report.note(&format!("{csv_path} is left behind: {error}"));
    }
}
