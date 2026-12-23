//! The crankshaft's own torque, idle control, rev limiter, stall and starter.

use super::{PowertrainParams, PowertrainState};
use s2_math::{clamp, divide_or};

/// Fuel fades out over this many rad/s above the limit, so that the limiter doesn't chatter.
const LIMIT_BAND: f64 = 5.0;
/// Throttle that idle control adds for each rad/s below idle speed.
const IDLE_GAIN: f64 = 0.02;
/// The engine stalls below the first share of idle speed, and runs again above the second.
const STALL_SHARE: f64 = 0.4;
const RESTART_SHARE: f64 = 0.6;
/// Seconds in which the starter would bring the engine to idle speed, and the throttle that works it.
const STARTER_TIME: f64 = 0.5;
const STARTER_THROTTLE: f64 = 0.05;

/// The throttle that keeps an unloaded engine at idle speed, and more of it below that.
fn idle_throttle(params: &PowertrainParams, speed: f64, full: f64, braking: f64) -> f64 {
    let hold = divide_or(braking, full + braking, 0.0);
    clamp(hold + IDLE_GAIN * (params.idle_speed - speed), 0.0, 1.0)
}

fn starter_torque(params: &PowertrainParams, braking: f64) -> f64 {
    braking + divide_or(params.engine_inertia * params.idle_speed, STARTER_TIME, 0.0)
}

/// Torque on the crankshaft without the clutch. `asked` is the driver's throttle, and `throttle`
/// what the gearbox makes of it.
pub(super) fn torque(params: &PowertrainParams, state: &PowertrainState, throttle: f64, asked: f64) -> f64 {
    let speed = state.engine_speed;
    let braking = params.engine_braking.at(speed);
    if state.is_stalled {
        let starter = if asked > STARTER_THROTTLE { starter_torque(params, braking) } else { 0.0 };
        return starter - braking;
    }
    let full = params.torque.at(speed);
    let fuel = clamp(1.0 - (speed - params.speed_limit) / LIMIT_BAND, 0.0, 1.0);
    let open = fuel * throttle.max(idle_throttle(params, speed, full, braking));
    open * full - (1.0 - open) * braking
}

/// A stalled engine stops at 0, where its friction holds it.
pub(super) fn update_stall(params: &PowertrainParams, state: &mut PowertrainState) {
    if state.engine_speed < 0.0 {
        state.engine_speed = 0.0;
    }
    if state.is_stalled {
        state.is_stalled = !(state.engine_speed > RESTART_SHARE * params.idle_speed);
    } else {
        state.is_stalled = state.engine_speed < STALL_SHARE * params.idle_speed;
    }
}
