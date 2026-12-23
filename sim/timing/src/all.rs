//! The clock for laps and sectors. STUB: signatures are fixed.

use tb_types::{Lap, LapTimes, Snapshot, TrackInfo};

/// Goes by the ticks and places of snapshots alone, so a replay gives the same times.
#[derive(Clone, Debug)]
pub struct Timer {
    times: LapTimes,
}

impl Timer {
    pub fn new(_track: &TrackInfo) -> Timer {
        Timer { times: LapTimes { lap: Lap::None, last: None, best: None } }
    }

    /// Call it for each tick, in order.
    pub fn after(&mut self, _snapshot: &Snapshot) -> LapTimes {
        self.times
    }
}
