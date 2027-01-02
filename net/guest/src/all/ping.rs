//! How long a packet takes to the server and back, worked out from what both send anyway.
//!
//! The server says in its news which block of inputs it means, and how many ticks before its turn that came. So it says when
//! the block was there, by its own clock, and the news say when they left, by the same one. What is left of the time between
//! sending the block and hearing of it was spent on the way. It is right to 2 ms or so, since ticks are whole.

use wire::{Margin, BLOCK};

/// Blocks for which it knows when they were sent, which is about four seconds.
const BLOCKS: usize = 256;
/// The latest times there and back that count, which is about two seconds.
const REMEMBERS: usize = 64;
/// It has a new answer after so many of them, which is about a second, so that one can read it. The first ones count at once.
const HOLDS: usize = 32;
const FIRST: usize = 8;
/// A good server keeps no block for longer than this until it tells of it, in ticks.
const MOST_KEPT: i128 = 1000;
/// For so long an answer holds without another time, in microseconds. The server may still be heard, and hear nothing itself.
const GETS_OLD: u64 = 2_000_000;

pub(super) struct Ping {
    /// The first tick of each block, and when it was sent, in microseconds.
    sent: [Option<(u64, u64)>; BLOCKS],
    /// In microseconds, the oldest first.
    trips: Vec<u64>,
    count: usize,
    /// When the last of them came.
    heard_at: u64,
    /// In ms.
    answer: Option<u32>,
}

impl Ping {
    pub(super) fn new() -> Ping {
        Ping { sent: [None; BLOCKS], trips: Vec::with_capacity(REMEMBERS), count: 0, heard_at: 0, answer: None }
    }

    /// The block that begins with this tick goes out.
    pub(super) fn sent(&mut self, first: u64, now: u64) {
        self.sent[(first / BLOCK as u64) as usize % BLOCKS] = Some((first, now));
    }

    /// News of this tick have come. Their numbers can be anything.
    pub(super) fn heard(&mut self, margin: Margin, tick: u64, now: u64) {
        let Some((first, at)) = self.sent[(margin.first / BLOCK as u64) as usize % BLOCKS] else { return };
        let came = margin.first as i128 - margin.ticks as i128;
        let kept = tick as i128 - came;
        if first != margin.first || !(0..=MOST_KEPT).contains(&kept) {
            return;
        }
        if self.trips.len() == REMEMBERS {
            self.trips.remove(0);
        }
        self.trips.push(now.saturating_sub(at).saturating_sub(1000 * kept as u64));
        self.count += 1;
        self.heard_at = now;
        if self.count <= FIRST || self.count % HOLDS == 0 {
            // The one in the middle, so that a single late packet changes nothing.
            let mut sorted = self.trips.clone();
            sorted.sort();
            self.answer = Some(((sorted[sorted.len() / 2] + 500) / 1000).min(u32::MAX as u64) as u32);
        }
    }

    pub(super) fn answer(&self, now: u64) -> Option<u32> {
        self.answer.filter(|_| now.saturating_sub(self.heard_at) < GETS_OLD)
    }
}
