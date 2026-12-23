//! Where the wheels are.

use math::{divide_or, vec3, Vec3};
use tb_types::GRAVITY;

use super::{AxleParams, ChassisParams, ChassisState};

/// The travel in m over which the slope of the camber's table is taken.
const LEAN_STEP: f64 = 0.001;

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

/// 1 in front and -1 at the rear.
fn end_of(wheel: usize) -> f64 {
    if is_front(wheel) { 1.0 } else { -1.0 }
}

/// How far the contact point moves to the body's left per metre of travel. A wheel swings about the
/// line from its contact point to the roll centre, so a raised roll centre moves it outwards in bump.
pub(super) fn scrub_of(params: &ChassisParams, wheel: usize) -> f64 {
    let axle = axle_of(params, wheel);
    side_of(wheel) * divide_or(2.0 * axle.roll_centre, axle.track, 0.0)
}

/// How far the wheel's centre moves forward per metre of travel. See `AxleParams::drive_slope`.
pub(super) fn recession_of(params: &ChassisParams, wheel: usize) -> f64 {
    end_of(wheel) * axle_of(params, wheel).drive_slope
}

/// How far the upright turns about the axle per metre of travel, in rad. Its two slopes say so: the
/// contact point moves as the centre does and turns about it.
pub(super) fn upright_turn_of(params: &ChassisParams, wheel: usize) -> f64 {
    let axle = axle_of(params, wheel);
    let height = axle.tyre_radius - static_squash(params, wheel);
    end_of(wheel) * divide_or(axle.drive_slope - axle.brake_slope, height, 0.0)
}

/// How far the wheel's top leans to the left per metre of travel, in rad.
pub(super) fn lean_rate_of(params: &ChassisParams, state: &ChassisState, wheel: usize) -> f64 {
    let table = &axle_of(params, wheel).camber;
    let travel = state.travel[wheel];
    side_of(wheel) * (table.at(travel + LEAN_STEP) - table.at(travel - LEAN_STEP)) * (0.5 / LEAN_STEP)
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
    let toe = side * axle.toe.at(state.travel[wheel]);
    let lean = side * axle.camber.at(state.travel[wheel]);
    if !is_front(wheel) {
        return (-toe, lean);
    }
    let (steer, lean_by_caster) = steered(params, steering, side);
    (steer - toe, lean + lean_by_caster)
}

/// How far the steering turns a front wheel to the left, and how far it leans the wheel's top to the left.
fn steered(params: &ChassisParams, steering: f64, side: f64) -> (f64, f64) {
    let mean = steering * params.steering_lock;
    // The wheel with Ackermann's angle points across the line to a centre on the rear axle's line. Its
    // cotangent is that of the mean angle, less half the track by the wheelbase. This is the difference
    // of the two angles.
    let wheelbase = params.front.position - params.rear.position;
    let share = side * params.ackermann * divide_or(0.5 * params.front.track, wheelbase, 0.0);
    let (sin, cos) = elementary::sin_cos(mean);
    let steer = mean + elementary::atan2(share * sin * sin, 1.0 - share * sin * cos);
    // The steering axis leans back by the caster, so it takes the axle's outer end down as it turns.
    let caster = divide_or(params.steering_trail, params.front.tyre_radius, 0.0);
    (steer, caster * elementary::sin(steer))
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
