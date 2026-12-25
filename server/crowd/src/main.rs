//! Scripted players for a real server, over real UDP.
//!
//!     crowd ADDRESS PLAYERS SECONDS [ready] [flood N] [light]
//!
//! Each player has a thread and a socket of its own, as in the game, and the AI driver at a pace of its own. `ready`
//! presses "Ready", so that races begin. `flood` sends N bad packets a second besides: damaged ones, ones that are well
//! formed and wrong, and rubbish. `light` leaves out the work for the other cars in all but two players, to spare the
//! computer. Run it at the top of the repository, against a server of the same build.
//!
//! It exits with 1 unless everybody was online to the end, drove, and was where the server had them.

mod flood;
mod player;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use driver::{Course, Limits, Origin, PractisedLine, Station};
use player::{Report, World};
use track::Centre;

const USAGE: &str = "usage: crowd ADDRESS PLAYERS SECONDS [ready] [flood N] [light]";

struct Wishes {
    address: String,
    players: usize,
    time: Duration,
    is_ready: bool,
    flood: u64,
    is_light: bool,
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(wishes) = wishes(&words) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&wishes) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("crowd: {message}");
            ExitCode::from(2)
        }
    }
}

fn wishes(words: &[String]) -> Option<Wishes> {
    let mut wishes = Wishes {
        address: words.first()?.clone(),
        players: words.get(1)?.parse().ok()?,
        time: Duration::from_secs(words.get(2)?.parse().ok()?),
        is_ready: false,
        flood: 0,
        is_light: false,
    };
    let mut i = 3;
    while i < words.len() {
        match words[i].as_str() {
            "ready" => wishes.is_ready = true,
            "light" => wishes.is_light = true,
            "flood" => {
                i += 1;
                wishes.flood = words.get(i)?.parse().ok()?;
            }
            _ => return None,
        }
        i += 1;
    }
    Some(wishes)
}

fn world() -> Result<World, String> {
    let read = |path: &str| match std::fs::read_to_string(path) {
        // As the server and the game read them, also after Git for Windows has had them.
        Ok(text) => Ok(text.replace('\r', "")),
        Err(error) => Err(format!("{path}: {error}")),
    };
    let (car, track) = (read(garage::CAR_FILE)?, read("content/tracks/falkenbruch.track")?);
    let content = wire::content_of(&car, &track);
    let origin = Origin::of(&track, &car);
    let limits = Limits::of(&garage::load("", &car)?);
    let garage = car_file::parse_garage(&car).map_err(|error| error.to_string())?;
    let track = track::parse_track(&track).map_err(|error| error.to_string())?;
    let course = Course::new(track.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        Station { distance, position, forward, left, width_left, width_right }
    });
    let line = PractisedLine::read(&read("content/tracks/falkenbruch.line")?, &origin, &course)
        .map_err(|error| error.to_string())?;
    Ok(World { content, garage, track: Arc::new(track), course, limits, line })
}

fn run(wishes: &Wishes) -> Result<bool, String> {
    let world = Arc::new(world()?);
    let place = link::place_of(&wishes.address, link::USUAL_PORT)?;
    let mut threads = Vec::new();
    for number in 0..wishes.players {
        let (world, place) = (Arc::clone(&world), place.clone());
        let (time, is_ready) = (wishes.time, wishes.is_ready);
        let sees_others = !wishes.is_light || number < 2;
        threads.push(std::thread::spawn(move || player::play(&world, &place, number, time, is_ready, sees_others)));
        // Not all at once, as with people.
        std::thread::sleep(Duration::from_millis(50));
    }
    let flood = (wishes.flood > 0).then(|| {
        let (place, rate, time) = (place.clone(), wishes.flood, wishes.time);
        std::thread::spawn(move || flood::flood(&place, rate, time))
    });
    let mut is_good = true;
    println!("{}", Report::HEAD);
    for thread in threads {
        let report = thread.join().map_err(|_| String::from("a player ended in a panic"))??;
        println!("{report}");
        is_good &= report.is_good();
    }
    if let Some(flood) = flood {
        println!("{}", flood.join().map_err(|_| String::from("the flood ended in a panic"))??);
    }
    Ok(is_good)
}
