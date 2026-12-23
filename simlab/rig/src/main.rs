//! The test bench for the tyres, the engine and the driveline. It sweeps them on their own, draws what they do, and
//! checks it against the car's data, hand calculations and published tyres.
//!
//!     rig [PART] [FOLDER] [CAR]
//!
//! Each plot goes into FOLDER as NAME.svg, and its numbers as NAME.csv. It exits with 1 if a check fails, and with 2 if
//! it can't start.

mod bench;
mod chart;
mod drive;
mod dyno;
mod published;
mod report;
mod road;
mod surfaces;
mod swings;
mod tyres;

use garage::CAR_FILE;
use report::Report;
use sim::Car;
use std::process::ExitCode;

const USAGE: &str = "usage: rig [PART] [FOLDER] [CAR]
parts: tyres, ground, dyno, road, swings, or all (the default)";
const FOLDER: &str = "simlab/rig/target";
fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let part = word(&words, 1, "all");
    let folder = word(&words, 2, FOLDER);
    let path = word(&words, 3, CAR_FILE);
    let is_known = matches!(part, "tyres" | "ground" | "dyno" | "road" | "swings" | "all");
    if !is_known || words.len() > 4 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let car = match load(path) {
        Ok(car) => car,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = std::fs::create_dir_all(folder) {
        eprintln!("{folder}: {error}");
        return ExitCode::from(2);
    }
    let mut report = Report::new(folder);
    let parts: [(&str, fn(&Car, &mut Report)); 5] =
        [("tyres", tyres::run), ("ground", surfaces::run), ("dyno", dyno::run), ("road", road::run), ("swings", swings::run)];
    for (name, run) in parts {
        if part == name || part == "all" {
            run(&car, &mut report);
        }
    }
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The car of this name, as `garage` says.
fn load(name: &str) -> Result<Car, String> {
    let path = garage::file_of(name);
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    garage::load(name, &text)
}

fn word<'a>(words: &'a [String], at: usize, default: &'a str) -> &'a str {
    if at < words.len() { words[at].as_str() } else { default }
}
