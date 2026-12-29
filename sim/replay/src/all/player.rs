//! Drives a recording again.

use sim::{Car, Observer, State};
use tb_types::{ControlInput, Fault, Road, Snapshot, Weather};

use super::format::{Cursor, Entry};
use super::inputs::{Change, Inputs};
use super::{FileHash, Jump, Recording, TrackFile};

/// Why a recording can't be played on this road.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// The recording was made on another track, or on another version of its file.
    OtherTrack { recorded: TrackFile, given: FileHash },
    OtherWeather { recorded: Weather, given: Weather },
}

impl std::fmt::Display for PlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (recorded, given) = match self {
            PlayError::OtherTrack { recorded, given } => (recorded, given),
            PlayError::OtherWeather { recorded, given } => {
                return write!(f, "the recording was made in the {}, and this road is as in the {}", recorded.name(), given.name());
            }
        };
        if recorded.hash == FileHash::NO_FILE {
            write!(f, "the recording was made on the flat plane")?;
        } else {
            write!(f, "the recording was made on the track `{}` with hash {:016x}", recorded.name, recorded.hash.0)?;
        }
        if *given == FileHash::NO_FILE {
            write!(f, ", and this is the flat plane")
        } else {
            write!(f, ", and this track has hash {:016x}", given.0)
        }
    }
}

/// What `Player::advance` did.
#[derive(Clone, Debug, PartialEq)]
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
    /// The one that drives now.
    car: Car,
    road: R,
    cursor: Cursor,
    inputs: Inputs,
    /// Ticks as expected that are still to be done before the next entry.
    same: u32,
    state: State,
    observer: Observer,
    latest: Snapshot,
    ticks: u64,
    /// The tick of the last hash that was right.
    same_at: u64,
    divergence: Option<Divergence>,
}

impl<R: Road> Player<R> {
    /// `track` is the hash of the file that the road came from, or `FileHash::NO_FILE`. The road has to have the weather of
    /// the recording's header already. The cars are in the recording.
    pub fn new(recording: Recording, track: FileHash, road: R) -> Result<Player<R>, PlayError> {
        let recorded = &recording.header().track;
        if recorded.hash != track {
            return Err(PlayError::OtherTrack { recorded: recorded.clone(), given: track });
        }
        let (recorded, given) = (recording.header().weather, road.weather());
        if recorded != given {
            return Err(PlayError::OtherWeather { recorded, given });
        }
        let car = recording.car.clone();
        let state = *recording.first();
        let mut observer = Observer::new(&car);
        let latest = observer.begin(&car, &road, &state);
        let cursor = recording.start;
        Ok(Player {
            recording,
            car,
            road,
            cursor,
            inputs: Inputs::new(),
            same: 0,
            state,
            observer,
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
                    self.jump(&why, &state);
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
        let feedback = sim::step(&self.car, &self.road, &mut self.state, input)?;
        self.latest = self.observer.after(&self.car, &self.road, &self.state, input, &feedback);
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

    fn jump(&mut self, why: &Jump, state: &State) {
        if let Jump::Reload(file) = why {
            // `Recording::open` made sure that it can be read.
            if let Ok(car) = file.car() {
                self.car = car.for_weather(self.recording.header().weather);
            }
            self.observer.change_car(&self.car);
        }
        self.state = *state;
        self.latest = self.observer.begin(&self.car, &self.road, state);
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
        &self.car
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
