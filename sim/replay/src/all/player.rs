//! Drives a recording again.

use sim::{Car, Observer, State};
use tb_types::{ControlInput, Fault, Road, Snapshot};

use super::format::{Cursor, Entry};
use super::inputs::{Change, Inputs};
use super::{FileHash, Jump, Recording};

/// Why a recording can't be played with these cars and this road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// None of the cars comes from the file that the recording was made with, at the start or at a reload.
    MissingCar(FileHash),
    /// That car isn't valid.
    UnusableCar(FileHash),
    /// The recording was made on another track.
    OtherTrack(FileHash),
}

impl std::fmt::Display for PlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlayError::MissingCar(file) => write!(f, "the recording needs the car file with hash {:016x}", file.0),
            PlayError::UnusableCar(file) => write!(f, "the car of the file with hash {:016x} isn't valid", file.0),
            PlayError::OtherTrack(file) => write!(f, "the recording needs the track file with hash {:016x}", file.0),
        }
    }
}

/// What `Player::advance` did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Played {
    /// A tick. It ends in this fault if the recorded one did.
    Tick(Result<(), Fault>),
    /// No time passed, but there is a new epoch.
    Jump(Jump),
}

/// The first place where the car wasn't as it was when it was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// The states were still the same after so many ticks,
    pub after: u64,
    /// and no more after so many.
    pub by: u64,
    /// The hash of the state in the recording, and of the state that came out.
    pub recorded: u64,
    pub played: u64,
}

/// Steps the car through a recording, and makes the snapshots that the session made, except that its epochs begin at
/// 0. It compares the state wherever the recording has a hash.
#[derive(Clone, Debug)]
pub struct Player<R> {
    recording: Recording,
    cars: Vec<(FileHash, Car)>,
    /// Which of the cars drives.
    car: usize,
    road: R,
    cursor: Cursor,
    inputs: Inputs,
    /// Ticks as expected that are still to be done before the next entry.
    same: u32,
    state: State,
    observer: Observer,
    /// The epochs of the observers before this one. A new car needs a new observer.
    past_epochs: u64,
    latest: Snapshot,
    ticks: u64,
    /// The tick of the last hash that was right.
    same_at: u64,
    divergence: Option<Divergence>,
}

impl<R: Road> Player<R> {
    /// `cars` are those that the recording may need, with the hashes of their files, and `track` is the road's.
    pub fn new(
        recording: Recording,
        cars: Vec<(FileHash, Car)>,
        track: FileHash,
        road: R,
    ) -> Result<Player<R>, PlayError> {
        if recording.header().track != track {
            return Err(PlayError::OtherTrack(recording.header().track));
        }
        let car = usable(&cars, recording.header().car)?;
        for reloaded in recording.reloads() {
            usable(&cars, reloaded)?;
        }
        let state = *recording.first();
        let mut observer = Observer::new(&cars[car].1);
        let latest = observer.begin(&cars[car].1, &road, &state);
        let cursor = recording.start;
        Ok(Player {
            recording,
            cars,
            car,
            road,
            cursor,
            inputs: Inputs::new(),
            same: 0,
            state,
            observer,
            past_epochs: 0,
            latest,
            ticks: 0,
            same_at: 0,
            divergence: None,
        })
    }

    /// Does the next tick or jump. `None` at the end.
    pub fn advance(&mut self) -> Option<Played> {
        if self.same > 0 {
            self.same -= 1;
            return Some(self.tick(&Change::NONE));
        }
        loop {
            match self.recording.next(&mut self.cursor)? {
                Entry::Same { count } => {
                    // It is at least 1.
                    self.same = count.saturating_sub(1);
                    return Some(self.tick(&Change::NONE));
                }
                Entry::Tick { change } => return Some(self.tick(&change)),
                Entry::Jump { hash, why, state } => {
                    self.compare(hash);
                    self.jump(why, &state);
                    return Some(Played::Jump(why));
                }
                // `tick` has seen to these. One is left only at the end of a recording without any ticks.
                Entry::Check { hash, .. } | Entry::End { hash, .. } => self.compare(hash),
            }
        }
    }

    fn tick(&mut self, change: &Change) -> Played {
        let input = self.inputs.changed_by(change);
        let result = self.step(&input);
        self.ticks += 1;
        self.compare_if_due();
        Played::Tick(result)
    }

    fn step(&mut self, input: &ControlInput) -> Result<(), Fault> {
        let car = &self.cars[self.car].1;
        let feedback = sim::step(car, &self.road, &mut self.state, input)?;
        self.latest = self.observer.after(car, &self.road, &self.state, input, &feedback);
        self.latest.epoch += self.past_epochs;
        Ok(())
    }

    /// Goes past a check that comes right after this tick, so that a divergence is known as early as it can be.
    fn compare_if_due(&mut self) {
        if self.same > 0 {
            return;
        }
        let mut ahead = self.cursor;
        if let Some(Entry::Check { hash, .. } | Entry::End { hash, .. }) = self.recording.next(&mut ahead) {
            self.compare(hash);
            self.cursor = ahead;
        }
    }

    fn compare(&mut self, recorded: u64) {
        let played = sim::hash(&self.state);
        if played == recorded {
            self.same_at = self.ticks;
        } else if self.divergence.is_none() {
            self.divergence = Some(Divergence { after: self.same_at, by: self.ticks, recorded, played });
        }
    }

    fn jump(&mut self, why: Jump, state: &State) {
        if let Jump::Reload(file) = why {
            // `new` made sure that it is there.
            self.car = find(&self.cars, file).unwrap_or(self.car);
            self.past_epochs = self.latest.epoch + 1;
            self.observer = Observer::new(&self.cars[self.car].1);
        }
        self.state = *state;
        self.latest = self.observer.begin(&self.cars[self.car].1, &self.road, state);
        self.latest.epoch += self.past_epochs;
    }

    /// The car after the last tick without a fault, or after the last jump.
    pub fn latest(&self) -> &Snapshot {
        &self.latest
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The car that drives now.
    pub fn car(&self) -> &Car {
        &self.cars[self.car].1
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// How many ticks have been played.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// `None` as long as everything is as it was. A jump puts the car back to where it was recorded, but the first
    /// divergence stays here.
    pub fn divergence(&self) -> Option<Divergence> {
        self.divergence
    }
}

fn find(cars: &[(FileHash, Car)], file: FileHash) -> Option<usize> {
    cars.iter().position(|car| car.0 == file)
}

fn usable(cars: &[(FileHash, Car)], file: FileHash) -> Result<usize, PlayError> {
    let at = find(cars, file).ok_or(PlayError::MissingCar(file))?;
    if cars[at].1.is_valid() { Ok(at) } else { Err(PlayError::UnusableCar(file)) }
}
