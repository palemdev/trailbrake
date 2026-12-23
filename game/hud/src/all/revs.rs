//! What the rev bar shows, worked out from the car's data.

use s2_math::clamp;
use s2_powertrain::{PowertrainParams, PowertrainState};

pub(super) const RPM: f64 = 30.0 / std::f64::consts::PI;
/// The hint comes no later than this share of the limiter's speed, so that there is time to react.
const HINT_SHARE: f64 = 0.94;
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
    pub(super) fn of(params: &PowertrainParams) -> Revs {
        let limit = clamp(RPM * params.speed_limit, 100.0, 1e5);
        let mut step = 1000.0;
        while limit * BEYOND > 10.0 * step {
            step *= 2.0;
        }
        let mut hints = Vec::new();
        for gear in 1..params.gear_ratios.len() {
            hints.push(shift_speed(params, params.gear_ratios[gear - 1], params.gear_ratios[gear]) * RPM);
        }
        Revs { idle: RPM * params.idle_speed, limit, end: (limit * BEYOND / step).ceil() * step, step, hints }
    }

    /// Whether the next gear would do better now, or the limiter is near.
    pub(super) fn wants_shift(&self, state: &PowertrainState, throttle: f64) -> bool {
        if state.gear < 1 || state.next_gear != state.gear || state.is_stalled || !(throttle > HINT_THROTTLE) {
            return false;
        }
        let index = (state.gear - 1) as usize;
        index < self.hints.len() && RPM * state.engine_speed >= self.hints[index]
    }
}

/// The engine speed in rad/s from which the next gear pushes harder than this one, or a little below the limiter.
fn shift_speed(params: &PowertrainParams, ratio: f64, next: f64) -> f64 {
    let last = HINT_SHARE * params.speed_limit;
    for i in 100..200 {
        let speed = last * i as f64 / 200.0;
        let after = speed * s2_math::divide_or(next, ratio, 1.0);
        if params.torque.at(after) * next > params.torque.at(speed) * ratio {
            return speed;
        }
    }
    last
}
