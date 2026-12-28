//! Who is ahead of whom.

use super::field::{Fate, Field, Runner};

impl Field {
    /// By insertion, since hardly anything changes from tick to tick, and without memory. Equal cars go by their number.
    pub(super) fn sort(&mut self) {
        for i in 1..self.order.len() {
            let mut at = i;
            while at > 0 && self.is_ahead(self.order[at], self.order[at - 1]) {
                self.order.swap(at, at - 1);
                at -= 1;
            }
        }
    }

    fn is_ahead(&self, one: usize, other: usize) -> bool {
        let (a, b) = (&self.runners[one], &self.runners[other]);
        let is_out = |runner: &Runner| matches!(runner.fate, Fate::Out | Fate::Empty | Fate::Disqualified { .. });
        let is_disqualified = |runner: &Runner| matches!(runner.fate, Fate::Disqualified { .. });
        let metres = |runner: &Runner| runner.progress.metres();
        if is_out(a) != is_out(b) {
            return is_out(b);
        }
        if is_disqualified(a) != is_disqualified(b) {
            return is_disqualified(b);
        }
        let by_progress = metres(a) > metres(b) || (metres(a) == metres(b) && one < other);
        match (a.fate, b.fate) {
            (Fate::Finished(own), Fate::Finished(its)) => {
                if own.laps != its.laps {
                    own.laps > its.laps
                } else if own.ticks_with(a.penalty) != its.ticks_with(b.penalty) {
                    own.ticks_with(a.penalty) < its.ticks_with(b.penalty)
                } else if own.ticks != its.ticks {
                    own.ticks < its.ticks
                } else {
                    own.past > its.past || (own.past == its.past && one < other)
                }
            }
            (Fate::Finished(own), _) if !is_out(b) => own.laps >= self.laps_to_come(b),
            (_, Fate::Finished(its)) if !is_out(a) => self.laps_to_come(a) > its.laps,
            _ => by_progress,
        }
    }

    /// The laps that a car will have done when it next crosses the line.
    pub(super) fn laps_to_come(&self, runner: &Runner) -> u32 {
        (runner.progress.metres() / self.length).ceil().max(0.0) as u32
    }
}
