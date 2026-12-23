//! The ribs of a kerb. They lie evenly along its middle and not along the centreline, since the inside of a hairpin is
//! much shorter than that.

use super::line::{Cubic, Line, SIGNS};
use super::range::Range;

/// About how long a part of the kerb is that has one cubic, in m along the centreline.
const PART: f64 = 2.0;

#[derive(Clone, Debug)]
pub(super) struct Ribs {
    /// From valley to top in m.
    pub height: f64,
    /// From top to top along the kerb's middle in m, as seen from above.
    pub pitch: f64,
    /// How many ribs there are up to a place, a whole number at the kerb's end. All parts are `part` m long.
    counts: Vec<Cubic>,
    part: f64,
}

impl Ribs {
    /// As many as come nearest to the pitch, but at least one. `offset` is from the asphalt's edge to the kerb's middle.
    pub fn new(line: &Line, range: &Range, side: usize, offset: f64, height: f64, pitch: f64) -> Ribs {
        let parts = (range.reach / PART).ceil().max(1.0) as usize;
        let part = range.reach / parts as f64;
        // How far the middle gets for each metre of the centreline.
        let pace = |past: f64| {
            let at = line.frame_at(range.from + past);
            let across = SIGNS[side] * (line.pieces[at.segment].width[side].value(at.past) + offset) * at.level;
            at.pace_at(across).max(0.05)
        };
        let mut paces = Vec::with_capacity(parts + 1);
        let mut lengths = vec![0.0];
        for i in 0..parts + 1 {
            paces.push(pace(i as f64 * part));
        }
        for i in 0..parts {
            // Simpson's rule.
            let middle = pace((i as f64 + 0.5) * part);
            lengths.push(lengths[i] + (paces[i] + 4.0 * middle + paces[i + 1]) * part / 6.0);
        }
        let count = (lengths[parts] / pitch).round().max(1.0);
        let share = count / lengths[parts];
        let mut counts = Vec::with_capacity(parts);
        for i in 0..parts {
            let end = if i + 1 == parts { count } else { lengths[i + 1] * share };
            counts.push(Cubic::between((lengths[i] * share, paces[i] * share), (end, paces[i + 1] * share), part));
        }
        Ribs { height, pitch: lengths[parts] / count, counts, part }
    }

    /// How many ribs there are up to so far past the kerb's start, and how many there are in a metre of the centreline.
    #[inline]
    pub fn count(&self, past: f64) -> (f64, f64) {
        let part = ((past / self.part) as usize).min(self.counts.len() - 1);
        let along = past - part as f64 * self.part;
        (self.counts[part].value(along), self.counts[part].slope(along))
    }

    /// How far past the kerb's start so many ribs are. This is only for the picture, since it takes a while.
    pub fn past(&self, count: f64) -> f64 {
        let (mut low, mut high) = (0.0, self.part * self.counts.len() as f64);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if self.count(middle).0 < count { low = middle } else { high = middle }
        }
        0.5 * (low + high)
    }
}
