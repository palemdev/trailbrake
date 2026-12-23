//! The laps of one car on this track that count.

use std::sync::Arc;
use timing::{Pace, Splits};
use trace::Path;

/// A valid lap from line to line.
#[derive(Debug)]
pub(super) struct Kept {
    pub(super) ticks: u64,
    pub(super) splits: Splits,
    /// Its times are those of the drive that it was cut out of.
    pub(super) path: Path,
    pub(super) pace: Pace,
}

/// What a lap goes against.
#[derive(Clone, Debug, Default)]
pub(super) struct Table {
    pub(super) best: Option<Arc<Kept>>,
    /// The least time in each sector, over all valid laps.
    pub(super) sectors: Vec<u64>,
}

impl Table {
    /// Of two laps with the same time, the first one stays the best.
    pub(super) fn add(&mut self, lap: Kept) {
        for (i, &ticks) in lap.splits.as_slice().iter().enumerate() {
            match self.sectors.get_mut(i) {
                Some(best) => *best = ticks.min(*best),
                None => self.sectors.push(ticks),
            }
        }
        if self.best.as_ref().is_none_or(|best| lap.ticks < best.ticks) {
            self.best = Some(Arc::new(lap));
        }
    }
}
