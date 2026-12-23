//! Runs the car on a thread of its own, in real time. STUB: signatures are fixed.

use play::{Phase, RawInput, Snapshot};
use s2_sim::{Car, Plane};

/// What the thread saw of its own timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub steps: u64,
    /// Ticks that were given up because the thread fell too far behind.
    pub dropped: u64,
    pub faults: u64,
    pub longest_step_us: u64,
}

/// What `Session::read` gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The two latest snapshots.
    pub previous: Snapshot,
    pub latest: Snapshot,
    /// Where between them the picture should be now, from 0 to 1. It is 1 across two epochs.
    pub share: f64,
    pub phase: Phase,
}

pub struct Session {
    reading: Reading,
}

impl Session {
    /// `None` if the car isn't valid.
    pub fn start(_car: Car, _surface: Plane) -> Option<Session> {
        None
    }

    /// What the driver does from now on.
    pub fn drive(&self, _input: &RawInput) {}

    pub fn reset(&self) {}

    pub fn set_paused(&self, _is_paused: bool) {}

    pub fn read(&self) -> Reading {
        self.reading
    }

    /// Stops the thread and waits for it.
    pub fn stop(self) -> Timing {
        Timing { steps: 0, dropped: 0, faults: 0, longest_step_us: 0 }
    }
}
