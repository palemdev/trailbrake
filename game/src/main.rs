//! Trailbrake: loads a car, opens the window and drives.
//!
//! Everything that is only for tests is an option, and `options.rs` lists them.

mod options;
mod picture;
mod play;
mod rumble;
mod script;
mod statistics;

use options::{Options, Parsed};
use s2_sim::Car;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let options = match options::parse(&args) {
        Ok(Parsed::Play(options)) => options,
        Ok(Parsed::Help) => {
            say(options::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => return failed(&format!("{message}\n\n{}", options::USAGE)),
    };
    match started(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => failed(&message),
    }
}

fn started(options: &Options) -> Result<(), String> {
    let car = load(&options.car)?;
    say(&play::play(options, car)?);
    Ok(())
}

/// Before the window opens, so that a mistake in the file is all that one sees.
fn load(path: &str) -> Result<Car, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Err(format!("can't read the car file {path}: {error}")),
    };
    match s2_data::parse_car(&text) {
        Ok(car) => Ok(car),
        Err(error) if error.line > 0 => Err(format!("{path}, line {}: {}", error.line, error.message)),
        Err(error) => Err(format!("{path}: {}", error.message)),
    }
}

/// `println!` would panic if nobody reads the output any more.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn failed(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "trailbrake: {message}");
    ExitCode::FAILURE
}
