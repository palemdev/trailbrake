//! What the rev bar shows, worked out from the car's data.

use math::clamp;
use tb_types::{CarInfo, Snapshot, RPM_PER_RAD_S};

/// A driver who coasts wants no hint.
const HINT_THROTTLE: f64 = 0.3;
/// The bar goes on beyond the limiter by at least this share.
const BEYOND: f64 = 1.04;

pub(super) struct Revs {
    /// All in revolutions per minute.
    pub(super) idle: f64,
    pub(super) limit: f64,
    /// The end of the bar, a whole number of `step`s.
    pub(super) end: f64,
    /// Between two numbers on the bar.
    pub(super) step: f64,
    /// By gear from first: where to shift up. The top gear has none.
    hints: Vec<f64>,
}

impl Revs {
    pub(super) fn of(car: &CarInfo) -> Revs {
        let limit = clamp(RPM_PER_RAD_S * car.speed_limit, 100.0, 1e5);
        let mut step = 1000.0;
        while limit * BEYOND > 10.0 * step {
            step *= 2.0;
        }
        let mut hints = Vec::new();
        for speed in &car.shift_speeds {
            hints.push(*speed * RPM_PER_RAD_S);
        }
        Revs { idle: RPM_PER_RAD_S * car.idle_speed, limit, end: (limit * BEYOND / step).ceil() * step, step, hints }
    }

    /// Whether the next gear would do better now, or the limiter is near.
    pub(super) fn wants_shift(&self, car: &Snapshot) -> bool {
        if car.gear < 1 || car.next_gear != car.gear || car.is_stalled || !(car.control.throttle > HINT_THROTTLE) {
            return false;
        }
        let index = (car.gear - 1) as usize;
        index < self.hints.len() && RPM_PER_RAD_S * car.engine_speed >= self.hints[index]
    }
}
