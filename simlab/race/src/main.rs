//! Races without a picture. Run it at the top of the repository.
//!
//!     races whole CARS LAPS SEED [FILE]   a race from the grid to the end, with a person who doesn't look out for others.
//!                                         It is recorded, into the file if there is one, and has to play back.
//!     races play FILE                     such a file, or one of the game's
//!     races check                         some short races, whose results have to make sense
//!     races hashes                        what two compilers or two systems have to agree on
//!     races rules check|write             whether opponents and rules are as before; `write` puts what they are now into
//!                                         `racecraft::RULES`, and older recordings of races can't be played any more
//!
//! The rest is the experiment of M4 with overtaking, which goes into `sim/racecraft` later. It counts how often cars
//! touch.
//!
//!     race solo SHARE            two flying laps alone
//!     race pass left|right|any   a quicker car behind a slower one, before the hairpin
//!     race beside hairpin|quick  two equal cars side by side into a bend
//!     race start CARS SEED LAPS  from the grid
//!     race tow                   what a tow is worth
//!     race moves SHARE           how far off its path a car gets in moves of 1.5 to 4 s
//!
//! `lanes` at the end looks speeds up instead of working them out, and `trace` tells what led to each contact.

mod field;
mod road;
mod rules;
mod ways;
mod whole;

use field::{Entry, Field, Rules};
use road::{Circuit, TARGETS};

const ALL: [bool; TARGETS] = [true; TARGETS];

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.first().map(|word| word.as_str()) {
        Some("whole") => whole::whole(&words[1..]),
        Some("play") => whole::play(&words[1..]),
        Some("check") => whole::check(),
        Some("hashes") => rules::hashes(),
        Some("rules") => rules::rules(&words[1..]),
        _ => {
            experiment(words);
            return std::process::ExitCode::SUCCESS;
        }
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("races: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn experiment(mut words: Vec<String>) {
    let mut take = |name: &str| {
        let found = words.iter().position(|word| word == name);
        found.map(|i| words.remove(i)).is_some()
    };
    let (looks_up, traces) = (take("lanes"), take("trace"));
    let word = |i: usize| words.get(i).map_or("", |word| word.as_str());
    let number = |i: usize, usual: f64| word(i).parse::<f64>().unwrap_or(usual);
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let (car_text, track_text) = (read(garage::CAR_FILE), read("content/tracks/falkenbruch.track"));
    let car = garage::load("", &car_text).unwrap();
    let track = track::parse_track(&track_text).unwrap();
    let origin = driver::Origin::of(&track_text, &car_text);
    let road = Circuit::new(&car, track, &read("content/tracks/falkenbruch.line"), &origin).unwrap();
    let rules = || Rules { looks_up };
    match word(0) {
        "solo" => {
            for i in 1..words.len() {
                println!("share {}: {:?}", word(i), solo(&road, &car, number(i, 1.0)));
            }
        }
        "pass" => pass(&road, &car, word(1), traces, looks_up),
        "beside" => beside(&road, &car, word(1), looks_up, traces),
        "start" => start(&road, &car, rules(), number(1, 12.0) as usize, number(2, 1.0) as u64, number(3, 0.0), traces),
        "moves" => moves(&road, &car, number(1, 1.0)),
        "tow" => tow(&road, &car, looks_up),
        _ => eprintln!("see src/main.rs"),
    }
}

fn entry(progress: f64, target: usize, share: f64) -> Entry {
    Entry { progress, target, share, free_from: f64::MIN, allowed: ALL, move_time: None }
}

/// The times of two flying laps in s.
fn solo(road: &Circuit, car: &sim::Car, share: f64) -> [f64; 2] {
    let mut field = Field::new(road, car, Rules { looks_up: false }, &[entry(-60.0, 0, share)]);
    let mut at = [0.0; 4];
    for lap in 0..3 {
        while field.racers[0].progress < lap as f64 * road.course.length && field.tick < 900_000 {
            field.step();
        }
        at[lap] = field.tick as f64 * 1e-3;
    }
    [at[1] - at[0], at[2] - at[1]]
}

fn trace(field: &Field) {
    let mut row = format!("{:6.1}", field.tick as f64 * 1e-3);
    for racer in &field.racers {
        row.push_str(&format!(" | {:7.1} {:5.1} {:5.1} {} {:.2}", racer.progress, racer.offset(), racer.speed(), racer.target(), racer.air));
    }
    println!("{row}");
}

/// A slow car, and one behind it that is quicker, from the bend before the long straight on.
fn pass(road: &Circuit, car: &sim::Car, side: &str, traces: bool, looks_up: bool) {
    // To pass on the left, the slow car has to be on the right, and may not use the rest.
    let allowed = match side {
        "left" => [false, true, true, false, false, false],
        "right" => [false, false, false, false, true, true],
        _ => ALL,
    };
    let mut done = 0;
    let mut trials = 0;
    for (gap, free_from) in [(8.0, 950.0), (16.0, 1100.0), (24.0, 1250.0), (32.0, 1400.0), (40.0, 1550.0)] {
        for slow in [0.84, 0.86, 0.88, 0.90] {
            let quick = slow + 0.1;
            let slow_one = Entry { free_from, allowed, ..entry(700.0, 0, slow) };
            let quick_one = Entry { free_from, ..entry(700.0 - gap, 0, quick) };
            let mut field = Field::new(road, car, Rules { looks_up }, &[slow_one, quick_one]);
            field.tells = traces;
            let mut past = None;
            while field.racers[0].progress < 2500.0 && field.tick < 200_000 {
                field.step();
                let ahead = field.racers[1].progress - field.racers[0].progress;
                if ahead > ways::LENGTH && past.is_none() {
                    past = Some(field.racers[1].progress);
                } else if ahead < 0.0 {
                    past = None;
                }
            }
            let ahead = field.racers[1].progress - field.racers[0].progress;
            let is_good = past.is_some() && field.inside.is_empty() && field.racers.iter().all(|racer| racer.off_ticks == 0);
            done += is_good as u32;
            trials += 1;
            println!(
                "{side}: {gap} m behind, free from {free_from:.0} m, shares {slow:.2} and {quick:.3}: past at {}, {ahead:.0} m ahead at 2500 m, {}",
                past.map_or(String::from("-"), |at| format!("{at:.0} m")),
                told(&field)
            );
        }
    }
    println!("{side}: {done} of {trials} clean passes");
}

fn told(field: &Field) -> String {
    let sum = |of: fn(&field::Racer) -> u64| field.racers.iter().map(of).sum::<u64>();
    format!(
        "room {:.2} m, {} times touching at up to {:.1} m/s, wheels off {} ms, lost {} ms, {} changes",
        field.least_room,
        field.inside.len(),
        field.hardest,
        sum(|racer| racer.off_ticks),
        sum(|racer| racer.lost_ticks),
        sum(|racer| racer.changes as u64),
    )
}

fn beside(road: &Circuit, car: &sim::Car, bend: &str, looks_up: bool, traces: bool) {
    let (from, to) = if bend == "hairpin" { (1500.0, 2350.0) } else { (-150.0, 600.0) };
    let (mut done, mut trials) = (0, 0);
    for lanes in [(2, 4), (4, 2), (1, 3), (5, 3)] {
        for back in [0.0, 1.5, 3.0] {
            let entries = [entry(from, lanes.0, 0.95), entry(from - back, lanes.1, 0.95)];
            let mut field = Field::new(road, car, Rules { looks_up }, &entries);
            let mut beside = 0;
            while field.racers.iter().any(|racer| racer.progress < to) && field.tick < 120_000 {
                field.step();
                beside += ((field.racers[0].progress - field.racers[1].progress).abs() < ways::LENGTH) as u64;
                if traces && field.tick % 500 == 0 {
                    trace(&field);
                }
            }
            done += (field.inside.is_empty() && field.racers.iter().all(|racer| racer.off_ticks == 0)) as u32;
            trials += 1;
            println!(
                "{bend}: lanes {lanes:?}, {back} m apart: beside each other for {:.1} of {:.1} s, {}",
                beside as f64 * 1e-3,
                field.tick as f64 * 1e-3,
                told(&field)
            );
        }
    }
    println!("{bend}: {done} of {trials} clean");
}

fn start(road: &Circuit, car: &sim::Car, how: Rules, count: usize, seed: u64, laps: f64, traces: bool) {
    // The order on the grid by a small generator.
    let mut random = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut entries = Vec::new();
    let mut shares: Vec<f64> = (0..count).map(|i| 1.0 - 0.1 * i as f64 / (count - 1).max(1) as f64).collect();
    for i in 0..count {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let share = shares.remove(random as usize % shares.len());
        entries.push(entry(-8.0 - 8.0 * i as f64, if i % 2 == 0 { 4 } else { 2 }, share));
    }
    let mut field = Field::new(road, car, how, &entries);
    field.tells = traces;
    let end = 550.0 + laps * road.course.length;
    let began = std::time::Instant::now();
    let (mut worst, mut passes, mut order) = (0.0_f64, 0, field.order());
    while field.racers.iter().any(|racer| racer.progress < end) && field.tick < 40_000 + (laps * 140_000.0) as u64 {
        let tick = std::time::Instant::now();
        field.step();
        worst = worst.max(tick.elapsed().as_secs_f64());
        // Whoever is ahead by a car's length has passed.
        if field.tick % 100 == 0 {
            for i in 1..count {
                let (front, back) = (order[i - 1], order[i]);
                if field.racers[back].progress > field.racers[front].progress + ways::LENGTH {
                    order.swap(i - 1, i);
                    passes += (field.racers[front].progress > 550.0) as u32;
                }
            }
        }
    }
    let early = field.inside.iter().filter(|found| found.2 < 550.0).count();
    let places: Vec<i32> = field.inside.iter().filter(|found| found.2 >= 550.0).map(|found| found.2 as i32).collect();
    println!(
        "{count} cars, seed {seed}: {} contacts up to 550 m and {} later, {passes} passes after 550 m, {}; {:.0} us a tick, {:.0} at most",
        early,
        places.len(),
        told(&field),
        began.elapsed().as_secs_f64() / field.tick as f64 * 1e6,
        worst * 1e6
    );
    for racer in field.racers.iter().filter(|racer| traces && racer.off_ticks > 0) {
        println!("  off for {} ms from {:?}", racer.off_ticks, racer.first_off);
    }
    if !places.is_empty() {
        println!("  later contacts at {places:?}");
    }
}

/// Two equal cars with the second one in the tow, which may not pass.
fn tow(road: &Circuit, car: &sim::Car, looks_up: bool) {
    {
        let entries = [entry(700.0, 0, 0.95), Entry { free_from: f64::MAX, ..entry(680.0, 0, 0.95) }];
        let mut field = Field::new(road, car, Rules { looks_up }, &entries);
        let mut at = [[0.0; 2]; 2];
        let mut fastest: f64 = 0.0;
        while field.racers[1].progress < 2250.0 && field.tick < 120_000 {
            field.step();
            for (i, racer) in field.racers.iter().enumerate() {
                for (k, place) in [950.0, 1950.0].iter().enumerate() {
                    if at[i][k] == 0.0 && racer.progress >= *place {
                        at[i][k] = field.tick as f64 * 1e-3;
                    }
                }
            }
            fastest = fastest.max(field.racers[1].speed());
        }
        println!(
            "tow: 950 to 1950 m in {:.2} s ahead and {:.2} s behind, which reached {:.1} m/s; {}",
            at[0][1] - at[0][0],
            at[1][1] - at[1][0],
            fastest,
            told(&field)
        );
    }
}

/// One car alone, which goes to another lane again and again over a lap. Its error is that of the driver: from the path.
fn moves(road: &Circuit, car: &sim::Car, share: f64) {
    for time in [None, Some(1.5), Some(2.0), Some(3.0), Some(4.0)] {
        let mut errors: Vec<(f64, i32, usize, usize)> = Vec::new();
        let (mut off, mut lost) = (0, 0);
        for first in 0..4 {
            let mut field = Field::new(road, car, Rules { looks_up: false }, &[entry(-60.0, 0, share)]);
            let mut target = 0;
            // Every 5 s, begun at other places in each lap.
            let mut next = 8_000 + 1_250 * first as u64;
            let mut turn = first;
            while field.racers[0].progress < road.course.length && field.tick < 200_000 {
                if field.tick == next {
                    if field.tick > 8_000 + 1_250 * first as u64 {
                        errors.last_mut().unwrap().0 = field.racers[0].worst_error;
                    }
                    let from = target;
                    if time.is_some() {
                        target = [2, 4, 1, 3, 5, 0, 3][turn % 7];
                    }
                    turn += 1;
                    next += 5_000;
                    let racer = &mut field.racers[0];
                    racer.entry.allowed = [false; TARGETS];
                    racer.entry.allowed[target] = true;
                    racer.entry.move_time = time;
                    racer.worst_error = 0.0;
                    errors.push((0.0, racer.progress as i32, from, target));
                }
                field.step();
            }
            errors.pop();
            off += field.racers[0].off_ticks;
            lost += field.racers[0].lost_ticks;
        }
        errors.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = |part: f64| errors[((errors.len() - 1) as f64 * part) as usize].0;
        let name = time.map_or(String::from("none"), |time| format!("{time} s"));
        println!(
            "share {share}, moves of {name}: {} of them, off the path by {:.2} m in half, {:.2} in 90%, {:.2} at most; wheels off {off} ms, lost {lost} ms; worst {:?}",
            errors.len(), at(0.5), at(0.9), at(1.0), &errors[errors.len() - 3..]
        );
    }
}
