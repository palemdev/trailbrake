//! Records a drive to a file, plays it back, and says where it comes out differently.
//!
//!     tool record FILE CAR [OTHER_CAR]     drives for a minute; with another car, it goes on with that one midway
//!     tool play FILE                       plays it, and compares the hashes
//!     tool hashes FILE FROM TO             the hash of the state after each of these ticks, counted from 1
//!     tool state FILE TICK                 the whole state after that tick
//!     tool time FILE                       what recording this drive costs the thread that simulates
//!
//! With `--on TRACK` the road is that track file, and without it the flat plane. After that, `--in damp` or `--in rain` wets the
//! track for `record`. A recording knows its own weather. A recording has its cars with it, but
//! of the track only the name and the hash.
//!
//! `play` exits with 1 if the drive comes out differently or if the file is damaged. A file that is only cut off is
//! fine.

mod drive;

use drive::Place;
use replay::{CarFile, End, Header, Player, Recorder, Recording, TrackFile};
use sim::{Car, State};
use std::fs::File;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;
use tb_types::{ControlInput, Plane, Road, Weather, DT};
use track::Track;

const USAGE: &str = "usage: tool record FILE CAR [OTHER_CAR]
       tool play FILE
       tool hashes FILE FROM TO
       tool state FILE TICK
       tool time FILE
Each can end with --on TRACK, and record then with --in WEATHER.";
/// The recording's name for what wrote it. The bits go by the physics, so the hashes tell the rest.
const PROGRAM: &str = "sim/replay/tool";

type Cars = Vec<(CarFile, Car)>;

fn main() -> ExitCode {
    let mut words: Vec<String> = std::env::args().collect();
    let mut wanted = None;
    if words.len() > 4 && words[words.len() - 2] == "--in" && words[1] == "record" {
        wanted = Weather::named(&words[words.len() - 1]);
        // An unknown weather stays, and is answered with how this program is used.
        words.truncate(words.len() - if wanted.is_some() { 2 } else { 0 });
    }
    let end = words.len();
    let done = if end > 2 && words[end - 2] == "--on" {
        // What is to be recorded may take the place of a recording, whose weather means nothing.
        let recorded = if words[1] == "record" { None } else { recorded_weather(&words[2]) };
        let weather = wanted.or(recorded).unwrap_or(Weather::Dry);
        on_track(&words[end - 1], weather).and_then(|place| run(place, &words[..end - 2]))
    } else if wanted.is_some() {
        Err(String::from(USAGE))
    } else {
        run(Place { road: Plane::FLAT, track: TrackFile::none(), start: None }, &words)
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

fn run<R: Road>(place: Place<R>, words: &[String]) -> Result<bool, String> {
    match (word(words, 1), words.len()) {
        ("record", 4 | 5) => record(place, &words[2], &words[3..]),
        ("play", 3) => play(place, &words[2]),
        ("hashes", 5) => hashes(place, &words[2], &words[3], &words[4]),
        ("state", 4) => state(place, &words[2], &words[3]),
        ("time", 3) => time(place, &words[2]),
        _ => Err(String::from(USAGE)),
    }
}

/// `None` if it can't be read. `open` says why.
fn recorded_weather(path: &str) -> Option<Weather> {
    Recording::open(std::fs::read(path).ok()?).ok().map(|recording| recording.header().weather)
}

fn on_track(path: &str, weather: Weather) -> Result<Place<Track>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let road = track::parse_track(&text).map_err(|error| format!("{path}: {error}"))?.in_weather(weather);
    let name = Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path);
    let start = Some((road.info().start, road.info().start_facing));
    Ok(Place { road, track: TrackFile::new(name, &text, weather), start })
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
        let file = CarFile::new(&text).ok_or_else(|| format!("{path}: it is too long for a recording"))?;
        cars.push((file, car));
    }
    Ok(cars)
}

fn open<R: Road>(place: Place<R>, path: &str) -> Result<Player<R>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let recording = Recording::open(bytes).map_err(|error| format!("{path}: {error}"))?;
    Player::new(recording, place.track.hash, place.road).map_err(|error| format!("{path}: {error}"))
}

fn record<R: Road>(place: Place<R>, path: &str, cars: &[String]) -> Result<bool, String> {
    let weather = place.road.weather();
    let mut cars = load(cars)?;
    for (_, car) in &mut cars {
        *car = car.for_weather(weather);
    }
    let header = Header { car: cars[0].0.clone(), track: place.track.clone(), weather, program: String::from(PROGRAM) };
    let mut file = BufWriter::new(File::create(path).map_err(|error| format!("{path}: {error}"))?);
    let mut result = Ok(());
    let mut size = 0;
    let ticks = drive::drive(&place, &cars, &header, |block| {
        size += block.len();
        if result.is_ok() {
            result = file.write_all(block);
        }
    });
    result.and_then(|_| file.flush()).map_err(|error| format!("{path}: {error}"))?;
    println!("recorded {} s in {size} bytes", ticks as f64 * DT);
    Ok(true)
}

fn play<R: Road>(place: Place<R>, path: &str) -> Result<bool, String> {
    let mut player = open(place, path)?;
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
fn visit<R: Road>(
    player: &mut Player<R>,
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

fn hashes<R: Road>(place: Place<R>, path: &str, from: &str, to: &str) -> Result<bool, String> {
    let mut player = open(place, path)?;
    let mut out = BufWriter::new(io::stdout());
    visit(&mut player, number(from)?, number(to)?, |tick, state| writeln!(out, "{tick} {:016x}", sim::hash(state)))?;
    out.flush().map_err(said)?;
    Ok(true)
}

fn state<R: Road>(place: Place<R>, path: &str, tick: &str) -> Result<bool, String> {
    let mut player = open(place, path)?;
    let tick = number(tick)?;
    let mut out = BufWriter::new(io::stdout());
    visit(&mut player, tick, tick, |_, state| writeln!(out, "{state:#?}"))?;
    out.flush().map_err(said)?;
    Ok(true)
}

/// Records the same ticks again from memory, without the simulation or the jumps in between.
fn time<R: Road>(place: Place<R>, path: &str) -> Result<bool, String> {
    let mut player = open(place, path)?;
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
