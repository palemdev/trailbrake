//! How much sound to make per frame.

use math::{clamp, clamp_finite};

/// How much sound should wait in the queue in s, and how fast a difference is made up for.
const AHEAD: f64 = 0.045;
const CORRECTION: f64 = 0.5;
/// After a frame that took longer than this in s, more sound would only come late.
const LONGEST: f64 = 0.1;

/// Decides how many samples to push in each frame. Call it once per frame, with the time since the last one.
///
/// A device takes its samples in lumps, so the length of the queue jumps. If each frame filled it up to a mark, the
/// blocks would jump too, and with them the speed at which the sound glides from one snapshot to the next. So a frame
/// makes as much as its time asks for, and only leans towards the mark. If the queue ran dry, or nearly, it fills it up
/// at once.
pub struct Pace {
    rate: f64,
    /// Of a sample that the last frame was short of.
    rest: f64,
    /// The mean length of the queue, in samples.
    mean: f64,
    has_begun: bool,
}

impl Pace {
    /// `rate` is in samples per second.
    pub fn new(rate: u32) -> Pace {
        Pace { rate: rate.max(1) as f64, rest: 0.0, mean: 0.0, has_begun: false }
    }

    /// How many samples to push now. `queued` is what `tb_audio_queued` gives, and `elapsed` is in s.
    pub fn next(&mut self, queued: usize, elapsed: f64) -> usize {
        let elapsed = clamp_finite(elapsed, 0.0, LONGEST);
        let goal = AHEAD * self.rate;
        let queued = queued.min(1 << 24) as f64;
        if !self.has_begun || queued < 0.1 * goal {
            self.has_begun = true;
            self.rest = 0.0;
            self.mean = goal;
            return (goal - queued) as usize;
        }
        self.mean += (queued - self.mean) * clamp(elapsed / 0.25, 0.0, 1.0);
        let lean = clamp((goal - self.mean) * CORRECTION * elapsed, -0.2 * elapsed * self.rate, 0.2 * elapsed * self.rate);
        let wanted = elapsed * self.rate + lean + self.rest;
        let count = wanted.max(0.0).floor();
        self.rest = clamp(wanted - count, 0.0, 1.0);
        // A queue that is far too long only gets shorter.
        if queued > 4.0 * goal { 0 } else { count as usize }
    }
}
