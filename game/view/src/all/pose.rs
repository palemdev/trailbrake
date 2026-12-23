//! Where the car's parts are between two snapshots.

use play::Snapshot;
use s2_chassis::{AxleParams, ChassisParams, ChassisState};
use s2_math::{clamp, vec3, Quat, Vec3};

const TURN: f64 = 2.0 * std::f64::consts::PI;

#[derive(Clone, Copy)]
pub(super) struct WheelPose {
    /// Of its centre.
    pub position: Vec3,
    /// From the wheel's mesh to the world, with the turning about the axle.
    pub orientation: Quat,
}

pub(super) struct Pose {
    pub chassis: ChassisState,
    pub wheels: [WheelPose; 4],
}

/// `share` is from 0 to 1.
pub(super) fn blend(params: &ChassisParams, previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let chassis = blend_chassis(&previous.state.chassis, &latest.state.chassis, share);
    let steering = mix(held(previous.control.steering), held(latest.control.steering), share);
    let centres = s2_chassis::wheel_centres(params, &chassis);
    let wheel = |i: usize| WheelPose {
        position: centres[i],
        orientation: chassis
            .orientation
            .times(wheel_direction(params, chassis.travel[i], steering, i))
            .times(Quat::about(vec3(0.0, 1.0, 0.0), blend_angle(previous.wheel_angle[i], latest.wheel_angle[i], share))),
    };
    Pose { chassis, wheels: [wheel(0), wheel(1), wheel(2), wheel(3)] }
}

/// The simulation holds its input to this range too.
fn held(steering: f64) -> f64 {
    clamp(steering, -1.0, 1.0)
}

pub(super) fn mix(a: f64, b: f64, share: f64) -> f64 {
    a + (b - a) * share
}

fn mix_vectors(a: Vec3, b: Vec3, share: f64) -> Vec3 {
    a + (b - a) * share
}

fn mix_wheels(a: &[f64; 4], b: &[f64; 4], share: f64) -> [f64; 4] {
    [mix(a[0], b[0], share), mix(a[1], b[1], share), mix(a[2], b[2], share), mix(a[3], b[3], share)]
}

fn blend_chassis(a: &ChassisState, b: &ChassisState, share: f64) -> ChassisState {
    ChassisState {
        position: mix_vectors(a.position, b.position, share),
        velocity: mix_vectors(a.velocity, b.velocity, share),
        orientation: blend_turns(a.orientation, b.orientation, share),
        angular_velocity: mix_vectors(a.angular_velocity, b.angular_velocity, share),
        travel: mix_wheels(&a.travel, &b.travel, share),
        travel_speed: mix_wheels(&a.travel_speed, &b.travel_speed, share),
    }
}

/// The shortest way. A quaternion and its negative are the same rotation.
fn blend_turns(a: Quat, b: Quat, share: f64) -> Quat {
    let dot = a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z;
    let side = if dot < 0.0 { -share } else { share };
    let rest = 1.0 - share;
    Quat {
        w: a.w * rest + b.w * side,
        x: a.x * rest + b.x * side,
        y: a.y * rest + b.y * side,
        z: a.z * rest + b.z * side,
    }
    .normalized()
}

/// `angle` without whole turns, from -pi to pi.
pub(super) fn wrapped(angle: f64) -> f64 {
    angle - TURN * (angle / TURN).round()
}

/// The shortest way round. In the millisecond between two snapshots a wheel turns by 2 rad at most, even at the
/// highest spin that the simulation allows, so that is always the way that it went.
pub(super) fn blend_angle(a: f64, b: f64, share: f64) -> f64 {
    a + wrapped(b - a) * share
}

/// Where a wheel's axle and front point, in the body's axes. `s2_chassis::contacts` works this out in a private
/// function, `wheel_pose`. This is the same calculation, and a test compares the two.
fn wheel_direction(params: &ChassisParams, travel: f64, steering: f64, wheel: usize) -> Quat {
    let is_front = wheel < 2;
    let axle: &AxleParams = if is_front { &params.front } else { &params.rear };
    let side = if wheel % 2 == 0 { 1.0 } else { -1.0 };
    let steer = if is_front { steering * params.steering_lock } else { 0.0 };
    let heading = steer - side * axle.toe.at(travel);
    let lean = side * axle.camber.at(travel);
    Quat::about(vec3(0.0, 0.0, 1.0), heading).times(Quat::about(vec3(1.0, 0.0, 0.0), -lean))
}
