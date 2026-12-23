//! Rumble from what the car does.

use play::{Phase, Snapshot};
use tb_backend::{Backend, PadId};

/// A strength is sent this often, and lasts a little longer, so that it neither has gaps nor outlives the game.
const EVERY_SECONDS: f64 = 0.05;
const LASTS_MS: u32 = 150;

/// STAND-IN for `input::rumble`, which has the same signature. Once that exists, delete this and call it below.
fn strengths(_snapshot: &Snapshot) -> (f64, f64) {
    (0.0, 0.0)
}

pub struct Rumble {
    /// Seconds since the last one was sent.
    waited: f64,
    is_on: bool,
}

impl Rumble {
    pub fn new() -> Rumble {
        Rumble { waited: 0.0, is_on: false }
    }

    /// Once per frame.
    pub fn feed(&mut self, backend: &mut Backend, pad: Option<PadId>, latest: &Snapshot, phase: Phase, frame_time: f64) {
        self.waited += frame_time;
        let Some(pad) = pad else { return };
        let (low, high) = if phase == Phase::Running { strengths(latest) } else { (0.0, 0.0) };
        let is_on = low > 0.0 || high > 0.0;
        // Silence is sent once, and at once.
        if if is_on { self.waited < EVERY_SECONDS } else { !self.is_on } {
            return;
        }
        // Not every pad can rumble, and this one may have just been unplugged. Neither matters.
        let _ = backend.rumble(pad, narrowed(low), narrowed(high), LASTS_MS);
        self.waited = 0.0;
        self.is_on = is_on;
    }
}

fn narrowed(strength: f64) -> f32 {
    s2_math::clamp(strength, 0.0, 1.0) as f32
}
