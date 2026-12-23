//! Records a drive to a file, plays it back, and says where it comes out differently.
//!
//!     tool record FILE CAR [OTHER_CAR]     drives for a minute; with another car, it goes on with that one midway
//!     tool play FILE CAR...                plays it, with the car files that it needs, and compares the hashes
//!     tool hashes FILE FROM TO CAR...      the hash of the state after each of these ticks, counted from 1
//!     tool state FILE TICK CAR...          the whole state after that tick
//!     tool time FILE CAR...                what recording this drive costs the thread that simulates
//!
//! `play` exits with 1 if the drive comes out differently or if the file is damaged. A file that is only cut off is
//! fine. The road is the flat plane.

mod drive;

use replay::{End, FileHash, Header, Player, Recorder, Recording};
use sim::{Car, State};
use std::fs::File;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;
use tb_types::{ControlInput, Plane, DT};

const USAGE: &str = "usage: tool record FILE CAR [OTHER_CAR]
       tool play FILE CAR...
       tool hashes FILE FROM TO CAR...
       tool state FILE TICK CAR...
       tool time FILE CAR...";
/// The recording's name for what wrote it. The bits go by the physics, so the hashes tell the rest.
const PROGRAM: &str = "sim/replay/tool";

type Cars = Vec<(FileHash, Car)>;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match (word(&words, 1), words.len()) {
        ("record", 4 | 5) => record(&words[2], &words[3..]),
        ("play", 4..) => play(&words[2], &words[3..]),
        ("hashes", 6..) => hashes(&words[2], &words[3], &words[4], &words[5..]),
        ("state", 5..) => state(&words[2], &words[3], &words[4..]),
        ("time", 4..) => time(&words[2], &words[3..]),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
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

fn word(words: &[String], at: usize) -> &str {
    if at < words.len() { words[at].as_str() } else { "" }
}

fn said(error: io::Error) -> String {
    format!("{error}")
}

fn load(paths: &[String]) -> Result<Cars, String> {
    let mut cars = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        let car = car_file::parse_car(&text).map_err(|error| format!("{path}: {error}"))?;
        cars.push((FileHash::of(text.as_bytes()), car));
    }
    Ok(cars)
}

fn open(path: &str, cars: &[String]) -> Result<Player<Plane>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let recording = Recording::open(bytes).map_err(|error| format!("{path}: {error}"))?;
    Player::new(recording, load(cars)?, FileHash::NO_FILE, Plane::FLAT).map_err(|error| format!("{path}: {error}"))
}

fn record(path: &str, cars: &[String]) -> Result<bool, String> {
    let cars = load(cars)?;
    let mut file = BufWriter::new(File::create(path).map_err(|error| format!("{path}: {error}"))?);
    let mut result = Ok(());
    let mut size = 0;
    let ticks = drive::drive(&cars, header(&cars), |block| {
        size += block.len();
        if result.is_ok() {
            result = file.write_all(block);
        }
    });
    result.and_then(|_| file.flush()).map_err(|error| format!("{path}: {error}"))?;
    println!("recorded {} s in {size} bytes", ticks as f64 * DT);
    Ok(true)
}

fn header(cars: &Cars) -> Header {
    Header { car: cars[0].0, track: FileHash::NO_FILE, program: String::from(PROGRAM) }
}

fn play(path: &str, cars: &[String]) -> Result<bool, String> {
    let mut player = open(path, cars)?;
    let (size, ticks) = (player.recording().len(), player.recording().ticks());
    let seconds = ticks as f64 * DT;
    println!("recorded by {}", player.recording().header().program);
    let rate = size as f64 / seconds.max(DT);
    println!("{seconds:.3} s in {size} bytes, which is {rate:.0} bytes/s or {:.1} MB/h", rate * 3600.0 / 1e6);
    while player.advance().is_some() {}
    let unchecked = ticks - player.recording().checked_ticks();
    let is_whole = match player.recording().end() {
        End::Finished => true,
        End::Cut => {
            println!("it is cut off, and its last {unchecked} ticks have no hash");
            true
        }
        End::Damaged { at } => {
            println!("it is damaged: byte {at} or one before it was changed, and what follows {seconds:.3} s is lost");
            false
        }
    };
    match player.divergence() {
        None => println!("the same states, with {} epochs", player.latest().epoch + 1),
        Some(found) => println!(
            "DIVERGED after tick {} and by tick {}: recorded {:016x}, played {:016x}",
            found.after, found.by, found.recorded, found.played
        ),
    }
    Ok(is_whole && player.divergence().is_none())
}

fn number(word: &str) -> Result<u64, String> {
    word.parse::<u64>().map_err(|_| format!("`{word}` isn't a whole number"))
}

/// Calls `each` with the count and the state after every tick from the first of these to the last.
fn visit(
    player: &mut Player<Plane>,
    from: u64,
    to: u64,
    mut each: impl FnMut(u64, &State) -> io::Result<()>,
) -> Result<(), String> {
    let mut seen = 0;
    while player.ticks() < to && player.advance().is_some() {
        // A jump doesn't count.
        if player.ticks() > seen {
            seen = player.ticks();
            if seen >= from {
                each(seen, player.state()).map_err(said)?;
            }
        }
    }
    Ok(())
}

fn hashes(path: &str, from: &str, to: &str, cars: &[String]) -> Result<bool, String> {
    let mut player = open(path, cars)?;
    let mut out = BufWriter::new(io::stdout());
    visit(&mut player, number(from)?, number(to)?, |tick, state| writeln!(out, "{tick} {:016x}", sim::hash(state)))?;
    out.flush().map_err(said)?;
    Ok(true)
}

fn state(path: &str, tick: &str, cars: &[String]) -> Result<bool, String> {
    let mut player = open(path, cars)?;
    let tick = number(tick)?;
    let mut out = BufWriter::new(io::stdout());
    visit(&mut player, tick, tick, |_, state| writeln!(out, "{state:#?}"))?;
    out.flush().map_err(said)?;
    Ok(true)
}

/// Records the same ticks again from memory, without the simulation or the jumps in between.
fn time(path: &str, cars: &[String]) -> Result<bool, String> {
    let mut player = open(path, cars)?;
    let first = *player.recording().first();
    let mut ticks: Vec<(ControlInput, State)> = Vec::new();
    let mut seen = 0;
    while player.advance().is_some() {
        if player.ticks() > seen {
            seen = player.ticks();
            ticks.push((player.latest().control, *player.state()));
        }
    }
    let mut recorder = Recorder::new(player.recording().header(), &first);
    let (mut all, mut with_block) = (Vec::with_capacity(ticks.len()), Vec::new());
    for (input, state) in &ticks {
        let before = Instant::now();
        let block = black_box(recorder.tick(black_box(input), black_box(state)));
        let spent = before.elapsed().as_nanos() as u64;
        if let Some(block) = block {
            recorder.reuse(block);
            with_block.push(spent);
        } else {
            all.push(spent);
        }
    }
    let mut clock = Vec::with_capacity(1000);
    for _ in 0..1000 {
        clock.push(Instant::now().elapsed().as_nanos() as u64);
    }
    println!("a tick takes {}", spread(all));
    println!("the tick once a second with a hash and a block takes {}", spread(with_block));
    println!("both include reading the clock, which takes {}", spread(clock));
    Ok(true)
}

fn spread(mut times: Vec<u64>) -> String {
    times.sort_unstable();
    if times.is_empty() {
        return String::from("nothing");
    }
    let at = |share: usize| times[(times.len() - 1) * share / 100];
    format!("{} ns in the median, {} ns at 99% and {} ns at most", at(50), at(99), at(100))
}
