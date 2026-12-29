//! Turns drives into paths, and says how far a path is from the drive that it was made of.
//!
//!     tool measure RECORDING TRACK [EVERY]       plays a recording, keeps a sample every so many ticks (20), and
//!                                                compares each tick of the path with the drive
//!     tool cut RECORDING TRACK FROM TO FILE      writes each tick of a part of it, as a path with a sample per tick
//!     tool check FILE [EVERY]                    compares as `measure` does, but with such a file for the drive
//!
//! `measure` and `check` exit with 1 if the path is too far off. Only `measure` says how long things take, so that the
//! output of `check` is always the same. A recording can only be played as long as nobody changes the physics, so
//! `ci.sh` checks the files in `testdata`, which `cut` has made of real drives.

mod errors;

use errors::Errors;
use replay::{FileHash, Played, Player, Recording};
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;
use timing::Timer;
use trace::{file, Path, Recorder, Sample, Sampler, View, EVERY};

const USAGE: &str = "usage: tool measure RECORDING TRACK [EVERY]
       tool cut RECORDING TRACK FROM TO FILE
       tool check FILE [EVERY]";

/// A tick of a drive, and whether the car jumped just before it.
struct Tick {
    sample: Sample,
    is_jump: bool,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let word = |i: usize| if i < words.len() { words[i].as_str() } else { "" };
    let done = match (word(1), words.len()) {
        ("measure", 4) => drive(word(2), word(3)).and_then(|ticks| measure(&ticks, EVERY, true)),
        ("measure", 5) => {
            drive(word(2), word(3)).and_then(|ticks| number(word(4)).and_then(|every| measure(&ticks, every, true)))
        }
        ("cut", 7) => cut(&words),
        ("check", 3) => known(word(2)).and_then(|ticks| measure(&ticks, EVERY, false)),
        ("check", 4) => known(word(2)).and_then(|ticks| number(word(3)).and_then(|every| measure(&ticks, every, false))),
        _ => Err(String::from(USAGE)),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn number(word: &str) -> Result<u64, String> {
    word.parse::<u64>().map_err(|_| format!("`{word}` isn't a whole number"))
}

/// All ticks of a recording.
fn drive(path: &str, track: &str) -> Result<Vec<Tick>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let recording = Recording::open(bytes).map_err(|error| format!("{path}: {error}"))?;
    let text = std::fs::read_to_string(track).map_err(|error| format!("{track}: {error}"))?;
    let road = track::parse_track(&text).map_err(|error| format!("{track}: {error}"))?.in_weather(recording.header().weather);
    let mut timer = Timer::new(road.info());
    let info = road.info().clone();
    let mut player =
        Player::new(recording, FileHash::of(text.as_bytes()), road).map_err(|error| format!("{path}: {error}"))?;
    let mut ticks = Vec::new();
    let mut is_jump = true;
    loop {
        let snapshot = *player.latest();
        let lap = timer.after(&snapshot).lap;
        ticks.push(Tick { sample: Sample { time: player.ticks(), snapshot, lap, is_automatic: false }, is_jump });
        match player.advance() {
            None => break,
            Some(Played::Tick(_)) => is_jump = false,
            Some(Played::Jump(why)) => {
                is_jump = true;
                if let replay::Jump::Reload(_) = why {
                    timer = Timer::new(&info);
                }
            }
        }
    }
    if player.divergence().is_some() {
        return Err(format!("{path}: the drive comes out differently, so the physics or the track have changed"));
    }
    Ok(ticks)
}

/// All ticks of a file that `cut` has made.
fn known(path: &str) -> Result<Vec<Tick>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let (head, path) = file::read(&bytes).map_err(|error| format!("{path}: {error}"))?;
    println!("{head}");
    let (start, end) = (path.start(), path.end());
    let mut view = View::new(path);
    Ok((start..end + 1).map(|time| Tick { sample: view.at(time as f64), is_jump: time == start }).collect())
}

fn cut(words: &[String]) -> Result<bool, String> {
    let ticks = drive(&words[2], &words[3])?;
    let (from, to) = (number(&words[4])?, number(&words[5])?);
    let mut recorder = Recorder::new();
    for tick in &ticks {
        if tick.sample.time >= from && tick.sample.time <= to {
            recorder.push(&tick.sample, tick.is_jump);
        }
    }
    let path = recorder.path().ok_or("there is nothing at these ticks")?;
    if !path.breaks().is_empty() {
        return Err(String::from("the car jumps in between"));
    }
    let head = format!("Every tick from {from} to {to} of a drive.");
    let bytes = file::write(&head, &path).ok_or("the path is too long")?;
    std::fs::write(&words[6], &bytes).map_err(|error| format!("{}: {error}", words[6]))?;
    println!("{} bytes", bytes.len());
    Ok(true)
}

/// What the game would keep of the drive.
fn sampled(ticks: &[Tick], every: u64) -> Option<(Path, usize)> {
    let mut recorder = Recorder::new();
    let mut sampler = Sampler::new(every);
    let mut count = 0;
    let mut keep = |sample: &Sample, is_jump: bool| {
        recorder.push(sample, is_jump);
        count += 1;
    };
    for Tick { sample, is_jump } in ticks {
        if *is_jump {
            sampler.jump(sample, &mut keep);
        } else {
            sampler.tick(sample, &mut keep);
        }
    }
    sampler.finish(&mut keep);
    recorder.path().map(|path| (path, count))
}

fn measure(ticks: &[Tick], every: u64, is_timed: bool) -> Result<bool, String> {
    let (path, count) = sampled(ticks, every).ok_or("there is no drive")?;
    let bytes = file::write("", &path).ok_or("the path is too long")?;
    let seconds = (path.end() - path.start()) as f64 / 1000.0;
    println!(
        "{seconds:.1} s, {count} samples, {} jumps: {} bytes, which is {:.2} kB/s",
        path.breaks().len(),
        bytes.len(),
        bytes.len() as f64 / 1000.0 / seconds.max(0.001)
    );
    let before = Instant::now();
    let (_, path) = file::read(&bytes).map_err(|error| format!("{error}"))?;
    if is_timed {
        println!("reading and looking through it takes {:.2} ms", before.elapsed().as_secs_f64() * 1e3);
        time_views(&path);
    }

    let mut view = View::new(path);
    let mut errors = Errors::new();
    for i in 0..ticks.len() {
        // Of two at the same time, a path gives the one after the jump. The one before is only on the way there.
        if i + 1 < ticks.len() && ticks[i + 1].is_jump {
            continue;
        }
        let Tick { sample, is_jump } = &ticks[i];
        errors.add(sample, &view.at(sample.time as f64), *is_jump);
    }
    Ok(errors.report())
}

/// How long it takes to go to another second.
fn time_views(path: &Path) {
    let mut view = View::new(path.clone());
    let mut times = Vec::new();
    let mut time = path.start() + 500;
    while time < path.end() {
        let before = Instant::now();
        black_box(view.at(time as f64));
        times.push(before.elapsed().as_nanos() as u64);
        time += 1000;
    }
    times.sort_unstable();
    if !times.is_empty() {
        println!(
            "going to another second takes {:.1} us in the median and {:.1} at most",
            times[times.len() / 2] as f64 / 1e3,
            times[times.len() - 1] as f64 / 1e3
        );
    }
}
