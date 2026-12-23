//! Where the ground and the walls are, for the shadows and the cameras.

use math::{clamp, vec3, Vec3, UP};
use tb_types::{AxleInfo, Barrier, CarInfo, Ground, Road, Segment, Surface};

use super::pose::Pose;

/// How far the camera stays in front of a wall, in m.
const WALL_GAP: f64 = 0.35;
/// The way from the car to the camera is checked for walls at so many places.
const WALL_STEPS: usize = 5;
/// How far a tyre sinks in under its load at rest, in m. `CarInfo` doesn't say, but it is about this for any car.
const SINK: f64 = 0.012;

/// A road, seen from one place on it.
pub(super) struct Site<'a, R: Road> {
    pub road: &'a R,
    /// Where the car is on it. Everything that is looked up is near the car.
    pub near: Segment,
}

impl<'a, R: Road> Site<'a, R> {
    /// The ground under a point, without the ribs of a kerb: they are far smaller than a shadow, and a camera or a shadow
    /// that followed their slopes would shake. It is level at the point itself if the road gives nothing that can be used.
    pub fn ground(&self, point: Vec3) -> Ground {
        let mut near = self.near;
        let ground = self.road.ground(point, &mut near);
        if ground.point.is_finite() && ground.base.is_finite() && ground.base.z > 0.2 {
            Ground::even(ground.point, ground.base, ground.surface)
        } else {
            Ground::even(point, UP, Surface::ASPHALT)
        }
    }

    /// Of the ground straight below or above a point.
    pub fn height(&self, point: Vec3) -> f64 {
        height_of(&self.ground(point), point)
    }

    /// Where a camera ends up that moves from the car at `from` towards `to` and slides along the walls that it meets.
    pub fn out_of_walls(&self, from: Vec3, to: Vec3) -> Vec3 {
        let step = (to - from) * (1.0 / WALL_STEPS as f64);
        let mut place = from;
        for _ in 0..WALL_STEPS {
            place += step;
            let mut near = self.near;
            if let Some(Barrier { normal, depth, .. }) = self.road.barrier(place, &mut near) {
                let push = clamp(depth + WALL_GAP, 0.0, 2.0 * step.length() + WALL_GAP);
                if normal.is_finite() {
                    place += normal * push;
                }
            }
        }
        place
    }
}

pub(super) fn height_of(ground: &Ground, point: Vec3) -> f64 {
    let Ground { point: known, normal, .. } = ground;
    known.z - ((point.x - known.x) * normal.x + (point.y - known.y) * normal.y) / normal.z
}

/// The ground as the wheels show it: a plane through where they touch it. In the air it stays what it was last.
#[derive(Clone, Copy, Debug)]
pub(super) struct Footing {
    epoch: u64,
    ground: Ground,
}

impl Road for Footing {
    fn ground(&self, _point: Vec3, _near: &mut Segment) -> Ground {
        self.ground
    }
}

/// `before` counts only if it is of the same epoch. Without it and in the air, the ground is level under the car.
pub(super) fn footing(before: &Option<Footing>, epoch: u64, car: &CarInfo, pose: &Pose) -> Footing {
    let old = match before {
        Some(footing) if footing.epoch == epoch => footing.ground,
        _ => {
            let below = pose.body.position - vec3(0.0, 0.0, car.mass_height);
            // As the car stands, which is right after a reset.
            let up = pose.body.orientation.rotate(UP);
            Ground::even(below, if up.z > 0.8 { up } else { UP }, Surface::ASPHALT)
        }
    };
    let mut ground = old;
    // The points depend on the normal a little. The second time, they are right to well below a millimetre.
    for _ in 0..2 {
        let touching = |i: usize| -> Option<Vec3> {
            let wheel = &pose.wheels[i];
            let axle: &AxleInfo = car.axle_of(i);
            if wheel.load > 0.0 {
                let sunk = SINK * clamp(wheel.load / axle.load_at_rest.max(1.0), 0.0, 5.0);
                Some(wheel.position - ground.normal * (axle.wheel_radius - sunk))
            } else {
                None
            }
        };
        ground = through([touching(0), touching(1), touching(2), touching(3)], &ground);
    }
    Footing { epoch, ground }
}

/// The plane through up to four points, front left, front right, rear left and rear right. What they leave open is as in
/// `old`.
fn through(points: [Option<Vec3>; 4], old: &Ground) -> Ground {
    let (mut sum, mut count) = (Vec3 { x: 0.0, y: 0.0, z: 0.0 }, 0.0);
    for point in points.iter().flatten() {
        sum += *point;
        count += 1.0;
    }
    if count < 0.5 {
        return *old;
    }
    let normal = match points {
        [Some(a), Some(b), Some(c), Some(d)] => (a - d).cross(c - b),
        [Some(a), Some(b), Some(c), None] => (a - c).cross(a - b),
        [Some(a), Some(b), None, Some(d)] => (b - d).cross(a - b),
        [Some(a), None, Some(c), Some(d)] => (a - c).cross(c - d),
        [None, Some(b), Some(c), Some(d)] => (b - d).cross(c - d),
        [Some(a), Some(b), None, None] => upright(a - b, old.normal),
        [None, None, Some(a), Some(b)] => upright(a - b, old.normal),
        [Some(a), None, Some(b), None] => upright(a - b, old.normal),
        [None, Some(a), None, Some(b)] => upright(a - b, old.normal),
        [Some(a), None, None, Some(b)] => upright(a - b, old.normal),
        [None, Some(a), Some(b), None] => upright(a - b, old.normal),
        _ => old.normal,
    };
    let normal = normal.normalized_or(old.normal);
    // On its side or its roof, the car's wheels say nothing about the ground.
    let normal = if normal.z > 0.5 { normal } else { old.normal };
    Ground::even(sum * (1.0 / count), normal, old.surface)
}

/// `normal` turned as little as it takes to be at a right angle to `along`.
fn upright(along: Vec3, normal: Vec3) -> Vec3 {
    let along = along.normalized_or(vec3(1.0, 0.0, 0.0));
    normal - along * normal.dot(along)
}
