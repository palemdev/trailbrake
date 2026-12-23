//! Lap times. They are whole ticks, which are milliseconds.

use math::Vec3;

/// What doesn't change about a track, for timing and for the session.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackInfo {
    /// Of the centreline once round, in m.
    pub length: f64,
    /// Where the second sector and the later ones begin, as distances from the start line in m that increase. The first
    /// begins at the start line, so there is one more sector than numbers here.
    pub sector_starts: Vec<f64>,
    /// Where a car begins, on the ground a little before the start line, in the world.
    pub start: Vec3,
    /// The way it faces there, as seen from above. It needn't have length 1.
    pub start_facing: Vec3,
}

/// What the car is doing for the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lap {
    /// It hasn't moved since the start, a reset or a recovery, or the road has no centreline.
    None,
    /// On its way to the start line.
    Out,
    Timed {
        /// Since the car crossed the start line.
        ticks: u64,
        /// From 0.
        sector: u32,
        /// False once the lap can't count any more. The clock goes on.
        is_valid: bool,
    },
}

/// What the display shows of the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LapTimes {
    pub lap: Lap,
    pub last: Option<LapTime>,
    /// In ticks: the quickest valid lap so far.
    pub best: Option<u64>,
}

/// A lap that was completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LapTime {
    pub ticks: u64,
    pub is_valid: bool,
}
