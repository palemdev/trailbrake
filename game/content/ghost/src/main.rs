//! Drives a lap for a player's folder, as somebody to drive against who hasn't driven here yet.
//!
//!     ghost CONTENT CAR TRACK SHARE FOLDER
//!
//! The computer's driver takes its practised line with this `SHARE` of the tyres' grip, such as 0.8, in a session as the
//! game has it, with all aids. The lap is the first one, from rest at the track's start, since a visitor's first lap begins
//! like that too. It is saved in `FOLDER` as the game saves its own. The same build always drives the same lap.
//!
//! It exits with 1 unless there is a valid lap.

use content::bodywork::Models;
use content::files::{self, NewCar, NewTrack};
use driver::{Course, Driver, Hands, Limits, Origin, Plan, PractisedLine, Station};
use laps::{Laps, Now, Road};
use session::{NewTyres, Note, Session};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use store::Store;
use tb_types::{Aids, RawInput, Source, Weather, DT};
use track::{Centre, Track};

const USAGE: &str = "usage: ghost CONTENT CAR TRACK SHARE FOLDER";
/// No lap takes so many ticks.
const PATIENCE: u64 = 600_000;
/// Of a tick, in microseconds.
const TICK: u64 = 1000;
/// Its laps are all as old as this, so that they are the same files each time.
const NOW: &str = "2026-01-01-000000Z";
const NOW_SECONDS: u64 = 1_767_225_600;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [content, car, track, share, folder] = words.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(share) = share.parse::<f64>().ok().filter(|share| (0.3..=1.0).contains(share)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match drive(content, car, track, share, folder) {
        Ok(ticks) => {
            println!("a lap of {:.3} s", ticks as f64 * DT);
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("ghost: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Gives the lap's ticks.
fn drive(content: &str, name: &str, place: &str, share: f64, folder: &str) -> Result<u64, String> {
    let cars = format!("{content}/cars");
    let path = format!("{content}/tracks/{place}");
    let NewCar { car, number, file, text, info, .. } = files::read_car(&format!("{cars}/{name}.car"), &Models::new(&cars), Weather::Dry)?;
    let NewTrack { track, number: number_of_track, .. } = files::read_track(&format!("{path}.track"), &cars, Weather::Dry)?;
    let read = |path: &str| std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"));
    let origin = Origin::of(&read(&format!("{path}.track"))?, &text);
    let limits = Limits::of(&car);
    let plan = plan(&read(&format!("{path}.{name}.line"))?, &origin, &track, &limits, share)?;
    let mut driver = Driver::new(&limits, &info, Hands::QUICK, DT);

    let road = Road { name: String::from(place), number: number_of_track, length: track.info().length, weather: Weather::Dry };
    let own = laps::Car { name: String::from(name), number, info, setup: String::new() };
    let mut laps = Laps::new(Some(road), Arc::new(own), sim::PHYSICS, "Trailbrake");
    let session = Session::start_in_steps(car, file, NewTyres::Warm, track, (), (), false)
        .ok_or_else(|| String::from("the car isn't valid"))?;
    let store = Store::new(Some(String::from(folder)));
    let now = Now { seconds: NOW_SECONDS, stamp: String::from(NOW) };
    let mut notes = Vec::new();
    let mut ticks = None;
    for _ in 0..PATIENCE {
        let input = driver.drive(&plan, &session.read().latest);
        // As a steering wheel and its pedals, which nothing smooths.
        let raw = RawInput {
            steering: input.steering,
            throttle: input.throttle,
            brake: input.brake,
            shift_up: input.shift_up,
            shift_down: input.shift_down,
            aids: Aids::ALL,
            source: Source::Wheel,
            ..RawInput::NONE
        };
        session.drive(&raw, false);
        session.pass(TICK);
        notes.clear();
        session.take_notes(&mut notes);
        laps.hear(&notes, &now);
        let lap = notes.iter().find_map(|note| if let Note::Lap(lap) = note { Some(*lap) } else { None });
        if let Some(lap) = lap {
            if !lap.is_valid {
                return Err(format!("the lap of {:.3} s isn't valid", lap.ticks as f64 * DT));
            }
            ticks = Some(lap.ticks);
            break;
        }
    }
    let ticks = ticks.ok_or_else(|| String::from("the car didn't get round"))?;
    while laps.is_saving() {
        laps.pass(&store);
        std::thread::sleep(Duration::from_millis(1));
    }
    match laps.take_notice() {
        Some(notice) => Err(notice),
        None => Ok(ticks),
    }
}

fn plan(line: &str, origin: &Origin, track: &Track, limits: &Limits, share: f64) -> Result<Plan, String> {
    let course = Course::new(track.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        Station { distance, position, forward, left, width_left, width_right }
    });
    let line = PractisedLine::read(line, origin, &course, limits.width).map_err(|error| error.to_string())?;
    Ok(line.plan(&course, limits, share))
}
