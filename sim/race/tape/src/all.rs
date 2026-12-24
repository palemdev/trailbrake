//! Recordings of races, which play back bit for bit.
//!
//! A recording has the start of a race and what its people did in each tick: the drivers of the computer do the same
//! again, since they only go by what they see. So a race of 12 cars takes no more room than a drive alone. Of the track
//! and the practised line it holds only the hashes, and of the cars the whole files.
//!
//! It is another kind of file than that of a single drive, which `sim/replay` reads, but codes inputs in the same way.
//! Only a program with the same `sim::PHYSICS` and `racecraft::RULES` can play it. Once a second it has the hash of the
//! whole race, so a race that comes out differently is noticed in the second in which it parts.
//!
//! **To record,** make a `Recorder`, give it every tick, and append the blocks that it hands over to a file, in their
//! order and on another thread. **To play,** open a `Recording` and make a `Player`. Recordings are untrusted: any bytes
//! are fine. One that stops in the middle, because the program crashed, is good up to there.
//!
//! `format.rs` says what the bytes are.

mod format;
mod player;
mod recorder;
mod recording;
#[cfg(test)]
mod tests;

pub use player::{PlayError, Player};
pub use recorder::Recorder;
pub use recording::{OpenError, Recording};

use racecraft::{Seat, Start, Tyres};
use replay::{CarFile, FileHash, TrackFile};

/// Who has a place among the cars, as in `racecraft::Seat`.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Empty,
    /// With the file of their car, which holds their setup.
    Person(CarFile),
    /// With a share of the grip above 0 and up to 2.
    Driver(f64),
}

/// The files that a `racecraft::Circuit` was made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CircuitFiles {
    pub track: TrackFile,
    /// The practised line.
    pub line: FileHash,
    /// The opponents' car.
    pub car: CarFile,
}

/// How a race began, and by which program.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub circuit: CircuitFiles,
    pub places: Vec<Place>,
    /// The places from the first car on the grid to the last.
    pub grid: Vec<usize>,
    pub laps: u32,
    pub tyres: Tyres,
    pub seed: u64,
    /// The version of the program that recorded. At most 64 bytes are kept.
    pub program: String,
}

impl Header {
    /// What `racecraft::Contest` begins with. `None` if a person's car file can't be read.
    pub fn start(&self) -> Option<Start> {
        let mut seats = Vec::with_capacity(self.places.len());
        for place in &self.places {
            seats.push(match place {
                Place::Empty => Seat::Empty,
                Place::Person(file) => Seat::Person(car_file::parse_car(file.text()).ok()?),
                Place::Driver(share) => Seat::Driver(*share),
            });
        }
        Some(Start { seats, grid: self.grid.clone(), laps: self.laps, tyres: self.tyres, seed: self.seed })
    }

    /// How many give orders.
    pub(crate) fn people(&self) -> usize {
        self.places.iter().filter(|place| matches!(place, Place::Person(_))).count()
    }
}
