//! How each wheel meets the ground.

use s2_math::{clamp, vec3, Vec3};

use super::geometry::{axle_of, hub, is_front, scrub_of, side_of, LEFT, UP};
use super::{AxleParams, ChassisParams, ChassisState, Ground, WheelContact};

/// How much of a tyre's sink its effective rolling radius follows. The tread is a belt that hardly gets
/// shorter when the tyre flattens at the bottom, so a radial tyre rolls almost as far in a turn as it
/// did unloaded. Measurements give between a quarter and a half.
const SINK_SHARE: f64 = 1.0 / 3.0;

/// `steering` is -1 to 1, positive to the left.
pub fn contacts(params: &ChassisParams, state: &ChassisState, steering: f64, ground: &[Ground; 4]) -> [WheelContact; 4] {
    [
        contact(params, state, steering, &ground[0], 0),
        contact(params, state, steering, &ground[1], 1),
        contact(params, state, steering, &ground[2], 2),
        contact(params, state, steering, &ground[3], 3),
    ]
}

fn contact(params: &ChassisParams, state: &ChassisState, steering: f64, ground: &Ground, wheel: usize) -> WheelContact {
    let axle = axle_of(params, wheel);
    let normal = ground.normal;
    // From the body's centre of mass, in the world's axes.
    let arm = state.orientation.rotate(hub(params, state, wheel));
    let height = (state.position + arm - ground.point).dot(normal);
    // To the ground, and as the wheel rolls.
    let radius = clamp(height, 0.5 * axle.tyre_radius, axle.tyre_radius);
    let effective = axle.tyre_radius - SINK_SHARE * (axle.tyre_radius - radius);

    let pose = wheel_pose(params, state, steering, wheel);
    let axis = state.orientation.rotate(pose.axis);
    // Only a wheel that lies flat needs the fallback, which is then in the ground plane.
    let forward = axis.cross(normal).normalized_or(state.orientation.rotate(pose.forward));
    let left = normal.cross(forward);

    let hub_velocity = state.velocity
        + state.angular_velocity.cross(arm)
        + state.orientation.rotate(UP) * state.travel_speed[wheel];
    let carried = state.angular_velocity - axis * state.angular_velocity.dot(axis);
    let scrub = state.orientation.rotate(LEFT) * (scrub_of(params, wheel) * state.travel_speed[wheel]);
    let velocity = hub_velocity + carried.cross(normal * -radius) + scrub;

    WheelContact {
        load: tyre_load(axle, height, hub_velocity.dot(normal)),
        point: state.position + arm - normal * radius,
        forward,
        left,
        normal,
        speed_forward: velocity.dot(forward),
        speed_left: velocity.dot(left),
        camber: elementary::atan2(-axis.dot(normal), axis.dot(left)),
        rolling_radius: effective * clamp(axis.dot(left), 0.5, 1.0),
    }
}

/// A wheel's directions in the body's axes.
struct WheelPose {
    /// Where it points, across the body's z axis.
    forward: Vec3,
    /// Along the axle, to the wheel's left.
    axis: Vec3,
}

fn wheel_pose(params: &ChassisParams, state: &ChassisState, steering: f64, wheel: usize) -> WheelPose {
    let axle = axle_of(params, wheel);
    let side = side_of(wheel);
    let steer = if is_front(wheel) { steering * params.steering_lock } else { 0.0 };
    let heading = steer - side * axle.toe.at(state.travel[wheel]);
    let lean = side * axle.camber.at(state.travel[wheel]);
    let (sin, cos) = elementary::sin_cos(heading);
    let (lean_sin, lean_cos) = elementary::sin_cos(lean);
    WheelPose { forward: vec3(cos, sin, 0.0), axis: vec3(-sin, cos, 0.0) * lean_cos - UP * lean_sin }
}

/// The ground pushes and never pulls.
fn tyre_load(axle: &AxleParams, height: f64, climb: f64) -> f64 {
    let squash = axle.tyre_radius - height;
    let load = axle.tyre_stiffness * squash - axle.tyre_damping * climb;
    if squash > 0.0 && load > 0.0 { load } else { 0.0 }
}
