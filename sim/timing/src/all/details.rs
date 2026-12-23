//! Sector times. The clock doesn't depend on any of it.

use crate::clock::{Clock, News, Stage};

/// So many sectors have times of their own. Laps are timed on a track with more sectors too.
pub const SPLITS: usize = 8;

/// The times of a lap's sectors, from the first one on, as far as they were completed and `SPLITS` goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splits {
    ticks: [u64; SPLITS],
    count: usize,
}

impl Splits {
    pub const NONE: Splits = Splits { ticks: [0; SPLITS], count: 0 };

    /// Of the first `SPLITS` times.
    pub fn of(times: &[u64]) -> Splits {
        let mut splits = Splits::NONE;
        for &ticks in times.iter().take(SPLITS) {
            splits.push(ticks);
        }
        splits
    }

    /// In ticks. On a track of at most `SPLITS` sectors, those of a completed lap add up to its time.
    pub fn as_slice(&self) -> &[u64] {
        &self.ticks[..self.count.min(SPLITS)]
    }

    fn push(&mut self, ticks: u64) {
        self.ticks[self.count] = ticks;
        self.count += 1;
    }
}

/// More than `LapTimes` says, for the display and for laps that are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Details {
    /// The car is on a lap that gets a time if it goes on properly, valid or not. After a cut across the infield, or
    /// back over the line, it is false until the next lap.
    pub is_whole: bool,
    /// Of the lap that the car is on. Empty if the lap isn't whole.
    pub current: Splits,
    /// Of `LapTimes::last`.
    pub last: Splits,
    /// How many laps got a time so far. It tells two laps apart that have the same one.
    pub laps: u64,
}

impl Details {
    pub const NONE: Details =
        Details { is_whole: false, current: Splits::NONE, last: Splits::NONE, laps: 0 };
}

#[derive(Clone, Debug)]
pub struct Record {
    now: Details,
    /// When the last sector that was completed ended, in ticks from the line.
    split_at: u64,
}

impl Record {
    pub fn new() -> Record {
        Record { now: Details::NONE, split_at: 0 }
    }

    /// Call it after each call of `Clock::after`, with its news.
    pub fn after(&mut self, clock: &Clock, news: News) {
        if let News::Completed { lap, .. } = news {
            self.split(clock.course().starts().len() + 1, lap.ticks);
            self.now.last = self.now.current;
            self.now.laps += 1;
        }
        let Stage::Timed(running) = clock.stage() else {
            self.begin(false);
            return;
        };
        if news != News::Nothing || !running.is_whole {
            self.begin(running.is_whole);
        }
        if running.is_whole {
            self.split(running.sector, clock.tick() - running.start);
        }
    }

    fn begin(&mut self, is_whole: bool) {
        self.now.is_whole = is_whole;
        self.now.current = Splits::NONE;
        self.split_at = 0;
    }

    /// The car has completed the first `count` sectors.
    fn split(&mut self, count: usize, ticks: u64) {
        while self.now.current.count < count.min(SPLITS) {
            self.now.current.push(ticks - self.split_at);
            self.split_at = ticks;
        }
    }

    pub fn details(&self) -> Details {
        self.now
    }
}
