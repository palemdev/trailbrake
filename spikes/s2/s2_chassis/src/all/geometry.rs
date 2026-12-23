//! Where the wheels are.

use s2_math::{divide_or, vec3, Vec3};

use super::{AxleParams, ChassisParams, ChassisState, GRAVITY};

pub(super) const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
pub(super) const LEFT: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

pub(super) fn is_front(wheel: usize) -> bool {
    wheel < 2
}

pub(super) fn axle_of(params: &ChassisParams, wheel: usize) -> &AxleParams {
    if is_front(wheel) { &params.front } else { &params.rear }
}

/// 1 on the left and -1 on the right.
pub(super) fn side_of(wheel: usize) -> f64 {
    if wheel % 2 == 0 { 1.0 } else { -1.0 }
}

/// How far the contact point moves to the body's left per metre of travel. A wheel swings about the
/// line from its contact point to the roll centre, so a raised roll centre moves it outwards in bump.
pub(super) fn scrub_of(params: &ChassisParams, wheel: usize) -> f64 {
    let axle = axle_of(params, wheel);
    side_of(wheel) * divide_or(2.0 * axle.roll_centre, axle.track, 0.0)
}

/// The part of the body's weight that one spring carries at rest.
pub(super) fn sprung_load(params: &ChassisParams, wheel: usize) -> f64 {
    let lever = if is_front(wheel) { -params.rear.position } else { params.front.position };
    let share = divide_or(lever, params.front.position - params.rear.position, 0.5);
    0.5 * share * params.sprung_mass * GRAVITY
}

/// How far the tyre is pressed in at rest.
pub(super) fn static_squash(params: &ChassisParams, wheel: usize) -> f64 {
    let axle = axle_of(params, wheel);
    divide_or(sprung_load(params, wheel) + axle.unsprung_mass * GRAVITY, axle.tyre_stiffness, 0.0)
}

/// From the body's centre of mass to the wheel's centre, in the body's axes.
pub(super) fn hub(params: &ChassisParams, state: &ChassisState, wheel: usize) -> Vec3 {
    let axle = axle_of(params, wheel);
    let design = axle.tyre_radius - static_squash(params, wheel) - params.mass_height;
    vec3(axle.position, side_of(wheel) * 0.5 * axle.track, design + state.travel[wheel])
}

fn wheel_centre(params: &ChassisParams, state: &ChassisState, wheel: usize) -> Vec3 {
    state.position + state.orientation.rotate(hub(params, state, wheel))
}

/// Where each wheel's centre is, so that the caller can look up the ground below it.
pub fn wheel_centres(params: &ChassisParams, state: &ChassisState) -> [Vec3; 4] {
    [
        wheel_centre(params, state, 0),
        wheel_centre(params, state, 1),
        wheel_centre(params, state, 2),
        wheel_centre(params, state, 3),
    ]
}
