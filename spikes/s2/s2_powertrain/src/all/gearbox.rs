//! Which gear is in, and what the automatic clutch and throttle do about it.

use super::{PowertrainParams, PowertrainState};
use s2_math::clamp;

/// The clutch starts to bite at this multiple of idle speed, so an idling engine never creeps.
const BITE_SHARE: f64 = 1.1;
/// Shares of the range from idle to the limit over which the clutch closes. For the engine's speed,
/// the throttle widens it, which lets the engine rev for a launch.
const ENGINE_SPAN: f64 = 0.06;
const LAUNCH_SPAN: f64 = 0.44;
const GEARBOX_SPAN: f64 = 0.06;
/// Engine and gearbox turn alike when they are much closer than this, in rad/s.
const MATCH_SPAN: f64 = 10.0;
/// Of the clutch's capacity: what slows down an engine that is ahead of the gearbox at a closed
/// throttle, what pulls up one that is behind, and the surplus over which the throttle is cut.
const SLOWING_SHARE: f64 = 0.15;
const PULLING_SHARE: f64 = 0.3;
const CUT_SPAN: f64 = 0.1;
/// Throttle for each rad/s that the engine is too slow for the next gear.
const BLIP_GAIN: f64 = 0.05;
/// A downshift is refused if it would take the engine beyond this multiple of its limit.
const OVERREV_SHARE: f64 = 1.02;
/// A shift down into neutral or reverse is refused while a wheel turns faster than this, in rad/s. Otherwise one
/// downshift too many before a corner would leave the car without an engine.
const STANDSTILL: f64 = 10.0;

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

/// Any wheel will do, since some may be locked.
fn is_near_standstill(state: &PowertrainState) -> bool {
    let mut fastest: f64 = 0.0;
    for spin in state.wheel_spin {
        fastest = fastest.max(spin.abs());
    }
    fastest < STANDSTILL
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
    let is_safe = if next < 1 {
        is_near_standstill(state)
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

/// How far the engine is ahead of the gearbox, in rad/s.
fn lead(params: &PowertrainParams, state: &PowertrainState) -> f64 {
    state.engine_speed - cage_speed(state) * ratio(params, state.gear)
}

/// 1 if engine and gearbox turn alike, and 0 if they clearly don't.
fn likeness(lead: f64) -> f64 {
    clamp(1.0 - lead.abs() / MATCH_SPAN, 0.0, 1.0)
}

/// The torque that the clutch is closed for at this speed of one of its sides.
fn closed_for(params: &PowertrainParams, speed: f64, span_share: f64) -> f64 {
    let bite = BITE_SHARE * params.idle_speed;
    let span = (params.speed_limit - params.idle_speed) * span_share;
    params.clutch_capacity * clamp(s2_math::divide_or(speed - bite, span, 0.0), 0.0, 1.0)
}

fn closed_by_engine(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    closed_for(params, state.engine_speed, ENGINE_SPAN + LAUNCH_SPAN * asked)
}

/// What the engine would make at its speed if the driver's throttle reached it.
fn wanted(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    asked * params.torque.at(state.engine_speed)
}

/// The driver's throttle, or during a shift the one that takes the engine to the next gear's speed.
/// That cuts it on an upshift and blips it on a downshift. After an upshift it stays cut until the
/// engine is as slow as the gearbox, or as slow as it would be at a launch.
pub(super) fn throttle(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    if is_shifting(state) {
        let wanted = cage_speed(state) * ratio(params, state.next_gear);
        return clamp(BLIP_GAIN * (wanted.min(params.speed_limit) - state.engine_speed), 0.0, 1.0);
    }
    let lead = lead(params, state);
    if state.gear == 0 || !(lead > 0.0) {
        return asked;
    }
    let surplus = closed_by_engine(params, state, asked) - wanted(params, state, asked);
    let cut = clamp(s2_math::divide_or(surplus, CUT_SPAN * params.clutch_capacity, 0.0), 0.0, 1.0);
    asked * (1.0 - cut * (1.0 - likeness(lead)))
}

/// The most torque that the automatic clutch passes on now. It opens for a shift, in neutral, and
/// before the engine gets as slow as idling, which is the anti-stall.
///
/// It closes as a good driver would. Once engine and gearbox turn alike it is as closed as the faster
/// of them allows, so the car can pull from low speeds. An engine that is ahead, as at a launch or after
/// an upshift, passes on no more than what the throttle asks of it. So its flywheel can't break the
/// tyres' grip. One that is behind is pulled up gently for the same reason.
pub(super) fn clutch_limit(params: &PowertrainParams, state: &PowertrainState, asked: f64) -> f64 {
    if is_shifting(state) || state.gear == 0 || state.is_stalled {
        return 0.0;
    }
    let lead = lead(params, state);
    let by_engine = closed_by_engine(params, state, asked);
    let alike = by_engine.max(closed_for(params, state.engine_speed - lead, GEARBOX_SPAN));
    let slipping = if lead > 0.0 {
        by_engine.min(wanted(params, state, asked).max(SLOWING_SHARE * params.clutch_capacity))
    } else {
        alike.min(PULLING_SHARE * params.clutch_capacity)
    };
    slipping + (alike - slipping) * likeness(lead)
}
