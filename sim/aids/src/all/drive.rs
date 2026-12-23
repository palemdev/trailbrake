//! Traction control: how far the throttle may open before the driven wheels spin.

use super::reference::{slip_of, GroundSpeed};
use super::{target, turning_share, AidsParams, AidsState, Build, Sensors};
use math::clamp;
use tb_types::Aids;

/// The wheels may always turn faster than the road by this in m/s, or the car would dig itself in.
const LEAST_SPEED: f64 = 0.7;
/// Throttle by slip, in 1/s, and by how fast that changes.
const BY_SLIP: f64 = 25.0;
const BY_CHANGE: f64 = 5.0;
/// The tail comes out when the car slides to the outside, by this angle in rad, and the wheels get this share of their slip
/// then. One slip for every ground would be too much on a damp road, or too little on a dry one.
const TAIL_OUT: f64 = 0.07;
const LEAST_TAIL: f64 = 0.3;
const OPENS: f64 = 5.0;
const CLOSES: f64 = 40.0;

pub(super) fn advance(
    params: &AidsParams,
    build: &Build,
    state: &mut AidsState,
    settings: Aids,
    sensors: &Sensors,
    ground: &GroundSpeed,
    dt: f64,
) -> f64 {
    let way = if sensors.gear < 0 { -1.0 } else { 1.0 };
    let left = way * slip_of(sensors.wheel_spin[2] * build.radius[1], ground.wheels[2]);
    let right = way * slip_of(sensors.wheel_spin[3] * build.radius[1], ground.wheels[3]);
    let slip = left.max(right);
    let change = (slip - state.drive_slip) / dt;
    state.drive_slip = slip;
    if !settings.has_traction_control || !(sensors.throttle > 0.0) || sensors.gear == 0 {
        return 1.0;
    }
    let least = LEAST_SPEED + 3.0 * state.looseness;
    // The body points further into the turn than it goes.
    let slides = -state.left * math::sign(sensors.yaw_rate) / state.forward.abs().max(5.0);
    let goal = clamp(1.0 - slides / TAIL_OUT, LEAST_TAIL, 1.0)
        * target(&params.traction_control, (1.45 * turning_share(state)).min(1.0))
        .max(least / state.forward.abs().max(2.0));
    let rate = clamp(BY_SLIP * (goal - slip) - BY_CHANGE * change * clamp(2.5 * slip / goal - 1.5, 0.0, 1.0), -CLOSES, OPENS);
    let before = state.caps.throttle.min(if rate < 0.0 { sensors.throttle } else { 1.0 });
    let rate = if sensors.is_shifting { rate.min(0.0) } else { rate };
    clamp(before + rate * dt, 0.0, 1.0)
}
