//! Trailbrake: loads a car and a track, opens the window and drives.
//!
//! Everything that is only for tests is an option, and `options.rs` lists them.

mod bodywork;
mod files;
mod game;
mod loading;
mod looks;
mod measure;
mod nearby;
mod notice;
mod online;
mod options;
mod painter;
mod picture;
mod play;
mod racing;
mod recording;
mod rumble;
mod screens;
mod servers;
mod script;
mod sound;
mod stage;
mod standings;
mod statistics;
mod wheel;
mod worn;

use bodywork::Models;
use options::{Options, Parsed, Task};
use session::NewTyres;
use settings::{Keeper, Opened, Setting};
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;
use store::Store;

fn main() -> ExitCode {
    let began = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let options = match options::parse(&args) {
        Ok(Parsed::Play(options)) => options,
        Ok(Parsed::Help) => {
            say(options::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => return failed(&format!("{message}\n\n{}", options::USAGE)),
    };
    match started(&options, began) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => failed(&message),
    }
}

/// The files come before the window, so that a mistake in one is all that one sees.
fn started(options: &Options, began: Instant) -> Result<(), String> {
    let car = files::read_car(&options.car, &Models::new(&options.cars))?;
    let track = match &options.track {
        Some(path) => Some(loading::start(path)?),
        None => None,
    };
    let report = match &options.task {
        Task::Play => {
            let store = Store::new(options.data.clone());
            let opened = settled(options, &store);
            play::play(options, car, track, store, opened, began)?
        }
        Task::Measure => measure::measure(options, car, track)?,
        Task::Looks(folder) => looks::draw_all(options, car, track, folder)?,
    };
    say(&report);
    Ok(())
}

/// The player's settings, and what the options change of them for this run.
fn settled(options: &Options, store: &Store) -> Opened {
    let mut opened = if options.data.is_none() && options.script.is_some() { Keeper::idle() } else { Keeper::open(store) };
    let is_off = [
        (Setting::Abs, !options.aids.has_abs),
        (Setting::TractionControl, !options.aids.has_traction_control),
        (Setting::Automatic, !options.is_automatic),
        (Setting::Fullscreen, options.window),
    ];
    for (setting, is_off) in is_off {
        if is_off {
            opened.settings.suppose(setting, 0.0);
        }
    }
    if options.new_tyres == NewTyres::Cold {
        opened.settings.suppose(Setting::NewTyres, 1.0);
    }
    if let Some(race) = &options.race {
        opened.settings.suppose(Setting::Opponents, race.opponents as f64);
        opened.settings.suppose(Setting::RaceLaps, race.laps as f64);
        opened.settings.suppose(Setting::Strength, race.strength as f64);
    }
    opened.settings.suppose_graphics(options.graphics);
    opened
}

/// `println!` would panic if nobody reads the output any more.
pub fn say(text: &str) {
    // A film has the standard output for itself. Little is said, so it does no harm to look each time.
    if std::env::args().any(|arg| arg == "--film") {
        let _ = writeln!(std::io::stderr(), "{text}");
    } else {
        let _ = writeln!(std::io::stdout(), "{text}");
    }
}

pub fn complain(text: &str) {
    let _ = writeln!(std::io::stderr(), "trailbrake: {text}");
}

fn failed(message: &str) -> ExitCode {
    complain(message);
    ExitCode::FAILURE
}
