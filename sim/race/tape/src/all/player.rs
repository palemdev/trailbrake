//! Drives a recorded race again.

use race::{Order, Refusal, Wish, MOST_CARS};
use racecraft::{Circuit, Contest};
use replay::parts::{Change, Inputs};
use replay::{CarFile, Divergence};

use super::format::{Cursor, Entry};
use super::{CircuitFiles, Recording};

/// Why a recording can't be played on this circuit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// The race was on another track, or on another version of its file.
    OtherTrack,
    /// The opponents drove another line,
    OtherLine,
    /// or another car.
    OtherCar,
    /// There is no such race, so nobody has recorded it.
    Refused(Refusal),
}

impl std::fmt::Display for PlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlayError::OtherTrack => write!(f, "the race was on another track, or on another version of it"),
            PlayError::OtherLine => write!(f, "the opponents have practised since the race"),
            PlayError::OtherCar => write!(f, "the opponents have another car since the race"),
            PlayError::Refused(refusal) => write!(f, "the recording is of a race that can't be: {refusal}"),
        }
    }
}

/// Steps a race through a recording. It compares the race wherever the recording has a hash.
pub struct Player {
    recording: Recording,
    contest: Contest,
    cursor: Cursor,
    /// One for each person, and their orders in the tick that comes.
    inputs: Vec<Inputs>,
    orders: Vec<Order>,
    /// Ticks as expected that are still to be done before the next entry.
    same: u32,
    ticks: u64,
    /// The tick of the last hash that was right.
    same_at: u64,
    divergence: Option<Divergence>,
}

/// Races are in the dry, so they don't notice the rain tyres. Without this, no race from before the cars had any could be
/// played.
fn is_same_in_the_dry(one: &CarFile, other: &CarFile) -> bool {
    let of = |file: &CarFile| tb_text::without_section(file.text(), "rain_tyre");
    one.hash() == other.hash() || of(one) == of(other)
}

impl Player {
    /// `files` are those that the circuit was made of.
    pub fn new(recording: Recording, files: &CircuitFiles, circuit: &Circuit) -> Result<Player, PlayError> {
        let recorded = &recording.header().circuit;
        if recorded.track.hash != files.track.hash {
            return Err(PlayError::OtherTrack);
        }
        if !is_same_in_the_dry(&recorded.car, &files.car) {
            return Err(PlayError::OtherCar);
        }
        if recorded.line != files.line {
            return Err(PlayError::OtherLine);
        }
        // `open` has read the cars.
        let Some(start) = recording.header().start() else { return Err(PlayError::OtherCar) };
        let contest = Contest::new(circuit, &start).map_err(PlayError::Refused)?;
        let contest = contest.with_level(recording.header().level).map_err(PlayError::Refused)?;
        let people = contest.people().len();
        let cursor = recording.begin;
        Ok(Player {
            recording,
            contest,
            cursor,
            inputs: vec![Inputs::new(); people],
            orders: vec![Order::NONE; people],
            same: 0,
            ticks: 0,
            same_at: 0,
            divergence: None,
        })
    }

    /// Does the next tick. `false` at the end.
    pub fn advance(&mut self) -> bool {
        if self.same > 0 {
            self.same -= 1;
            self.tick(&[Change::NONE; MOST_CARS]);
            return true;
        }
        loop {
            match self.recording.next(&mut self.cursor) {
                None => return false,
                Some(Entry::Same { count }) => {
                    // It is at least 1.
                    self.same = count.saturating_sub(1);
                    self.tick(&[Change::NONE; MOST_CARS]);
                    return true;
                }
                Some(Entry::Tick { changes }) => {
                    self.tick(&changes);
                    return true;
                }
                Some(Entry::Wish { person, wish }) => self.orders[person].wish = wish,
                Some(Entry::Check { hash, .. } | Entry::End { hash, .. }) => self.compare(hash),
            }
        }
    }

    /// The race after the last tick.
    pub fn contest(&self) -> &Contest {
        &self.contest
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// How many ticks have been played.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// The first place where the race wasn't as it was when it was recorded.
    pub fn divergence(&self) -> Option<Divergence> {
        self.divergence
    }

    fn tick(&mut self, changes: &[Change; MOST_CARS]) {
        for (person, inputs) in self.inputs.iter_mut().enumerate() {
            self.orders[person].input = inputs.changed_by(&changes[person]);
        }
        self.contest.step(&self.orders);
        self.ticks += 1;
        for order in &mut self.orders {
            order.wish = Wish::None;
        }
    }

    fn compare(&mut self, recorded: u64) {
        let played = self.contest.hash();
        if played == recorded {
            self.same_at = self.ticks;
        } else if self.divergence.is_none() {
            self.divergence = Some(Divergence { after: self.same_at, by: self.ticks, recorded, played });
        }
    }
}
