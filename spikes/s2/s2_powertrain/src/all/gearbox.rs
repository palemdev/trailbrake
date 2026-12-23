//! Which gear is in, and what the automatic clutch and throttle do about it.

use super::{PowertrainParams, PowertrainState};
use s2_math::clamp;

/// The clutch starts to bite at this multiple of idle speed, so an idling engine never creeps.
const BITE_SHARE: f64 = 1.1;
/// Shares of the range from idle to the limit over which the clutch closes. By the engine's speed,
/// the throttle widens it, which lets the engine rev for a launch.
const ENGINE_SPAN: f64 = 0.06;
const LAUNCH_SPAN: f64 = 0.44;
const GEARBOX_SPAN: f64 = 0.06;
/// Throttle for each rad/s that the engine is too slow for the next gear.
const BLIP_GAIN: f64 = 0.05;
/// A downshift is refused if it would take the engine beyond this multiple of its limit.
const OVERREV_SHARE: f64 = 1.02;
/// Reverse is refused while the rear wheels roll forward faster than this, in rad/s.
const REVERSE_BELOW: f64 = 10.0;

/// Engine speed divided by the speed of the differential's cage: 0 in neutral, negative in reverse.
pub(super) fn ratio(params: &PowertrainParams, gear: i32) -> f64 {
    if gear < 0 {
        return -params.reverse_ratio * params.final_ratio;
    }
    let index = gear as usize;
    if index == 0 || index > params.gear_ratios.len() {
        return 0.0;
    }
    params.gear_ratios[index - 1] * params.final_ratio
}

/// Of the differential's cage.
fn cage_speed(state: &PowertrainState) -> f64 {
    0.5 * (state.wheel_spin[2] + state.wheel_spin[3])
}

fn is_shifting(state: &PowertrainState) -> bool {
    state.next_gear != state.gear
}

/// The gear next to the present one, if there is one and the car isn't too fast for it.
fn neighbour(params: &PowertrainParams, state: &PowertrainState, direction: i32) -> Option<i32> {
    let top = params.gear_ratios.len() as i32;
    if direction > 0 {
        return if state.gear < top { Some(state.gear + 1) } else { None };
    }
    if state.gear <= -1 {
        return None;
    }
    let next = state.gear - 1;
    let is_safe = if next < 0 {
        cage_speed(state) < REVERSE_BELOW
    } else {
        cage_speed(state) * ratio(params, next) < OVERREV_SHARE * params.speed_limit
    };
    if is_safe { Some(next) } else { None }
}

fn start(params: &PowertrainParams, state: &mut PowertrainState, direction: i32) {
    if let Some(next) = neighbour(params, state, direction) {
        state.next_gear = next;
        state.shift_left = params.shift_time;
    }
}

/// Starts a shift, or lets it wait for the current one. A second one that would wait is dropped.
fn request(params: &PowertrainParams, state: &mut PowertrainState, direction: i32) {
    if !is_shifting(state) {
        start(params, state, direction);
    } else if state.queued_shift == 0 {
        state.queued_shift = direction;
    }
}

/// How many requests are new, up to the two that a step can use. The counter wraps.
fn new_requests(now: u32, seen: u32) -> i32 {
    let count = now.wrapping_sub(seen);
    if count > 2 { 2 } else { count as i32 }
}

fn take_requests(params: &PowertrainParams, state: &mut PowertrainState, up: u32, down: u32) {
    let net = new_requests(up, state.seen_up) - new_requests(down, state.seen_down);
    state.seen_up = up;
    state.seen_down = down;
    let direction = if net > 0 { 1 } else { -1 };
    if net != 0 {
        request(params, state, direction);
    }
    if net > 1 || net < -1 {
        request(params, state, direction);
    }
}

/// Brings the current shift forward, and then looks for new requests.
pub(super) fn advance(params: &PowertrainParams, state: &mut PowertrainState, up: u32, down: u32, dt: f64) {
    if is_shifting(state) {
        state.shift_left -= dt;
        // Half a step absorbs the rounding of many small subtractions.
        if !(state.shift_left > 0.5 * dt) {
            state.gear = state.next_gear;
            state.shift_left = 0.0;
            let queued = state.queued_shift;
            state.queued_shift = 0;
            if queued != 0 {
                start(params, state, queued);
            }
        }
    }
    take_requests(params, state, up, down);
}

/// The driver's throttle, or during a shift the one that takes the engine to the next gear's speed.
/// That cuts it on an upshift and blips it on a downshift.
pub(super) fn throttle(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    if !is_shifting(state) {
        return asked;
    }
    let wanted = cage_speed(state) * ratio(params, state.next_gear);
    clamp(BLIP_GAIN * (wanted.min(params.speed_limit) - state.engine_speed), 0.0, 1.0)
}

/// The most torque that the automatic clutch passes on now. It opens for a shift, in neutral, and
/// before the engine gets as slow as idling, which is the anti-stall. It closes as either side
/// speeds up: by the engine's speed for a launch, by the gearbox's once the car rolls.
pub(super) fn clutch_limit(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    if is_shifting(state) || state.gear == 0 || state.is_stalled {
        return 0.0;
    }
    let bite = BITE_SHARE * params.idle_speed;
    let range = params.speed_limit - params.idle_speed;
    let engine_span = range * (ENGINE_SPAN + LAUNCH_SPAN * asked);
    let gearbox_span = range * GEARBOX_SPAN * (1.0 + asked);
    let gearbox_speed = cage_speed(state) * ratio(params, state.gear);
    let by_engine = s2_math::divide_or(state.engine_speed - bite, engine_span, 0.0);
    let by_gearbox = s2_math::divide_or(gearbox_speed - bite, gearbox_span, 0.0);
    params.clutch_capacity * clamp(by_engine.max(by_gearbox), 0.0, 1.0)
}
