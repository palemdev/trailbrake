//! What the chassis makes of steady manoeuvres and of rough ground, with the whole car.
//!
//!     ride plane CAR_FILE            how the car leans, dives and steers on the plane
//!     ride ground CAR_FILE [FOLDER]  bumps, kerbs, crests and landings, each as a CSV file in the folder
//!
//! docs/physics/chassis.md has the results. `plot.py` draws the files.

mod ground;
mod plane;

use sim::Car;
use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match words.len() {
        3 if words[1] == "plane" => load(&words[2]).map(|car| plane::all(&car)),
        3 if words[1] == "ground" => load(&words[2]).and_then(|car| ground::all(&car, None)),
        4 if words[1] == "ground" => load(&words[2]).and_then(|car| ground::all(&car, Some(words[3].as_str()))),
        _ => Err(String::from("usage: ride plane|ground CAR_FILE [FOLDER]")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// The car of this name, as `garage` says.
fn load(name: &str) -> Result<Car, String> {
    let path = garage::file_of(name);
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    garage::load(name, &text)
}
