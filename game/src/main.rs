//! Trailbrake: loads a car and a track, opens the window and drives.
//!
//! Everything that is only for tests is an option, and `game/starting/src/all/options.rs` lists them.

mod game;
mod graphics_test;
mod headset;
mod loading;
mod looks;
mod measure;
mod monitors;
mod painter;
mod picture;
mod play;
mod screens;
mod sound;
mod stage;
mod wheel;

// Modules of the packages below, which this program's files know as `crate::files`.
use content::{angles, bodywork, cars, files, places, racing, starts, tracks, worn};
pub use content::complain;
use spectator::{cameras, watching};
use starting::{options, script};
use telling::{captions, flags, listing, nearby, newest, notice, online, paint, practice, results, servers, standings, statistics};

use bodywork::Models;
use cars::COMMON;
use files::NewCar;
use options::{Options, Parsed, Task};
use session::NewTyres;
use settings::{Keeper, Opened, Setting, Settings, Values};
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;
use store::Store;

fn main() -> ExitCode {
    let began = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let options = match options::parse(&args, own_folder()) {
        Ok(Parsed::Play(options)) => options,
        Ok(Parsed::Help) => {
            say(options::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(message) => return failed(&format!("{message}\n\n{}", options::USAGE)),
    };
    match started(options, began) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => failed(&message),
    }
}

/// Where programs keep the user's data. The standard says to ignore a path that isn't absolute.
fn own_folder() -> Option<String> {
    match std::env::var("XDG_DATA_HOME") {
        Ok(folder) if folder.starts_with('/') => Some(folder),
        _ => std::env::var("HOME").ok().map(|home| format!("{home}/.local/share")),
    }
}

/// The files come before the window, so that a mistake in one is all that one sees.
fn started(mut options: Options, began: Instant) -> Result<(), String> {
    let report = match &options.task {
        Task::Play => play_with(&mut options, began)?,
        Task::Measure => measure::measure(&options, standard_car(&options)?, track_of(&options)?.map(|(making, _)| making))?,
        Task::Looks(folder) => looks::draw_all(&options, standard_car(&options)?, track_of(&options)?.map(|(making, _)| making), folder)?,
    };
    say(&report);
    Ok(())
}

fn play_with(options: &mut Options, began: Instant) -> Result<String, String> {
    let store = Store::new(options.data.clone());
    let mut opened = settled(options, &store);
    // Tests of the graphics are compared, and the demo's page says nothing of rain.
    if !options.has_weather && options.may_be_wet() && !options.demo && !options.tests_graphics {
        options.weather = opened.settings.present().weather();
    }
    let number = options.first_car(opened.settings.present());
    let (number, car, complaint) = car_or_common(options, number, &mut opened.settings, options.garage.given().is_none())?;
    opened.complaint = opened.complaint.or(complaint);
    let track = first_track(options, &mut opened)?;
    play::play(options, number, car, track, store, opened, began)
}

/// The track to begin with. If the one of the settings can't be read, that is no reason not to drive.
fn first_track(options: &mut Options, opened: &mut Opened) -> Result<Option<loading::Begun>, String> {
    if options.track.is_none() {
        return Ok(None);
    }
    let number = options.tracks.first(opened.settings.present());
    options.set_track(number);
    match track_of(options) {
        Err(message) if options.tracks.given().is_none() && number != tracks::COMMON => {
            complain(&message);
            let (name, common) = (options.tracks.name(number), options.tracks.name(tracks::COMMON));
            opened.complaint.get_or_insert(format!("{name} can't be read, so this is {common}"));
            options.set_track(tracks::COMMON);
            track_of(options)
        }
        track => track,
    }
}

fn track_of(options: &Options) -> Result<Option<loading::Begun>, String> {
    match &options.track {
        Some(path) => Ok(Some(loading::start(path, &options.cars, options.weather, &options.images)?)),
        None => Ok(None),
    }
}

/// Whatever the player's settings say.
fn standard_car(options: &Options) -> Result<NewCar, String> {
    let number = options.first_car(&Values::standard());
    files::read_car(options.garage.path(number), &Models::new(&options.cars), options.weather)
}

/// The car with this number. If it can't be read, that is no reason not to drive: then it is the common one, if that
/// `may_replace` it. With what the player has to know.
fn car_or_common(
    options: &Options,
    number: usize,
    settings: &mut Settings,
    may_replace: bool,
) -> Result<(usize, NewCar, Option<String>), String> {
    let models = Models::new(&options.cars);
    match files::read_car(options.garage.path(number), &models, options.weather) {
        Ok(car) => Ok((number, car, None)),
        Err(message) if may_replace && number != COMMON => {
            complain(&message);
            let text = format!("The {} can't be read, so this is the {}", options.garage.name(number), options.garage.name(COMMON));
            settings.suppose(Setting::Car, COMMON as f64);
            Ok((COMMON, files::read_car(options.garage.path(COMMON), &models, options.weather)?, Some(text)))
        }
        Err(message) => Err(message),
    }
}

/// The player's settings, and what the options change of them for this run.
fn settled(options: &Options, store: &Store) -> Opened {
    let mut opened = if options.data.is_none() && options.script.is_some() { Keeper::idle() } else { Keeper::open(store) };
    let is_off = [
        (Setting::Abs, !options.aids.has_abs),
        (Setting::TractionControl, !options.aids.has_traction_control),
        (Setting::Automatic, !options.is_automatic),
        (Setting::Fullscreen, options.window || options.demo),
    ];
    for (setting, is_off) in is_off {
        if is_off {
            opened.settings.suppose(setting, 0.0);
        }
    }
    if options.new_tyres == NewTyres::Cold {
        opened.settings.suppose(Setting::NewTyres, 1.0);
    }
    if options.demo {
        // It comes out of a web page, where other sounds are quieter.
        opened.settings.suppose(Setting::Volume, 50.0);
    }
    if let Some(race) = &options.race {
        opened.settings.suppose(Setting::Opponents, race.opponents as f64);
        opened.settings.suppose(Setting::RaceLaps, race.laps as f64);
        opened.settings.suppose(Setting::Strength, race.strength as f64);
    }
    if let Some(rules) = options.rules {
        opened.settings.suppose(Setting::Rules, rules);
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

fn failed(message: &str) -> ExitCode {
    complain(message);
    ExitCode::FAILURE
}
