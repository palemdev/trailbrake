//! Small motions of the camera that tell what the car does: the driver's head gives way to the acceleration, and kerbs
//! shake the picture. All are bounded, and all are zero on a smooth road without acceleration.

use math::{clamp, vec3, Vec3, ZERO};
use tb_types::{Snapshot, SurfaceKind, GRAVITY};

/// How far the head moves in m for each m/s^2: forward, sideways and up. It is 2.4 cm in hard braking.
const GIVE: Vec3 = Vec3 { x: 0.0022, y: 0.0026, z: 0.0012 };
const MOST_GIVE: f64 = 0.035;
/// How fast the head follows, per second.
const HEAD_RATE: f64 = 7.0;
/// Only what is faster than this shakes the camera, per second. Springs that settle in a corner don't.
const SETTLE_RATE: f64 = 7.0;
/// How fast the shaking starts and ends on kerbs, per second.
const START_RATE: f64 = 40.0;
const END_RATE: f64 = 5.0;
/// How much of the wheels' motion the camera makes.
const SHAKE: f64 = 0.45;
const MOST_HEAVE: f64 = 0.012;
const MOST_ROLL: f64 = 0.004;

#[derive(Clone, Copy, Debug)]
pub(super) struct Feel {
    epoch: u64,
    /// Where the head is against its place at rest, in the body's axes in m.
    pub head: Vec3,
    /// The wheels' heights in the body, without fast motions.
    heights: [f64; 4],
    /// From 0 on a smooth road to 1 with two wheels on a kerb.
    roughness: f64,
    /// Upwards in m.
    pub heave: f64,
    /// About the direction of view in rad, positive if the left side goes up.
    pub roll: f64,
}

impl Feel {
    /// Without what moves the camera.
    pub fn still(self) -> Feel {
        Feel { head: ZERO, heave: 0.0, roll: 0.0, ..self }
    }
}

/// `before` counts only if it is of the same epoch.
pub(super) fn advance(before: &Option<Feel>, latest: &Snapshot, seconds: f64) -> Feel {
    let heights = latest.wheels.map(|wheel| wheel.centre.z);
    let old = match before {
        Some(feel) if feel.epoch == latest.epoch => *feel,
        _ => Feel { epoch: latest.epoch, head: ZERO, heights, roughness: 0.0, heave: 0.0, roll: 0.0 },
    };
    if !(seconds > 0.0) {
        return old;
    }
    let share = |rate: f64| 1.0 - (-rate * seconds).exp();
    // The head stays behind while the car speeds up.
    let push = |acceleration: f64, give: f64| -clamp(acceleration * give, -MOST_GIVE, MOST_GIVE);
    let felt = latest.acceleration;
    let target = vec3(push(felt.x, GIVE.x), push(felt.y, GIVE.y), push(felt.z - GRAVITY, GIVE.z));

    let mut rough = 0.0;
    for wheel in &latest.wheels {
        if wheel.surface == SurfaceKind::Kerb && wheel.is_touching() {
            rough += 0.5;
        }
    }
    let rough = clamp(rough, 0.0, 1.0);
    let roughness = old.roughness + (rough - old.roughness) * share(if rough > old.roughness { START_RATE } else { END_RATE });
    let mut slow = old.heights;
    let mut fast = [0.0; 4];
    for i in 0..4 {
        slow[i] += (heights[i] - slow[i]) * share(SETTLE_RATE);
        fast[i] = heights[i] - slow[i];
    }
    let [a, b, c, d] = fast;
    Feel {
        epoch: latest.epoch,
        head: old.head.blend(target, share(HEAD_RATE)),
        heights: slow,
        roughness,
        heave: clamp(SHAKE * roughness * 0.25 * (a + b + c + d), -MOST_HEAVE, MOST_HEAVE),
        // The track is about 1.5 m.
        roll: clamp(SHAKE * roughness * 0.5 * (a + c - b - d) / 1.5, -MOST_ROLL, MOST_ROLL),
    }
}
