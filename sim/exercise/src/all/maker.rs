//! From a drive to an exercise: the driver says once where the piece begins, and once where it ends.

use tb_types::Snapshot;

use super::run::{Mark, Reason, Run};

/// So many ticks before the start the car has to have been in one piece and on the track. No lead-in is longer.
pub const LEAD: u64 = 2600;
/// A second press so soon in ticks is a slip of the thumb.
const SLIP: u64 = 1000;
/// In m along the track.
const SHORTEST: f64 = 20.0;
/// A start is forgotten after so many ticks, which are 90 s, and after this share of the track.
const MOST_TICKS: u64 = 90_000;
const MOST_ROUND: f64 = 0.75;

/// Why the piece can't begin or end here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The road has no laps, or the car isn't anywhere along it.
    NoTrack,
    /// The car was put somewhere within the time of the lead-in, or has only just begun to drive.
    JustPut,
    /// It was off the track within that time.
    WasOff,
    /// The end has to be 20 m from the start. The start stays.
    TooClose,
}

/// Why the start doesn't count any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forgotten {
    TooLong,
    TooFar,
    /// The driver has other aids now, or another way of shifting.
    Changed,
    /// The car was put somewhere else.
    Put,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// The piece begins here.
    Started,
    /// It ends here, and there is no start any more.
    Made(Made),
    Refused(Refusal),
    Ignored,
}

/// A piece of a track, and the first drive through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Made {
    /// Of the track once round, in m.
    pub(super) length: f64,
    /// From the start to the end point along the track, in m.
    pub(super) end: f64,
    pub(super) first: Mark,
    /// The first thing that was wrong with that drive.
    pub(super) wrong: Option<Reason>,
}

impl Made {
    pub fn end(&self) -> f64 {
        self.end
    }
}

#[derive(Clone, Copy, Debug)]
struct Start {
    run: Run,
    wrong: Option<Reason>,
}

#[derive(Clone, Copy, Debug)]
pub struct Maker {
    length: f64,
    /// Ticks since the car was put somewhere, and since it was off the track.
    since_put: u64,
    since_off: u64,
    start: Option<Start>,
}

impl Maker {
    /// On a track of this length in m, or `None` if that is no length.
    pub fn new(length: f64) -> Option<Maker> {
        if length > 0.0 && length.is_finite() {
            Some(Maker { length, since_put: 0, since_off: 0, start: None })
        } else {
            None
        }
    }

    /// The car stands somewhere else. It says whether there was a start.
    pub fn put(&mut self) -> Option<Forgotten> {
        self.since_put = 0;
        self.since_off = 0;
        self.start.take().map(|_| Forgotten::Put)
    }

    /// The driving aids or how the car shifts have changed. A first drive with others couldn't be compared.
    pub fn change(&mut self) -> Option<Forgotten> {
        self.start.take().map(|_| Forgotten::Changed)
    }

    /// Call it for each tick. It says so if the start is forgotten.
    pub fn after(&mut self, seen: &Snapshot) -> Option<Forgotten> {
        self.since_put += 1;
        self.since_off = if timing::is_off(seen) { 0 } else { self.since_off + 1 };
        let start = self.start.as_mut()?;
        let wrong = start.run.after(seen);
        start.wrong = start.wrong.or(wrong);
        let forgotten = if start.run.ticks >= MOST_TICKS {
            Forgotten::TooLong
        } else if start.run.furthest >= MOST_ROUND * self.length {
            Forgotten::TooFar
        } else {
            return None;
        };
        self.start = None;
        Some(forgotten)
    }

    /// The driver presses the button. `seen` is the car now, which `after` has been told.
    pub fn press(&mut self, seen: &Snapshot) -> Press {
        let Some(Start { run, wrong }) = &self.start else { return self.begin(seen) };
        if run.ticks < SLIP {
            return Press::Ignored;
        }
        if run.furthest < SHORTEST {
            return Press::Refused(Refusal::TooClose);
        }
        // The furthest place, so that the first drive has its time by the rule of all others.
        let made = Made { length: self.length, end: run.furthest, first: run.mark, wrong: *wrong };
        self.start = None;
        Press::Made(made)
    }

    fn begin(&mut self, seen: &Snapshot) -> Press {
        let Some(place) = &seen.place else { return Press::Refused(Refusal::NoTrack) };
        if self.since_put < LEAD {
            return Press::Refused(Refusal::JustPut);
        }
        if self.since_off < LEAD {
            return Press::Refused(Refusal::WasOff);
        }
        self.start = Some(Start { run: Run::new(self.length, place.distance, seen), wrong: None });
        Press::Started
    }

    /// How long ago the start was, or `None` without one.
    pub fn ticks(&self) -> Option<u64> {
        self.start.as_ref().map(|start| start.run.ticks)
    }

    /// How far the car has come from the start in m, or `None` without a start.
    pub fn progress(&self) -> Option<f64> {
        self.start.as_ref().map(|start| start.run.progress)
    }
}
