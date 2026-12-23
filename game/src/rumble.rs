//! Rumble from what the car does.

use input::Rumbler;
use tb_backend::Backend;
use tb_types::{CarInfo, PadId, Phase, Snapshot};

/// A strength is sent this often at most, which is with every frame at 60 Hz, also with one that comes early. So the ribs
/// of a kerb come through. It lasts longer, so that a slow frame leaves no gap, but doesn't outlive the game for long.
const EVERY_SECONDS: f64 = 0.012;
const LASTS_MS: u32 = 150;
/// What one feels when the strength is set: how strong, and for how long in seconds.
const TRIAL: (f64, f64) = (0.7, 0.25);

pub struct Rumble {
    rumbler: Rumbler,
    /// Seconds since the last one was sent.
    waited: f64,
    is_on: bool,
    /// Of all, from 0 to 1.
    strength: f64,
    /// Seconds that are left of a trial.
    trial: f64,
}

impl Rumble {
    pub fn new(car: &CarInfo) -> Rumble {
        Rumble { rumbler: Rumbler::new(car), waited: 0.0, is_on: false, strength: 1.0, trial: 0.0 }
    }

    pub fn change_car(&mut self, car: &CarInfo) {
        self.rumbler = Rumbler::new(car);
    }

    pub fn set_strength(&mut self, strength: f64) {
        self.strength = strength;
    }

    /// Shows the strength that is set, while the car waits.
    pub fn try_out(&mut self) {
        self.trial = TRIAL.1;
    }

    /// Once per frame. `pad` is the one to shake.
    pub fn feed(&mut self, backend: &mut Backend, pad: Option<PadId>, latest: &Snapshot, phase: Phase, frame_time: f64) {
        self.waited += frame_time;
        let Some(pad) = pad else { return };
        let (low, high) = if phase == Phase::Running {
            self.trial = 0.0;
            self.rumbler.strengths(latest)
        } else if self.trial > 0.0 {
            self.trial -= frame_time;
            (TRIAL.0, TRIAL.0)
        } else {
            (0.0, 0.0)
        };
        let (low, high) = (self.strength * low, self.strength * high);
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
    math::clamp(strength, 0.0, 1.0) as f32
}
