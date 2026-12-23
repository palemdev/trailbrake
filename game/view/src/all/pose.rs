//! Where the car's parts are between two snapshots.

use math::{blend, blend_angle, Quat, Vec3, LEFT};
use tb_types::{Body, Snapshot, Wheel};

#[derive(Clone, Copy)]
pub(super) struct WheelPose {
    /// Of its centre, in the world.
    pub position: Vec3,
    /// From the wheel's mesh to the world, with the turning about the axle.
    pub orientation: Quat,
    /// The same without the turning about the axle.
    pub hub: Quat,
    /// Of the ground on the tyre in N.
    pub load: f64,
}

pub(super) struct Pose {
    pub body: Body,
    pub wheels: [WheelPose; 4],
    /// The mean of what the front wheels steer by, in rad.
    pub steer: f64,
}

/// `share` is from 0 to 1.
pub(super) fn blend_snapshots(previous: &Snapshot, latest: &Snapshot, share: f64) -> Pose {
    let body = blend_bodies(&previous.body, &latest.body, share);
    let wheel = |i: usize| blend_wheels(&body, &previous.wheels[i], &latest.wheels[i], share);
    let steer = |snapshot: &Snapshot| 0.5 * (snapshot.wheels[0].steer + snapshot.wheels[1].steer);
    Pose { body, wheels: [wheel(0), wheel(1), wheel(2), wheel(3)], steer: blend(steer(previous), steer(latest), share) }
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
    let hub = body.orientation.times(between.direction());
    WheelPose {
        position: body.position + body.orientation.rotate(a.centre.blend(b.centre, share)),
        orientation: hub.times(rolled),
        hub,
        load: blend(a.load, b.load, share),
    }
}
