//! Laps a track with the car at its limit, headless: it plans a line and its speeds, practises, and then drives.
//!
//!     lap TRACK [laps N] [car CAR] [out FOLDER] [check] [unpractised] [grip SHARE] [survey] [aids] [keys] [kerbs] [line FILE] [in WEATHER]
//!
//! `TRACK` is a track file, or `oval` or `harbour`, which are built in. It prints the laps and the corners. `out` writes
//! plots and tables, and `check` fails unless all goes as it should. `grip 1.2` drives without practice as if the tyres
//! had 20% more grip than they have, to see what happens beside the track. `survey` looks for steps in the ground. `aids`
//! drives with ABS and traction control, and `keys` with pedals that are all or nothing. `kerbs` takes a line that goes
//! over the kerbs, where the usual one stays beside them. `line` writes the practised line, which the opponents drive. It
//! needs a track file, and practice with the usual pedals and style.
//!
//! `in rain` or `in damp` makes a track file's road wet, and puts the car on its rain tyres. No line is written for that, and
//! there is no `check`, whose bounds are for the dry.
//!
//! `CAR` is `FILE@TYRES`, as `garage` says: `@live` is the game's car on tyres that warm and wear. The practice is always
//! on held ones.
//!
//! It exits with 1 if a check fails or a file can't be written, and with 2 if it can't start.

mod check;
mod corners;
mod layout;
mod output;
mod practice;
mod run;
mod survey;
#[cfg(test)]
mod tests;

use garage::CAR_FILE;
use driver::{Origin, PractisedLine, Style};
use layout::{Circuit, Layout};
use run::Pedals;
use sim::Car;
use std::process::ExitCode;
use tb_types::{Aids, Weather};

const USAGE: &str = "usage: lap TRACK [laps N] [car CAR] [out FOLDER] [check] [unpractised] [grip SHARE] [survey] [aids] [keys] [kerbs] [line FILE] [in WEATHER]
TRACK is a track file, or one of the built-in oval and harbour";

struct Wishes {
    track: String,
    laps: usize,
    car: String,
    out: Option<String>,
    line: Option<String>,
    is_check: bool,
    wants_practice: bool,
    style: Style,
    is_survey: bool,
    pedals: Pedals,
    weather: Weather,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let Some(wishes) = wishes(&words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match start(&wishes) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn wishes(words: &[String]) -> Option<Wishes> {
    let mut wishes = Wishes {
        track: words.get(1)?.clone(),
        laps: 10,
        car: String::from(CAR_FILE),
        out: None,
        line: None,
        is_check: false,
        wants_practice: true,
        style: Style::FAST,
        is_survey: false,
        pedals: Pedals::PLAIN,
        weather: Weather::Dry,
    };
    let mut i = 2;
    while i < words.len() {
        match words[i].as_str() {
            "check" => wishes.is_check = true,
            "unpractised" => wishes.wants_practice = false,
            "survey" => wishes.is_survey = true,
            "aids" => wishes.pedals.aids = Aids::ALL,
            "keys" => wishes.pedals.are_keys = true,
            "kerbs" => wishes.style.uses_kerbs = true,
            name => {
                let value = words.get(i + 1)?;
                match name {
                    "laps" => wishes.laps = value.parse().ok().filter(|laps| (1..=1000).contains(laps))?,
                    "car" => wishes.car = value.clone(),
                    "grip" => {
                        wishes.style.grip = value.parse().ok().filter(|grip| (0.3..=2.0).contains(grip))?;
                        wishes.wants_practice = false;
                    }
                    "out" => wishes.out = Some(value.clone()),
                    "in" => wishes.weather = Weather::named(value)?,
                    "line" => wishes.line = Some(value.clone()),
                    _ => return None,
                }
                i += 1;
            }
        }
        i += 1;
    }
    let has = |word: &str| words[2..].iter().any(|other| other == word);
    // What it expects of the times and the tyres is for the dry.
    if wishes.is_check && has("in") {
        return None;
    }
    if wishes.line.is_some() && (!wishes.wants_practice || has("aids") || has("keys") || has("kerbs") || has("in")) {
        return None;
    }
    Some(wishes)
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn start(wishes: &Wishes) -> Result<bool, String> {
    let car_text = read(garage::file_of(&wishes.car))?;
    let car = garage::load(&wishes.car, &car_text)?.for_weather(wishes.weather);
    match wishes.track.as_str() {
        "oval" | "harbour" if wishes.weather.is_wet() => Err(String::from("only a track file can be wet")),
        "oval" | "harbour" if wishes.line.is_some() => Err(String::from("only the line of a track file can be kept")),
        "oval" => Ok(go(wishes, &car, &Circuit::oval(), None)),
        "harbour" => Ok(go(wishes, &car, &Circuit::harbour(), None)),
        path => {
            let text = read(path)?;
            let track = track::parse_track(&text).map_err(|error| format!("{path}: {error}"))?;
            let track = track.in_weather(wishes.weather);
            Ok(go(wishes, &car, &track, Some(Origin::of(&text, &car_text))))
        }
    }
}

/// Whether all went well.
fn go<L: Layout + Sync>(wishes: &Wishes, car: &Car, layout: &L, origin: Option<Origin>) -> bool {
    if wishes.is_survey {
        survey::print(&survey::survey(layout));
    }
    let practised = practice::practise(car, layout, &wishes.style, wishes.pedals, wishes.wants_practice);
    let plan = &practised.plan;
    output::practice(&practised);
    let orders = run::Orders { pedals: wishes.pedals, ..run::Orders::plain(wishes.laps, plan) };
    let driven = run::drive(car, layout, &practised.limits, plan, &orders);
    output::laps(&driven.laps, plan);
    output::accidents(&driven);
    if driven.laps.len() > 1 {
        output::corners(plan, &driven.recorder.lap(driven.laps.len() as u32));
    }
    let mut is_well = driven.fault.is_none() && driven.laps.len() == wishes.laps;
    if let Some(folder) = &wishes.out {
        if let Err(error) = output::files(folder, name_of(&wishes.track), &practised, &driven) {
            eprintln!("{folder}: {error}");
            is_well = false;
        }
    }
    if let (Some(path), Some(origin)) = (&wishes.line, &origin) {
        if let Err(error) = keep(path, &practised, origin) {
            eprintln!("{path}: {error}");
            is_well = false;
        }
    }
    if wishes.is_check {
        let mut report = check::Report::new();
        check::laps(&mut report, wishes.laps, plan, &driven);
        if wishes.style.uses_kerbs {
            check::kerbs(&mut report, car, &wishes.style, &driven, name_of(&wishes.track));
        }
        check::more(&mut report, car, layout, &wishes.style, &practised, &driven, name_of(&wishes.track));
        is_well &= report.finish();
    }
    is_well
}

/// Writes the line, if it reads back as it is.
fn keep(path: &str, practised: &practice::Practised, origin: &Origin) -> Result<(), String> {
    let line = PractisedLine::of(&practised.plan);
    let text = line.text(origin);
    let again = PractisedLine::read(&text, origin, &practised.course, practised.limits.width)
        .map_err(|error| error.to_string())?;
    if again != line || again.plan(&practised.course, &practised.limits, 1.0).marks != practised.plan.marks {
        return Err(String::from("the line doesn't read back as it was"));
    }
    std::fs::write(path, text).map_err(|error| error.to_string())
}

/// Without the folders and the ending.
fn name_of(path: &str) -> &str {
    // Windows takes both.
    let file = path.rfind(|c: char| c == '/' || c == '\\').map_or(path, |at| &path[at + 1..]);
    file.split('.').next().unwrap_or(file)
}
