//! Where the car's parts are between two snapshots.

use play::Snapshot;
use chassis::{AxleParams, ChassisParams, ChassisState};
use math::{blend_angle, clamp, Quat, Vec3, FORWARD, LEFT, UP};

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
    let steering = math::blend(held(previous.control.steering), held(latest.control.steering), share);
    let centres = chassis::wheel_centres(params, &chassis);
    let wheel = |i: usize| WheelPose {
        position: centres[i],
        orientation: chassis
            .orientation
            .times(wheel_direction(params, chassis.travel[i], steering, i))
            .times(Quat::about(LEFT, blend_angle(previous.wheel_angle[i], latest.wheel_angle[i], share))),
    };
    Pose { chassis, wheels: [wheel(0), wheel(1), wheel(2), wheel(3)] }
}

/// The simulation holds its input to this range too.
fn held(steering: f64) -> f64 {
    clamp(steering, -1.0, 1.0)
}

fn mix_wheels(a: &[f64; 4], b: &[f64; 4], share: f64) -> [f64; 4] {
    [math::blend(a[0], b[0], share), math::blend(a[1], b[1], share), math::blend(a[2], b[2], share), math::blend(a[3], b[3], share)]
}

fn blend_chassis(a: &ChassisState, b: &ChassisState, share: f64) -> ChassisState {
    ChassisState {
        position: a.position.blend(b.position, share),
        velocity: a.velocity.blend(b.velocity, share),
        orientation: a.orientation.blend(b.orientation, share),
        angular_velocity: a.angular_velocity.blend(b.angular_velocity, share),
        travel: mix_wheels(&a.travel, &b.travel, share),
        travel_speed: mix_wheels(&a.travel_speed, &b.travel_speed, share),
    }
}

/// Where a wheel's axle and front point, in the body's axes. `chassis::contacts` works this out in a private
/// function, `wheel_pose`. This is the same calculation, and a test compares the two.
fn wheel_direction(params: &ChassisParams, travel: f64, steering: f64, wheel: usize) -> Quat {
    let is_front = wheel < 2;
    let axle: &AxleParams = if is_front { &params.front } else { &params.rear };
    let side = if wheel % 2 == 0 { 1.0 } else { -1.0 };
    let steer = if is_front { steering * params.steering_lock } else { 0.0 };
    let heading = steer - side * axle.toe.at(travel);
    let lean = side * axle.camber.at(travel);
    Quat::about(UP, heading).times(Quat::about(FORWARD, -lean))
}
