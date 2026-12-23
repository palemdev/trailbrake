//! Keeps samples while a car drives.

use tb_types::{Lap, Snapshot};

use super::sample::{Channel, Sample};

/// The latest samples of one car. When it is full, a new sample takes the place of the oldest one.
#[derive(Clone, Debug)]
pub struct Recorder {
    /// In ticks.
    every: u64,
    most: usize,
    samples: Vec<Sample>,
    /// Where the next one goes, once there are `most`.
    next: usize,
    lap: u32,
    last_ticks: Option<u64>,
}

impl Recorder {
    /// Takes every `every`th tick, and keeps the last `most` of them. Each takes about 400 bytes, which it only takes up
    /// once there are so many. Both are at least 1.
    pub fn new(every: u64, most: usize) -> Recorder {
        Recorder { every: every.max(1), most: most.max(1), samples: Vec::new(), next: 0, lap: 0, last_ticks: None }
    }

    /// Call it once for each tick, with the clock after it.
    pub fn record(&mut self, snapshot: &Snapshot, lap: Lap) {
        // The clock begins again with each lap.
        let ticks = match lap {
            Lap::Timed { ticks, .. } => Some(ticks),
            _ => None,
        };
        let is_new = match (self.last_ticks, ticks) {
            (Some(before), Some(now)) => now < before,
            (None, Some(_)) => true,
            _ => false,
        };
        if is_new {
            self.lap += 1;
        }
        self.last_ticks = ticks;
        if snapshot.tick % self.every != 0 {
            return;
        }
        let number = if ticks.is_some() { self.lap } else { 0 };
        let sample = Sample::of(snapshot, lap, number);
        if self.samples.len() < self.most {
            self.samples.push(sample);
        } else {
            self.samples[self.next] = sample;
            self.next = (self.next + 1) % self.most;
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// From the oldest to the newest.
    pub fn all(&self) -> Vec<Sample> {
        let mut all = Vec::with_capacity(self.samples.len());
        for i in 0..self.samples.len() {
            all.push(self.samples[(self.next + i) % self.samples.len()]);
        }
        all
    }

    /// Those of one lap, by its number from 1 on. 0 is all that belongs to none.
    pub fn lap(&self, number: u32) -> Vec<Sample> {
        let mut lap = Vec::new();
        for sample in self.all() {
            if sample.get(Channel::Lap) == number as f64 {
                lap.push(sample);
            }
        }
        lap
    }
}
