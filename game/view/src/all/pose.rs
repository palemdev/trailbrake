//! Where the car's parts are between two snapshots.

use math::{blend, blend_angle, Quat, Vec3, LEFT};
use tb_types::{Body, Snapshot, Wheel};

#[derive(Clone, Copy)]
pub(super) struct WheelPose {
    /// Of its centre, in the world.
    pub position: Vec3,
    /// From the wheel's mesh to the world, with the turning about the axle.
    pub orientation: Quat,
}

pub(super) struct Pose {
    pub body: Body,
    pub wheels: [WheelPose; 4],
}

/// `share` is from 0 to 1.
pub(super) fn blend_snapshots(previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let body = blend_bodies(&previous.body, &latest.body, share);
    let wheel = |i: usize| blend_wheels(&body, &previous.wheels[i], &latest.wheels[i], share);
    Pose { body, wheels: [wheel(0), wheel(1), wheel(2), wheel(3)] }
}

fn blend_bodies(a: &Body, b: &Body, share: f64) -> Body {
    Body {
        position: a.position.blend(b.position, share),
        velocity: a.velocity.blend(b.velocity, share),
        orientation: a.orientation.blend(b.orientation, share),
        angular_velocity: a.angular_velocity.blend(b.angular_velocity, share),
    }
}

fn blend_wheels(body: &Body, a: &Wheel, b: &Wheel, share: f64) -> WheelPose {
    let between = Wheel { steer: blend(a.steer, b.steer, share), lean: blend(a.lean, b.lean, share), ..*b };
    let rolled = Quat::about(LEFT, blend_angle(a.angle, b.angle, share));
    WheelPose {
        position: body.position + body.orientation.rotate(a.centre.blend(b.centre, share)),
        orientation: body.orientation.times(between.direction()).times(rolled),
    }
}
