//! How far a car has come, and which laps count.
//!
//! The line and the start of each further sector are gates. The first gate is the line when the race begins, and after
//! the last gate of a lap comes the line again. A car goes through a gate if it drives forward over it. A place that
//! jumps, since the car cut across to another stretch, goes through none.

use tb_types::TrackInfo;

/// The most in m that a car's place moves in a tick by driving, as in `timing`. More is a jump.
const REACH: f64 = 5.0;

/// Where the gates are.
#[derive(Clone, Debug)]
pub(super) struct Gates {
    pub(super) length: f64,
    /// Of each sector in m from the line, so the first is 0.
    starts: Vec<f64>,
}

impl Gates {
    pub(super) fn new(track: &TrackInfo) -> Gates {
        let mut starts = vec![0.0];
        for &start in &track.sector_starts {
            if start > starts[starts.len() - 1] && start < track.length {
                starts.push(start);
            }
        }
        Gates { length: track.length, starts }
    }

    /// In m from the line at the start of the race.
    fn at(&self, gate: u32) -> f64 {
        let count = self.starts.len();
        (gate as usize / count) as f64 * self.length + self.starts[gate as usize % count]
    }

    /// The shortest way from one place along the track to another in m, positive forward.
    pub(super) fn between(&self, from: f64, to: f64) -> f64 {
        let away = to - from;
        away - (away / self.length).round() * self.length
    }
}

/// Of one car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// Since the line at the start of the race in m, by where the car is on the track.
    at: f64,
    /// The gate that comes next.
    gate: u32,
    /// Where `gate` is, in m.
    gate_at: f64,
    /// How often the car has gone through the line, the first time included.
    crossings: u32,
}

/// What a car did in a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crossing {
    /// Since it drove over the line in m.
    pub(super) past: f64,
}

impl Progress {
    /// On the grid, where `at` is below 0.
    pub(super) fn new(at: f64) -> Progress {
        Progress { at, gate: 0, gate_at: 0.0, crossings: 0 }
    }

    /// In m since the line at the start of the race, below 0 on the grid. It goes by the laps that count, and stops at a
    /// sector's start that the car has missed.
    pub fn metres(&self) -> f64 {
        self.at.min(self.gate_at)
    }

    /// How many laps the car has done.
    pub fn laps(&self) -> u32 {
        self.crossings.saturating_sub(1)
    }

    /// The car is now at this distance along the track. It tells if it drove over the line, whether or not the lap counts.
    pub(super) fn go_to(&mut self, distance: f64, gates: &Gates) -> Option<Crossing> {
        let before = self.at;
        // The nearest place to the last one. By whole laps, so that nothing drifts.
        let after = distance + ((before - distance) / gates.length).round() * gates.length;
        self.at = after;
        if !(after > before) || after - before > REACH.min(0.25 * gates.length) {
            return None;
        }
        let line = (after / gates.length).floor() * gates.length;
        let crossing = if line > before { Some(Crossing { past: after - line }) } else { None };
        // Short sectors may both begin in this stretch. Each time round goes through one, so it ends.
        loop {
            // Who missed the gate comes to it a lap later or more, and then has done only the laps up to here.
            let extra = ((self.at - self.gate_at) / gates.length).floor() * gates.length;
            if extra < 0.0 || !(self.gate_at + extra > self.at - (after - before)) {
                return crossing;
            }
            self.at -= extra;
            if self.gate as usize % gates.starts.len() == 0 {
                self.crossings += 1;
            }
            self.gate += 1;
            self.gate_at = gates.at(self.gate);
        }
    }

    /// The car is put to a place that is no further than it was.
    pub(super) fn put(&mut self, at: f64) {
        self.at = at;
    }

    /// The next gate in m since the line at the start of the race.
    pub(super) fn gate_at(&self) -> f64 {
        self.gate_at
    }

    pub(super) fn words(&self) -> [u64; 4] {
        [self.at.to_bits(), self.gate as u64, self.gate_at.to_bits(), self.crossings as u64]
    }
}
