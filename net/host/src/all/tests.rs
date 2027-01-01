//! A server and its players in one program, on the oval of `simlab/physics`, with a made-up net and clock. Each row of
//! the tables in `docs/M5-MULTIPLAYER.md` has a test here.

mod car;
mod casters;
mod connection;
mod hostile;
mod limits;
mod liveries;
mod net;
mod phases;
mod qualifying;
mod rules;
mod wishes;

use std::sync::OnceLock;

use tb_types::Snapshot;
use wire::{Role, Stage, Values};

use super::*;
use net::*;

/// Xorshift, so that each run is the same.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: u64) -> u64 {
        (self.next() >> 8) % end
    }
}

fn world() -> World {
    static WORLD: OnceLock<World> = OnceLock::new();
    let make = || {
        let (car, track) = (include_str!("tests/roadster.car"), include_str!("tests/reference.track"));
        World {
            version: String::from("test"),
            car: String::from("roadster"),
            track_name: String::from("reference"),
            content: wire::content_of(car, track),
            garage: car_file::parse_garage(car).unwrap(),
            track: Arc::new(track::parse_track(track).unwrap()),
            circuit: None,
        }
    };
    WORLD.get_or_init(make).clone()
}

fn settings() -> Settings {
    Settings {
        name: String::from("Test server"),
        most_players: 12,
        most_per_address: 4,
        practice_minutes: 0,
        qualifying_minutes: 0,
        race_laps: 1,
        has_contact: true,
        level: Level::Warnings,
        opponents: None,
        most_casters: 2,
        caster_code: None,
        minute: 900,
        is_listed: false,
    }
}
