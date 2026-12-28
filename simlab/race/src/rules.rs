//! Whether opponents and rules are as they were, by races on the oval of `simlab/physics`. Its car and its track are
//! nobody's to improve, so only a change of the code changes them. One race is with a car that has more grip, a wing and
//! long gears, since some numbers of `racecraft` grow with the car and are nothing special for the usual one. And one is
//! with driven front wheels, with which the drivers get away from the grid in their own way.

use std::sync::Arc;

use race::{Digest, Fate, Flag, Level, Order, Wish};
use racecraft::{Circuit, Tyres, JUDGE, RULES};
use replay::{CarFile, FileHash};
use tape::{Header, Place};
use tb_types::{Aids, ControlInput, Snapshot};

use crate::whole::{drive, files, play_back, read, Driven, Marks, Ring};

const CAR: &str = "simlab/physics/reference.car";
const TRACK: &str = "simlab/physics/reference.track";
/// For the race with the rules on, and where to cut on it, in m from the line.
const NARROW: &str = "simlab/race/narrow.track";
const CUT: (f64, f64) = (20.0, 600.0);
/// When the person of `lapped` leaves, in ms. The race ends soon after that.
const LEAVES: u64 = 100_000;
/// Where the judge is asked about that person then, in m from the start, and over how many m. They have a clean lap from the
/// second one on, and not yet from the first. The share that is free matters over the long way.
const PLACES: [f64; 2] = [1_010.0, 100.0];
const WAYS: [f64; 2] = [200.0, 800.0];
/// When the first person turns into the others, in ms, and with how much of the steering, in each race of `races`. They are
/// chosen so that they hit somebody several times, since the drivers get out of the way if they can.
const SWERVES: [(u64, f64); 3] = [(7_000, 0.5), (5_000, 0.35), (3_000, 0.35)];
const SOURCE: &str = "sim/racecraft/src/all/rules.rs";
/// Of the two numbers.
const LINES: [&str; 2] = ["pub const RULES: u64 = ", "pub const JUDGE: u64 = "];

/// What the quicker car has instead.
const QUICKER: [(&str, &str); 7] = [
    ("downforce_front = 0.05", "downforce_front = 0.8"),
    ("downforce_rear = 0.10", "downforce_rear = 1.2"),
    ("final_ratio = 4.1", "final_ratio = 2.9"),
    ("grip_forward = 1.15", "grip_forward = 1.5"),
    ("grip_left = 1.10", "grip_left = 1.4"),
    ("grip_forward = 1.17", "grip_forward = 1.55"),
    ("grip_left = 1.13", "grip_left = 1.45"),
];

/// The setup of the person in `lapped`.
const SETUP: [(&str, &str); 1] = [("final_ratio = 4.1", "final_ratio = 3.6")];
/// What the one with driven front wheels has instead.
const FRONT_DRIVEN: [(&str, &str); 1] = [("[powertrain]\n", "[powertrain]\ndrive = front\n")];

fn changed(text: &str, changes: &[(&str, &str)]) -> Result<String, String> {
    let mut text = String::from(text);
    for (line, other) in changes.iter().copied() {
        if text.matches(line).count() != 1 {
            return Err(format!("{CAR} hasn't `{line}` once"));
        }
        text = text.replace(line, other);
    }
    Ok(text)
}

fn oval(changes: &[(&str, &str)]) -> Result<Ring, String> {
    let (track_text, car_text) = (read(TRACK)?, changed(&read(CAR)?, changes)?);
    let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
    let car = car_file::parse_car(&car_text).map_err(|error| error.to_string())?;
    let circuit = Circuit::unpractised(Arc::new(track), &car);
    Ok(Ring { files: files(&track_text, &car_text, FileHash(0))?, circuit, marks: Marks::NONE, has_rules: false })
}

/// Seven opponents and two people. The first one begins in the middle, turns into the cars beside it on the way to the
/// first bend, runs into the wall, is put back twice and stands in the way for a while, and leaves. The second one begins
/// last, and stays where it ends up until the others are home. So there are queues, blows, places to look for and a finish.
fn races() -> Result<Vec<Driven>, String> {
    let (usual, quicker) = (oval(&[])?, oval(&QUICKER)?);
    std::thread::scope(|scope| {
        let front_driven = scope.spawn(front_driven);
        let races: Vec<_> = [(&usual, 1, Tyres::Warm), (&usual, 2, Tyres::Cold), (&quicker, 3, Tyres::Warm)]
            .into_iter()
            .zip(SWERVES)
            .map(|((ring, seed, tyres), swerve)| scope.spawn(move || race(ring, seed, tyres, swerve)))
            .collect();
        races.into_iter().chain([front_driven]).map(|race| race.join().unwrap_or(Err(String::from("a race panicked")))).collect()
    })
}

fn race(ring: &Ring, seed: u64, tyres: Tyres, (begins, swerve): (u64, f64)) -> Result<Driven, String> {
    let mut places = vec![Place::Person(ring.files.car.clone()), Place::Empty];
    places.extend(racecraft::field_of(80.0, 7, seed).iter().map(|share| Place::Driver(*share)));
    places.push(Place::Person(ring.files.car.clone()));
    let grid = vec![2, 3, 4, 0, 5, 6, 7, 8, 9];
    let circuit = ring.files.clone();
    let header = Header { circuit, places, grid, laps: 2, tyres, seed, level: Level::Off, program: String::new() };
    let driven = drive(ring, &header, |contest| {
        let time = contest.field().time();
        let steering = match time.checked_sub(begins) {
            Some(0..1_500) => swerve,
            Some(1_500..3_000) => -swerve,
            _ => 0.0,
        };
        let first = Order {
            input: ControlInput { steering, ..throttle(if (time / 10_000) % 2 == 0 { 1.0 } else { 0.0 }) },
            wish: match time {
                15_000 | 28_000 => Wish::PutBack,
                50_000 => Wish::Leave,
                _ => Wish::None,
            },
        };
        let second = Order {
            input: throttle(if time < 10_000 { 0.6 } else { 0.0 }),
            wish: if time == 130_000 { Wish::Leave } else { Wish::None },
        };
        vec![first, second]
    })?;
    play_back(ring, &driven.bytes)?;
    Ok(driven)
}

/// One lap of two opponents with driven front wheels. A person who stays on the grid stands behind one and ahead of the other.
/// With this seed, one of them would shoot past its lane at the start, which `Driver` has a rule for. With seeds 1 to 3 the
/// race stayed the same without that rule.
fn front_driven() -> Result<Driven, String> {
    let ring = oval(&FRONT_DRIVEN)?;
    let mut places = vec![Place::Person(ring.files.car.clone())];
    places.extend(racecraft::field_of(80.0, 2, 4).iter().map(|share| Place::Driver(*share)));
    let circuit = ring.files.clone();
    let grid = vec![1, 0, 2];
    let header = Header { circuit, places, grid, laps: 1, tyres: Tyres::Warm, seed: 4, level: Level::Off, program: String::new() };
    let driven = drive(&ring, &header, |contest| {
        let wish = if contest.field().time() == 45_000 { Wish::Leave } else { Wish::None };
        vec![Order { input: ControlInput { brake: 1.0, ..throttle(0.0) }, wish }]
    })?;
    play_back(&ring, &driven.bytes)?;
    Ok(driven)
}

fn throttle(throttle: f64) -> ControlInput {
    ControlInput { throttle, aids: Aids::ALL, ..ControlInput::NONE }
}

/// What a race with the rules on has to have: ticks in which somebody was see-through and was shown a flag, rulings,
/// seconds for them, and incident points.
#[derive(Debug, Default)]
struct Told {
    see_through: u64,
    blue: u64,
    yellow: u64,
    rulings: usize,
    penalties: u32,
    points: u32,
}

/// With the rules on, on a track whose straights are side by side. The first person waits until the others have come
/// round, cuts across to the other straight and leaves. The second one stops on the road just before they come, and leaves
/// too.
fn judged() -> Result<(Driven, Told), String> {
    let (track_text, car_text) = (read(NARROW)?, read(CAR)?);
    let track = track::parse_track(&track_text).map_err(|error| error.to_string())?;
    let car = car_file::parse_car(&car_text).map_err(|error| error.to_string())?;
    let files = files(&track_text, &car_text, FileHash(0))?;
    let ring = Ring { files, circuit: Circuit::unpractised(Arc::new(track), &car), marks: Marks::NONE, has_rules: true };
    let mut places = vec![Place::Person(ring.files.car.clone()), Place::Person(ring.files.car.clone())];
    places.extend(racecraft::field_of(80.0, 3, 1).iter().map(|share| Place::Driver(*share)));
    let header = Header {
        circuit: ring.files.clone(),
        grid: vec![2, 3, 4, 1, 0],
        places,
        laps: 2,
        tyres: Tyres::Warm,
        seed: 1,
        level: Level::Penalties,
        program: String::new(),
    };
    let mut told = Told::default();
    let driven = drive(&ring, &header, |contest| {
        let field = contest.field();
        let time = field.time();
        if let Some(stewards) = field.stewards() {
            let flags = |is_it: fn(Flag) -> bool| (0..header.places.len()).any(|place| is_it(stewards.flag(place))) as u64;
            told.see_through += (0..header.places.len()).any(|place| stewards.is_see_through(place)) as u64;
            told.blue += flags(|flag| flag == Flag::Blue);
            told.yellow += flags(|flag| matches!(flag, Flag::Yellow { .. }));
        }
        let wish = |leaves: u64| if time == leaves { Wish::Leave } else { Wish::None };
        let snapshot = field.runners()[0].snapshot();
        let first = if time < 73_000 { throttle(0.0) } else { across(ring.circuit.track(), &car, snapshot) };
        // Straight ahead. Whoever only stands there is see-through, and then nobody is shown a yellow flag.
        let second = match time {
            0..12_000 | 60_000..65_000 => throttle(0.4),
            _ => ControlInput { brake: 1.0, ..throttle(0.0) },
        };
        vec![Order { input: first, wish: wish(92_000) }, Order { input: second, wish: wish(80_000) }]
    })?;
    told.rulings = driven.contest.field().stewards().map_or(0, |stewards| stewards.rulings().len());
    told.penalties = driven.contest.field().runners().iter().map(|runner| runner.penalty()).sum();
    told.points = driven.contest.field().points().map_or(0, |points| (0..header.places.len()).map(|place| points.of(place)).sum());
    play_back(&ring, &driven.bytes)?;
    if told.see_through == 0 || told.blue == 0 || told.yellow == 0 || told.rulings == 0 || told.penalties == 0 || told.points == 0 {
        return Err(format!("change simlab/race/src/rules.rs until its race with the rules on has it all: {told:?}"));
    }
    Ok((driven, told))
}

/// Turns left from the first straight across the grass onto the other one, and follows that.
fn across(track: &track::Track, car: &sim::Car, snapshot: &Snapshot) -> ControlInput {
    let Some(place) = &snapshot.place else { return throttle(0.0) };
    let body = &snapshot.body;
    let speed = body.velocity.length();
    if place.distance > CUT.0 && place.distance < CUT.1 {
        return ControlInput { steering: 0.8, ..throttle(if speed < 9.0 { 0.5 } else { 0.0 }) };
    }
    // Slowly enough for a tight bend.
    let is_before = place.distance < CUT.0 || place.distance > 0.9 * track.info().length;
    along(track, car, snapshot, if is_before { 9.0 } else { 60.0 })
}

/// Follows the middle of the road, at up to so many m/s.
fn along(track: &track::Track, car: &sim::Car, snapshot: &Snapshot, most: f64) -> ControlInput {
    let Some(place) = &snapshot.place else { return throttle(0.0) };
    let body = &snapshot.body;
    let speed = body.velocity.length();
    let goal = track.centre(place.distance + 8.0 + 0.6 * speed).position;
    let way = body.orientation.inverse().rotate(goal - body.position);
    let angle = elementary::atan2(2.0 * sim::info(car).wheelbase() * way.y, way.dot(way).max(1.0));
    ControlInput {
        steering: (angle / sim::info(car).steering_lock).clamp(-1.0, 1.0),
        ..throttle(if speed < most { 1.0 } else { 0.0 })
    }
}

/// Also with the rules on: the quickest of the computer's drivers laps a very slow one, which makes way, and a person's
/// connection stalls as they drive off. A recording leaves the stall out, so this one isn't played back. That person has a
/// setup of their own, and drives on. So it also gives what the judge compares them with, which otherwise shows only when a
/// car leaves the road.
fn lapped() -> Result<(Driven, Vec<f64>), String> {
    let ring = oval(&[])?;
    let own = changed(ring.files.car.text(), &SETUP)?;
    let car = car_file::parse_car(&own).map_err(|error| error.to_string())?;
    let own = CarFile::new(&own).ok_or("the car's file is too long")?;
    let places = vec![Place::Driver(1.0), Place::Driver(0.2), Place::Person(own)];
    let circuit = ring.files.clone();
    let header = Header {
        circuit,
        places,
        grid: vec![0, 1, 2],
        laps: 4,
        tyres: Tyres::Warm,
        seed: 1,
        level: Level::Warnings,
        program: String::new(),
    };
    let (mut blue, mut stalled) = (0, 0);
    let driven = drive(&ring, &header, |contest| {
        let field = contest.field();
        let time = field.time();
        blue += field.stewards().is_some_and(|stewards| stewards.flag(1) == Flag::Blue) as u64;
        let is_stalled = (2_000..2_400).contains(&time);
        stalled += (is_stalled && field.is_see_through(2)) as u64;
        let wish = match time {
            _ if is_stalled => Wish::Unsteered,
            LEAVES => Wish::Leave,
            _ => Wish::None,
        };
        // Into second gear.
        let shift_up = (time / 5_000).min(1) as u32;
        let own = along(ring.circuit.track(), &car, field.runners()[2].snapshot(), 21.0);
        vec![Order { input: ControlInput { shift_up, ..own }, wish }]
    })?;
    if blue < 1_000 || stalled < 390 {
        return Err(format!("change simlab/race/src/rules.rs until somebody is lapped and stalls: {blue} and {stalled} ticks"));
    }
    let mut compared = Vec::new();
    for from in PLACES {
        for way in WAYS {
            let measure = driven.contest.field().stewards().and_then(|stewards| stewards.measure(2, from, from + way));
            let Some(measure) = measure else { return Err(String::from("the judge has nothing to compare the person with")) };
            compared.extend([measure.time, measure.free]);
        }
    }
    Ok((driven, compared))
}

fn digest(races: &[Driven], more: &[f64]) -> u64 {
    let mut digest = Digest::new();
    races.iter().flat_map(|race| &race.hashes).for_each(|hash| digest.add(*hash));
    more.iter().for_each(|number| digest.add(number.to_bits()));
    digest.value()
}

/// `races hashes [judged]`: with the rules off, or those with them on.
pub fn hashes(words: &[String]) -> Result<(), String> {
    let races = if words.first().is_some_and(|word| word == "judged") {
        let (driven, told) = judged()?;
        println!("{told:?}");
        let (lapped, compared) = lapped()?;
        println!("compared {compared:?}");
        vec![driven, lapped]
    } else {
        races()?
    };
    for (race, driven) in races.iter().enumerate() {
        for (second, hash) in driven.hashes.iter().enumerate() {
            println!("{race} {second:4} {hash:016x}");
        }
    }
    Ok(())
}

pub fn rules(words: &[String]) -> Result<(), String> {
    let (races, judged, lapped) = std::thread::scope(|scope| {
        let (judged, lapped) = (scope.spawn(judged), scope.spawn(lapped));
        let races = races();
        let judged = judged.join().unwrap_or(Err(String::from("a race panicked")));
        (races, judged, lapped.join().unwrap_or(Err(String::from("a race panicked"))))
    });
    let (lapped, compared) = lapped?;
    let (races, judged) = (races?, [judged?.0, lapped]);
    // They would miss what they don't touch.
    let finished = |driven: &Driven| {
        let runners = driven.contest.field().runners();
        runners.iter().filter(|runner| matches!(runner.fate(), Fate::Finished(_))).count()
    };
    let (front_driven, others) = races.split_last().ok_or("no races")?;
    if finished(front_driven) != 2 {
        return Err(String::from("change simlab/race/src/rules.rs until both opponents finish with driven front wheels"));
    }
    for driven in others {
        let has_finished = finished(driven);
        if driven.returns < 2 || has_finished < 5 || driven.blows == 0 {
            return Err(format!(
                "change simlab/race/src/rules.rs until its races have it all: {} came back, {has_finished} finished, {} blows",
                driven.returns, driven.blows
            ));
        }
    }
    let now = [digest(&races, &[]), digest(&judged, &compared)];
    match words.first().map(|word| word.as_str()) {
        Some("check") if now == [RULES, JUDGE] => {
            println!("races: the opponents, the rules and the judge are as before: RULES is {RULES:016x} and JUDGE {JUDGE:016x}");
            Ok(())
        }
        Some("check") => {
            let (what, lost) = if now[0] == RULES {
                ("the judge, or how opponents drive with one, has", "races with the rules on")
            } else {
                ("opponents, rules or physics have", "races")
            };
            Err(format!(
                "FAILED: {what} changed. RULES is {RULES:016x} and JUDGE {JUDGE:016x}, and would be {:016x} and {:016x}.\n\
                 Run `races rules write` and commit what it writes. Older recordings of {lost} can't be played then.",
                now[0], now[1]
            ))
        }
        Some("write") => {
            let mut text = String::new();
            for line in read(SOURCE)?.lines() {
                match (0..LINES.len()).find(|&i| line.starts_with(LINES[i])) {
                    Some(i) => text.push_str(&format!("{}0x{:016x};\n", LINES[i], now[i])),
                    None => text.push_str(&format!("{line}\n")),
                }
            }
            std::fs::write(SOURCE, text).map_err(|error| format!("{SOURCE}: {error}"))
        }
        _ => Err(String::from("see src/main.rs")),
    }
}
