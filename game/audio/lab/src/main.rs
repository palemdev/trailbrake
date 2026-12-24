//! Renders the sound of simulated drives into WAV files. It never plays them.
//!
//!     lab render FOLDER [--rate HZ] [--only NAME] [--part engine|tyres|around] [--frame S] [--car FILE]
//!     lab replay RECORDING TRACK FOLDER [--rate HZ] [--part engine|tyres|around] [--frame S]
//!     lab cost [--car FILE]
//!
//! `replay` renders what the player of a recording heard, but for pauses. Next to each NAME.wav it writes NAME.csv: time, rpm, torque, throttle, gear, km/h, and the grip that each tyre uses.
//! `look.py` and `orders.py` go by that. `cost` prints how long 10 ms of sound take. It exits with 2 if it can't start.

mod cost;
mod drives;
mod played;
mod stage;
mod wav;

use audio::Volumes;
use sim::Car;
use stage::Take;
use std::process::ExitCode;

const CAR_FILE: &str = "content/cars/roadster.car";

struct Options {
    command: String,
    folder: String,
    /// The recording and its track.
    played: Option<(String, String)>,
    rate: u32,
    only: Option<String>,
    volumes: Volumes,
    frame: f64,
    car: String,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(options) = options(&words) else {
        eprintln!("usage: lab render FOLDER [--rate HZ] [--only NAME] [--part engine|tyres|around] [--frame S] [--car FILE]");
        eprintln!("       lab replay RECORDING TRACK FOLDER [--rate HZ] [--part engine|tyres|around] [--frame S]");
        eprintln!("       lab cost [--car FILE]");
        return ExitCode::from(2);
    };
    let car = match load(&options.car) {
        Ok(car) => car,
        Err(message) => {
            eprintln!("{}: {message}", options.car);
            return ExitCode::from(2);
        }
    };
    if options.command == "cost" {
        cost::print(&car);
        return ExitCode::SUCCESS;
    }
    if let Err(error) = std::fs::create_dir_all(&options.folder) {
        eprintln!("{}: {error}", options.folder);
        return ExitCode::from(2);
    }
    if let Some((recording, track)) = &options.played {
        return match played::render(recording, track, options.rate, options.frame, options.volumes) {
            Ok(take) => save(&options, "replay", &take),
            Err(message) => {
                eprintln!("{message}");
                ExitCode::from(2)
            }
        };
    }
    for name in drives::NAMES {
        if options.only.as_ref().is_some_and(|only| only != name) {
            continue;
        }
        let mut take = Take::new(&car, options.rate, options.frame, options.volumes);
        drives::run(name, &car, &mut take);
        // Fades out.
        take.pause(0.1);
        if save(&options, name, &take) != ExitCode::SUCCESS {
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn save(options: &Options, name: &str, take: &Take) -> ExitCode {
    let path = format!("{}/{name}", options.folder);
    let written = std::fs::write(format!("{path}.wav"), wav::file(&take.samples, options.rate))
        .and_then(|()| std::fs::write(format!("{path}.csv"), &take.table));
    if let Err(error) = written {
        eprintln!("{path}: {error}");
        return ExitCode::from(2);
    }
    println!("{path}.wav  {:.1} s{}", take.samples.len() as f64 / options.rate as f64, if take.has_fault { "  FAULT" } else { "" });
    ExitCode::SUCCESS
}

fn options(words: &[String]) -> Option<Options> {
    let mut options = Options {
        command: words.first()?.clone(),
        folder: String::new(),
        played: None,
        rate: 48000,
        only: None,
        volumes: Volumes { engine: 1.0, tyres: 1.0, around: 1.0 },
        frame: 1.0 / 60.0,
        car: String::from(CAR_FILE),
    };
    let mut at = 1;
    if options.command == "render" {
        options.folder = words.get(1)?.clone();
        at = 2;
    } else if options.command == "replay" {
        options.played = Some((words.get(1)?.clone(), words.get(2)?.clone()));
        options.folder = words.get(3)?.clone();
        at = 4;
    } else if options.command != "cost" {
        return None;
    }
    while at < words.len() {
        let value = words.get(at + 1)?;
        match words[at].as_str() {
            "--rate" => options.rate = value.parse::<u32>().ok()?,
            "--only" => options.only = Some(value.clone()),
            "--frame" => options.frame = value.parse::<f64>().ok()?,
            "--car" => options.car = value.clone(),
            "--part" => {
                let gain = |name: &str| if value == name { 1.0 } else { 0.0 };
                options.volumes = Volumes { engine: gain("engine"), tyres: gain("tyres"), around: gain("around") };
            }
            _ => return None,
        }
        at += 2;
    }
    Some(options)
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
