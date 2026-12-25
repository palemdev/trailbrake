//! Whether opponents and rules are as they were, by races on the oval of `simlab/physics`. Its car and its track are
//! nobody's to improve, so only a change of the code changes them.

use std::sync::Arc;

use race::{Digest, Fate, Order, Wish};
use racecraft::{Circuit, Tyres, RULES};
use replay::FileHash;
use tape::{Header, Place};
use tb_types::{Aids, ControlInput};

use crate::whole::{drive, files, play_back, read, Driven, Ring};

const CAR: &str = "simlab/physics/reference.car";
const TRACK: &str = "simlab/physics/reference.track";
const SOURCE: &str = "sim/racecraft/src/all/rules.rs";
const LINE: &str = "pub const RULES: u64 = ";

fn oval() -> Result<Ring, String> {
    let (track_text, car_text) = (read(TRACK)?, read(CAR)?);
    let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
    let car = car_file::parse_car(&car_text).map_err(|error| error.to_string())?;
    Ok(Ring { files: files(&track_text, &car_text, FileHash(0))?, circuit: Circuit::unpractised(Arc::new(track), &car) })
}

/// Seven opponents and two people. The first one begins in the middle, turns into the cars beside it on the way to the
/// first bend, runs into the wall, is put back twice and stands in the way for a while, and leaves. The second one begins last, and stays where it ends
/// up until the others are home. So there are queues, blows, places to look for and a finish.
fn races() -> Result<Vec<Driven>, String> {
    let ring = oval()?;
    std::thread::scope(|scope| {
        let ring = &ring;
        let races: Vec<_> = [(1, Tyres::Warm), (2, Tyres::Cold)]
            .into_iter()
            .map(|(seed, tyres)| scope.spawn(move || race(ring, seed, tyres)))
            .collect();
        races.into_iter().map(|race| race.join().unwrap_or(Err(String::from("a race panicked")))).collect()
    })
}

fn race(ring: &Ring, seed: u64, tyres: Tyres) -> Result<Driven, String> {
    let mut places = vec![Place::Person(ring.files.car.clone()), Place::Empty];
    places.extend(racecraft::field_of(80.0, 7, seed).iter().map(|share| Place::Driver(*share)));
    places.push(Place::Person(ring.files.car.clone()));
    let grid = vec![2, 3, 4, 0, 5, 6, 7, 8, 9];
    let circuit = ring.files.clone();
    let header = Header { circuit, places, grid, laps: 2, tyres, seed, program: String::new() };
    let driven = drive(ring, &header, |contest| {
        let time = contest.field().time();
        let input = |throttle: f64| ControlInput { throttle, aids: Aids::ALL, ..ControlInput::NONE };
        let steering = match time {
            4_000..5_500 => 0.2,
            5_500..7_000 => -0.2,
            _ => 0.0,
        };
        let first = Order {
            input: ControlInput { steering, ..input(if (time / 10_000) % 2 == 0 { 1.0 } else { 0.0 }) },
            wish: match time {
                15_000 | 28_000 => Wish::PutBack,
                50_000 => Wish::Leave,
                _ => Wish::None,
            },
        };
        let second = Order {
            input: input(if time < 10_000 { 0.6 } else { 0.0 }),
            wish: if time == 130_000 { Wish::Leave } else { Wish::None },
        };
        vec![first, second]
    })?;
    play_back(ring, &driven.bytes)?;
    Ok(driven)
}

fn digest(races: &[Driven]) -> u64 {
    let mut digest = Digest::new();
    races.iter().flat_map(|race| &race.hashes).for_each(|hash| digest.add(*hash));
    digest.value()
}

pub fn hashes() -> Result<(), String> {
    for (race, driven) in races()?.iter().enumerate() {
        for (second, hash) in driven.hashes.iter().enumerate() {
            println!("{race} {second:4} {hash:016x}");
        }
    }
    Ok(())
}

pub fn rules(words: &[String]) -> Result<(), String> {
    let races = races()?;
    // They would miss what they don't touch.
    for driven in &races {
        let runners = driven.contest.field().runners();
        let has_finished = runners.iter().filter(|runner| matches!(runner.fate(), Fate::Finished(_))).count();
        if driven.returns < 2 || has_finished < 5 || driven.blows == 0 {
            return Err(format!(
                "change simlab/race/src/rules.rs until its races have it all: {} came back, {has_finished} finished, {} blows",
                driven.returns, driven.blows
            ));
        }
    }
    let now = digest(&races);
    match words.first().map(|word| word.as_str()) {
        Some("check") if now == RULES => {
            println!("races: the opponents and the rules are as before, and RULES is {now:016x}");
            Ok(())
        }
        Some("check") => Err(format!(
            "FAILED: opponents, rules or physics have changed. RULES is {RULES:016x}, and would be {now:016x}.\n\
             Run `races rules write` and commit what it writes. Older recordings of races can't be played then."
        )),
        Some("write") => {
            let mut text = String::new();
            for line in read(SOURCE)?.lines() {
                if line.starts_with(LINE) {
                    text.push_str(&format!("{LINE}0x{now:016x};\n"));
                } else {
                    text.push_str(&format!("{line}\n"));
                }
            }
            std::fs::write(SOURCE, text).map_err(|error| format!("{SOURCE}: {error}"))
        }
        _ => Err(String::from("see src/main.rs")),
    }
}
