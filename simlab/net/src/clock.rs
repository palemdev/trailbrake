//! The clock of a player's game. It runs ahead of the server's, just so far that inputs come before their turn.

use crate::wire::BLOCK;

/// How early a block should come at the least, so that the next packet may bring it as well.
const EARLY: f64 = BLOCK as f64 + 2.0;
/// How much faster or slower the clock runs to get there, and above how many ticks it jumps.
const SLEW: f64 = 0.01;
const JUMP: f64 = 40.0;
/// Of the news that count for the clock, one in so many may come too late.
const GIVEN_UP: usize = 10;
/// News by which the clock goes, which is about two seconds.
const REMEMBERS: usize = 64;
/// Blocks for which it knows how the clock was.
const BLOCKS: usize = 256;

pub struct Clock {
    /// Ticks that are due.
    ahead: f64,
    rate: f64,
    /// How much the clock has been moved so far, how much it had been when each block was sent, and the last margins,
    /// each with that amount.
    moved: f64,
    moved_at: Vec<f64>,
    margins: Vec<(f64, f64)>,
}

impl Clock {
    /// `drift` is how much faster this computer's clock runs than the server's.
    pub fn new(drift: f64) -> Clock {
        Clock { ahead: 0.0, rate: 1.0 + drift, moved: 0.0, moved_at: vec![0.0; BLOCKS], margins: Vec::new() }
    }

    /// A millisecond.
    pub fn pass(&mut self) {
        self.ahead += self.rate;
        let mut margins: Vec<f64> = self.margins.iter().map(|(margin, moved)| margin - moved + self.moved).collect();
        margins.sort_by(f64::total_cmp);
        // A few that came much later than the rest are given up. To wait for those would show all others further off.
        let Some(least) = margins.get(margins.len() / GIVEN_UP) else { return };
        let missing = EARLY - least.trunc();
        let change = if missing > JUMP {
            missing
        } else if missing > 0.0 {
            SLEW
        } else if missing < -4.0 {
            -SLEW
        } else {
            0.0
        };
        self.moved += change;
        self.ahead += change;
    }

    /// Whether another tick is due now. Each is told once.
    pub fn is_due(&mut self) -> bool {
        let is_due = self.ahead >= 1.0;
        self.ahead -= is_due as u8 as f64;
        is_due
    }

    /// The block that begins with this tick goes out.
    pub fn sent(&mut self, first: u64) {
        // After a jump, the first blocks are as late as they were before it, and only the last is on time.
        self.moved_at[first as usize / BLOCK % BLOCKS] = self.moved - self.ahead.floor();
    }

    /// The server says how early that block came.
    pub fn heard(&mut self, margin: i64, first: u64) {
        if self.margins.len() == REMEMBERS {
            self.margins.remove(0);
        }
        self.margins.push((margin as f64, self.moved_at[first as usize / BLOCK % BLOCKS]));
    }
}
