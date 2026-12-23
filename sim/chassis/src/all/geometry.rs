//! Where the wheels are.

use math::{divide_or, vec3, Vec3};
use tb_types::GRAVITY;

use super::{AxleParams, ChassisParams, ChassisState};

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

/// What the ground carries at rest under one wheel, in N.
fn static_load(params: &ChassisParams, wheel: usize) -> f64 {
    sprung_load(params, wheel) + axle_of(params, wheel).unsprung_mass * GRAVITY
}

/// The load of each front wheel and of each rear wheel in N, when the car stands on level ground.
pub fn loads_at_rest(params: &ChassisParams) -> (f64, f64) {
    (static_load(params, 0), static_load(params, 2))
}

/// How far the tyre is pressed in at rest.
pub(super) fn static_squash(params: &ChassisParams, wheel: usize) -> f64 {
    let axle = axle_of(params, wheel);
    divide_or(static_load(params, wheel), axle.tyre_stiffness, 0.0)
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

/// How far a wheel points to the left and how far its top leans to the left, in rad and in the body's axes.
#[inline]
pub(super) fn angles_of(params: &ChassisParams, state: &ChassisState, steering: f64, wheel: usize) -> (f64, f64) {
    let axle = axle_of(params, wheel);
    let side = side_of(wheel);
    let steer = if is_front(wheel) { steering * params.steering_lock } else { 0.0 };
    (steer - side * axle.toe.at(state.travel[wheel]), side * axle.camber.at(state.travel[wheel]))
}

/// Where a wheel is and points, in the body's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelPose {
    /// From the body's centre of mass.
    pub centre: Vec3,
    /// How far it points to the left, in rad.
    pub steer: f64,
    /// How far its top leans to the left, in rad.
    pub lean: f64,
}

/// `steering` is -1 to 1, positive to the left. `contacts` goes by the same.
pub fn wheel_poses(params: &ChassisParams, state: &ChassisState, steering: f64) -> [WheelPose; 4] {
    let pose = |wheel: usize| {
        let (steer, lean) = angles_of(params, state, steering, wheel);
        WheelPose { centre: hub(params, state, wheel), steer, lean }
    };
    [pose(0), pose(1), pose(2), pose(3)]
}
