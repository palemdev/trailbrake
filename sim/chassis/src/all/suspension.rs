//! Springs, dampers, anti-roll bars and stops.

use super::geometry::{axle_of, sprung_load};
use super::{AxleParams, ChassisParams, ChassisState};

/// What each strut pushes its wheel down with and the body up, along the body's z axis.
pub(super) fn strut_forces(params: &ChassisParams, state: &ChassisState) -> [f64; 4] {
    [
        strut_force(params, state, 0, 1),
        strut_force(params, state, 1, 0),
        strut_force(params, state, 2, 3),
        strut_force(params, state, 3, 2),
    ]
}

fn strut_force(params: &ChassisParams, state: &ChassisState, wheel: usize, opposite: usize) -> f64 {
    let axle = axle_of(params, wheel);
    let travel = state.travel[wheel];
    sprung_load(params, wheel)
        + axle.spring * travel
        + axle.anti_roll * (travel - state.travel[opposite])
        + damper_force(axle, state.travel_speed[wheel])
        + stop_force(axle, travel)
}

fn damper_force(axle: &AxleParams, speed: f64) -> f64 {
    let rate = if speed > 0.0 { axle.bump_damping } else { axle.rebound_damping };
    rate * speed
}

fn stop_force(axle: &AxleParams, travel: f64) -> f64 {
    if travel > axle.bump_travel {
        axle.stop_stiffness * (travel - axle.bump_travel)
    } else if travel < -axle.droop_travel {
        axle.stop_stiffness * (travel + axle.droop_travel)
    } else {
        0.0
    }
}
