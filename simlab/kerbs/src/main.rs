//! What kerbs do to a car, on a track file of their own and with the lookups of the real one.
//!
//!     kerbs check CAR    straight along, in a bend, across, and with a foot flat on the pedals
//!     kerbs time CAR     how long a step and a whole tick take beside a kerb and on one
//!
//! `CAR` is a file or `FILE@TYRES`, as `garage` says. `check` compares ribbed kerbs with smooth ones, and exits with 1 if
//! a limit isn't met. It has hashes of the drives, so its output is the same text from two compilers that simulate the
//! same. Its limits are for tyres with all of their grip, so cold, hot or worn ones slide off the line in a bend.

mod across;
mod along;
mod controls;
mod field;
mod pedals;
mod report;
mod speed;
mod trip;

use field::Kerb;
use report::Report;
use sim::Car;
use std::process::ExitCode;

/// Those of the Falkenbruchring: in fast, medium and slow corners.
pub const SHAPES: [Kerb; 3] =
    [Kerb::new(1.5, 0.025, RIBS, PITCH), Kerb::new(1.2, 0.035, RIBS, PITCH), Kerb::new(1.0, 0.050, RIBS, PITCH)];
pub const RIBS: f64 = 0.008;
pub const PITCH: f64 = 0.45;
pub const KMH: f64 = 1.0 / 3.6;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    if words.len() != 3 || !matches!(words[1].as_str(), "check" | "time") {
        eprintln!("usage: kerbs check|time CAR");
        return ExitCode::from(2);
    }
    let car = match load(&words[2]) {
        Ok(car) => car,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    if words[1] == "time" {
        speed::time(&car);
        return ExitCode::SUCCESS;
    }
    let mut report = Report::new();
    controls::controls(&car, &mut report);
    along::straight(&car, &mut report);
    along::bend(&car, &mut report);
    across::crossing(&car, &mut report);
    across::edges(&car, &mut report);
    pedals::braking(&car, &mut report);
    pedals::in_a_bend(&car, &mut report);
    pedals::pushing(&car, &mut report);
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn load(name: &str) -> Result<Car, String> {
    let path = garage::file_of(name);
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    garage::load(name, &text)
}
