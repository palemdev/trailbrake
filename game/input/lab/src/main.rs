//! Drives the car through the steering filter with a scripted thumb and scripted fingers, and prints what the car
//! does. The filter's constants were chosen with it.
//!
//!     lab [map|full|lane|swerve|flick|bends|hairpin|trail|exit|floored|slide|catch|brake|ground|kerb|mouse|rumble|abs|aided|gears|all] [CAR] [dry|damp|rain] [STICK]
//!
//! STICK is a corner of what the player can choose for the stick, as `road::STICKS` names them, and usual without one. Checks
//! of where a place of the stick ends up are only for the usual one, since another is meant to feel otherwise.
//!
//! In place of `trail`, `all` drives a racing car at three speeds, for `trail` would look for its spin at 17.
//!
//! In the wet, whatever is about slides, hairpins and the way out of corners goes as much slower as the grip asks for, and the
//! rows still name the speed of the dry, except in `exit`, `floored` and `catch`.
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod aids;
mod bench;
mod driver;
mod gears;
mod manoeuvres;
mod report;
mod road;
mod track;

use garage::CAR_FILE;
use report::Report;
use sim::Car;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use tb_types::Weather;

const NAMES: [&str; 20] = [
    "map", "full", "lane", "swerve", "flick", "bends", "hairpin", "trail", "exit", "floored", "slide", "catch", "brake", "ground", "kerb", "mouse", "rumble",
    "abs", "aided", "gears",
];

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let name = if words.len() > 1 { words[1].as_str() } else { "all" };
    let path = if words.len() > 2 { words[2].as_str() } else { CAR_FILE };
    let named = if words.len() > 3 { Weather::ALL.iter().position(|weather| weather.name() == words[3]) } else { Some(0) };
    let Some(place) = named else {
        eprintln!("there is no such weather: {}", words[3]);
        return ExitCode::from(2);
    };
    road::WEATHER.store(place as u32, Ordering::Relaxed);
    if place != 0 && path.contains('@') && !path.ends_with("@live") {
        // `Car::for_weather` would put a warm, new set in their place.
        eprintln!("rain tyres are held warm and new, or @live");
        return ExitCode::from(2);
    }
    let Some(stick) = road::STICKS.iter().position(|(name, _)| words.get(4).is_none_or(|word| word == name)) else {
        eprintln!("there is no such stick: {}", words[4]);
        return ExitCode::from(2);
    };
    road::STICK.store(stick as u32, Ordering::Relaxed);
    let car = match load(path) {
        Ok(car) => car.for_weather(road::weather()),
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let mut report = Report::new();
    if name == "all" {
        for name in NAMES {
            if name == "trail" && garage::is_racing(&car) {
                track::trail_of_racing_car(&car, &mut report);
            } else {
                run(name, &car, &mut report);
            }
        }
    } else if !run(name, &car, &mut report) {
        eprintln!("usage: lab [map|full|lane|swerve|flick|bends|hairpin|trail|exit|floored|slide|catch|brake|ground|kerb|mouse|rumble|abs|aided|gears|all] [CAR] [dry|damp|rain] [usual|fine-slow|fine-quick|direct-slow|direct-quick]");
        return ExitCode::from(2);
    }
    if report.finish() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// False if there is no such manoeuvre.
fn run(name: &str, car: &Car, report: &mut Report) -> bool {
    match name {
        "map" => manoeuvres::map(car, report),
        "full" => manoeuvres::full(car, report),
        "lane" => manoeuvres::lane_change(car, report),
        "swerve" => manoeuvres::swerve(car, report),
        "flick" => track::flick(car, report),
        "bends" => track::bends(car, report),
        "hairpin" => track::hairpin(car, report),
        "trail" => track::trail(car, report),
        "exit" => track::exit(car, report),
        "floored" if road::weather().is_wet() => track::floored(car, report),
        // `aided` has this for the dry, and simlab too.
        "floored" => println!("floored: only in the wet"),
        "catch" => track::catch(car, report),
        "ground" => track::ground(car, report),
        "kerb" => track::kerb(car, report),
        "slide" => manoeuvres::slides(car, report),
        "brake" => manoeuvres::brake(car, report),
        "mouse" => manoeuvres::mouse(car, report),
        "rumble" => manoeuvres::rumble(car, report),
        "abs" => aids::keys(car, report),
        "aided" => aids::rumble(car, report),
        "gears" => gears::automatic(car, report),
        _ => return false,
    }
    true
}

/// The car of this name, as `garage` says.
fn load(name: &str) -> Result<Car, String> {
    let path = garage::file_of(name);
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    garage::load(name, &text)
}
