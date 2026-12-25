//! What makes a state unusable.

use aids::AidsState;
use chassis::ChassisState;
use math::Vec3;
use powertrain::PowertrainState;
use tb_types::Fault;
use tyre::Tread;

use super::State;

/// Far beyond what the car can do, and well within what the model computes sensibly.
const MOST_DISTANCE: f64 = 100_000.0;
const MOST_SPEED: f64 = 200.0;
const MOST_TURNING: f64 = 50.0;
const MOST_TRAVEL: f64 = 1.0;
const MOST_TRAVEL_SPEED: f64 = 100.0;
const MOST_WHEEL_SPIN: f64 = 2000.0;
const MOST_ENGINE_SPEED: f64 = 5000.0;

impl State {
    /// Whether its numbers are finite and near what a car can do, for a state that came from elsewhere.
    pub fn is_in_range(&self) -> bool {
        fault_in(self).is_none()
    }
}

pub(super) fn fault_in(state: &State) -> Option<Fault> {
    if !is_finite(state) {
        Some(Fault::NotFinite)
    } else if !is_chassis_in_range(&state.chassis) || !is_powertrain_in_range(&state.powertrain)
        || !are_treads_in_range(&state.treads)
    {
        Some(Fault::OutOfRange)
    } else {
        None
    }
}

fn is_finite(state: &State) -> bool {
    let chassis = &state.chassis;
    let mut is_finite = chassis.position.is_finite()
        && chassis.velocity.is_finite()
        && chassis.orientation.is_finite()
        && chassis.angular_velocity.is_finite()
        && state.powertrain.engine_speed.is_finite()
        && state.powertrain.shift_left.is_finite()
        && is_aiding_finite(&state.aids)
        && state.last_blow.is_none_or(|blow| blow.speed.is_finite());
    for wheel in 0..4 {
        is_finite = is_finite
            && chassis.travel[wheel].is_finite()
            && chassis.travel_speed[wheel].is_finite()
            && state.powertrain.wheel_spin[wheel].is_finite()
            && state.tyres[wheel].slip_ratio.is_finite()
            && state.tyres[wheel].slip_tangent.is_finite()
            && are_finite(&state.treads[wheel]);
    }
    is_finite
}

fn are_finite(tread: &Tread) -> bool {
    tread.surface.is_finite() && tread.core.is_finite() && tread.wear.is_finite()
}

/// Any temperature and wear beyond what a tyre can have.
fn are_treads_in_range(treads: &[Tread; 4]) -> bool {
    treads[0].is_valid() && treads[1].is_valid() && treads[2].is_valid() && treads[3].is_valid()
}

fn is_aiding_finite(aids: &AidsState) -> bool {
    let mut sum = aids.push_forward + aids.push_left + aids.forward + aids.left + aids.slope + aids.drive_torque;
    sum += aids.freed[0] + aids.freed[1] + aids.blind + aids.stuck + aids.probing + aids.looseness;
    sum += aids.apart + aids.drive_slip;
    sum += aids.caps.throttle;
    for wheel in 0..4 {
        sum += aids.wheel_spin[wheel] + aids.turning[wheel] + aids.caps.brakes[wheel];
    }
    // One that isn't finite makes the sum so, and none is large enough for the others to do it.
    sum.is_finite()
}

/// Any way up will do: a car on its side or its roof lies there until it is put back.
fn is_chassis_in_range(chassis: &ChassisState) -> bool {
    is_shorter(chassis.position, MOST_DISTANCE)
        && is_shorter(chassis.velocity, MOST_SPEED)
        && is_shorter(chassis.angular_velocity, MOST_TURNING)
        && are_within(&chassis.travel, MOST_TRAVEL)
        && are_within(&chassis.travel_speed, MOST_TRAVEL_SPEED)
}

fn is_powertrain_in_range(powertrain: &PowertrainState) -> bool {
    powertrain.engine_speed.abs() <= MOST_ENGINE_SPEED && are_within(&powertrain.wheel_spin, MOST_WHEEL_SPIN)
}

fn is_shorter(v: Vec3, limit: f64) -> bool {
    v.length() <= limit
}

fn are_within(values: &[f64; 4], limit: f64) -> bool {
    for value in values {
        if value.abs() > limit {
            return false;
        }
    }
    true
}
