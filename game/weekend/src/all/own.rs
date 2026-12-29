//! The player's laps in practice or in qualifying.

use session::{Jump, Note};

pub(super) struct Own {
    /// So many count.
    most: usize,
    /// The new drive has begun. The session may still have told of the one before.
    is_there: bool,
    /// How many laps have. Each is used up from then on, however it ends.
    pub(super) begun: usize,
    /// One that counts is being driven.
    pub(super) is_on_a_lap: bool,
    /// In ticks: the quickest valid lap.
    pub(super) best: Option<u64>,
    /// Seconds since the first lap began.
    pub(super) passed: f64,
    /// Seconds since the last one ended.
    pub(super) since_end: f64,
}

impl Own {
    pub(super) fn new(most: usize) -> Own {
        Own { most, is_there: false, begun: 0, is_on_a_lap: false, best: None, passed: 0.0, since_end: 0.0 }
    }

    /// Another drive for the same table.
    pub(super) fn go_out_again(&mut self) {
        (self.is_there, self.is_on_a_lap) = (false, false);
    }

    pub(super) fn hear(&mut self, note: &Note) {
        if *note == Note::Jump(Jump::Start) {
            self.is_there = true;
        }
        if !self.is_there {
            return;
        }
        match note {
            Note::Jump(_) => self.is_on_a_lap = false,
            // This also ends a lap that got no time.
            Note::Begun => {
                self.is_on_a_lap = self.begun < self.most;
                self.begun += usize::from(self.is_on_a_lap);
            }
            Note::Lap(lap) if self.is_on_a_lap => {
                self.is_on_a_lap = false;
                if lap.is_valid {
                    self.best = Some(self.best.map_or(lap.ticks, |best| best.min(lap.ticks)));
                }
            }
            _ => {}
        }
    }

    pub(super) fn pass(&mut self, seconds: f64) {
        if self.begun > 0 {
            self.passed += seconds;
        }
        if self.begun == self.most && !self.is_on_a_lap {
            self.since_end += seconds;
        }
    }
}
