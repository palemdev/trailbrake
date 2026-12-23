//! Where the camera is, and its matrix.

use s2_chassis::{ChassisParams, ChassisState};
use s2_math::{clamp, vec3, Vec3};
use tb_backend::Camera;

use super::body::HEAD;
use super::follow::Follow;
use super::{AMBIENT, SKY, SUN};

/// Nothing nearer is drawn, in m. There is no far limit.
const NEAR: f64 = 0.1;
/// The camera never comes nearer to the ground.
const LEAST_HEIGHT: f64 = 0.3;

/// A camera in the world. Its three directions are unit vectors at right angles.
pub(super) struct Eye {
    pub position: Vec3,
    pub forward: Vec3,
    pub left: Vec3,
    pub up: Vec3,
    /// The angle from the picture's bottom to its top.
    pub field: f64,
}

impl Eye {
    /// `up` only has to point roughly up. It can't be along `forward`.
    fn new(position: Vec3, forward: Vec3, up: Vec3, field: f64) -> Eye {
        let position = vec3(position.x, position.y, position.z.max(LEAST_HEIGHT));
        let forward = forward.normalized_or(vec3(1.0, 0.0, 0.0));
        let left = up.cross(forward).normalized_or(vec3(0.0, 1.0, 0.0));
        Eye { position, forward, left, up: forward.cross(left), field }
    }
}

/// From 0 at rest towards 1, and 0.5 at 40 m/s.
fn growth(chassis: &ChassisState) -> f64 {
    let speed = chassis.velocity.length();
    speed / (speed + 40.0)
}

fn degrees(angle: f64) -> f64 {
    angle * std::f64::consts::PI / 180.0
}

/// Behind the car and above it, looking a little ahead of it.
pub(super) fn chase(chassis: &ChassisState, follow: &Follow) -> Eye {
    let growth = growth(chassis);
    let ahead = follow.direction();
    let car = vec3(chassis.position.x, chassis.position.y, follow.height());
    let position = car - ahead * (5.1 + 1.2 * growth) + vec3(0.0, 0.0, 1.55);
    let looked_at = car + ahead * 5.0 + vec3(0.0, 0.0, 0.25);
    Eye::new(position, looked_at - position, vec3(0.0, 0.0, 1.0), degrees(50.0 + 16.0 * growth))
}

/// Fixed to the body, so it rolls and pitches with it.
pub(super) fn cockpit(params: &ChassisParams, chassis: &ChassisState) -> Eye {
    // The front of the helmet, whose inside would be seen from its middle.
    let head = vec3(HEAD.x + 0.17, HEAD.y, HEAD.z + 0.02 - params.mass_height);
    let turn = chassis.orientation;
    Eye::new(
        chassis.position + turn.rotate(head),
        turn.rotate(vec3(1.0, 0.0, -0.08)),
        turn.rotate(vec3(0.0, 0.0, 1.0)),
        degrees(60.0),
    )
}

/// Straight down, with the direction of travel up.
pub(super) fn top(chassis: &ChassisState, follow: &Follow) -> Eye {
    let growth = growth(chassis);
    let ahead = follow.direction();
    let car = vec3(chassis.position.x, chassis.position.y, follow.height());
    let position = car + ahead * (4.0 + 14.0 * growth) + vec3(0.0, 0.0, 26.0 + 36.0 * growth);
    Eye::new(position, vec3(0.0, 0.0, -1.0), ahead, degrees(50.0))
}

pub(super) struct Lens {
    /// How far from the picture's middle, in halves of its width and height, a point is whose offset is as large as
    /// its depth.
    pub across: f64,
    pub upward: f64,
    /// The same in pixels, which are square.
    pub pixels: f64,
}

/// `field` is the angle from bottom to top for the usual window. A narrow one shows more above and below, so that
/// the car still fits, and a very wide one shows less, since the sides would be stretched.
pub(super) fn lens(field: f64, size: (u32, u32)) -> Lens {
    let width = size.0.max(1) as f64;
    let height = size.1.max(1) as f64;
    let shape = width / height;
    let usual = 1.0 / (0.5 * field).tan();
    let upward = usual * clamp(shape / 1.3, 0.0, 1.0) * (shape / 2.6).max(1.0);
    Lens { across: upward / shape, upward, pixels: 0.5 * height * upward }
}

pub(super) fn camera(eye: &Eye, lens: &Lens) -> Camera {
    let (x, y, z) = (eye.left * -lens.across, eye.up * -lens.upward, eye.forward);
    // The rows are x, y, depth and w. Depth is NEAR / w, so it is 1 at NEAR and 0 at infinity.
    #[rustfmt::skip]
    let view_projection = [
        x.x as f32, y.x as f32, 0.0, z.x as f32,
        x.y as f32, y.y as f32, 0.0, z.y as f32,
        x.z as f32, y.z as f32, 0.0, z.z as f32,
        0.0, 0.0, NEAR as f32, 0.0,
    ];
    Camera {
        view_projection,
        sun_direction: [SUN.x as f32, SUN.y as f32, SUN.z as f32],
        ambient: AMBIENT as f32,
        clear_colour: [SKY[0] as f32, SKY[1] as f32, SKY[2] as f32, 1.0],
    }
}
