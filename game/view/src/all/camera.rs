//! Where the camera is, and its matrix.

use math::{clamp, vec3, Mat4, Vec3, FORWARD, LEFT, UP};
use tb_types::{Body, Camera, CarInfo, Road};

use super::cabin;
use super::feel::Feel;
use super::follow::Follow;
use super::site::Site;
use super::sky::{HAZE_DENSITY, HORIZON};
use super::{Tripod, AMBIENT, SUN};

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
    /// `up` only has to point roughly up. It can't be along `forward`. `ground` is the ground's height here.
    fn new(position: Vec3, ground: f64, forward: Vec3, up: Vec3, field: f64) -> Eye {
        let position = vec3(position.x, position.y, position.z.max(ground + LEAST_HEIGHT));
        let forward = forward.normalized_or(FORWARD);
        let left = up.cross(forward).normalized_or(LEFT);
        Eye { position, forward, left, up: forward.cross(left), field }
    }
}

/// From 0 at rest towards 1, and 0.5 at 40 m/s.
fn growth(body: &Body) -> f64 {
    let speed = body.velocity.length();
    speed / (speed + 40.0)
}

fn degrees(angle: f64) -> f64 {
    angle * std::f64::consts::PI / 180.0
}

/// Behind the car and above it, looking a little ahead of it. It goes up and down hills with the road, leans with a
/// part of its banking, and slides along walls.
pub(super) fn chase<R: Road>(body: &Body, follow: &Follow, feel: &Feel, site: &Site<R>) -> Eye {
    let growth = growth(body);
    let level = follow.direction();
    let ahead = level + UP * follow.climb(level);
    let car = vec3(body.position.x, body.position.y, follow.height());
    let wanted = car - ahead * (5.1 + 1.2 * growth) + UP * (1.55 + feel.heave);
    let position = site.out_of_walls(car, wanted);
    let looked_at = car + ahead * 5.0 + UP * 0.25;
    let side = UP.cross(level);
    let lean = BANK_SHARE * follow.climb(side) + feel.roll;
    let up = UP - side * lean;
    Eye::new(position, site.height(position), looked_at - position, up, degrees(50.0 + 16.0 * growth))
}

/// How much of the road's banking the chase camera leans by.
const BANK_SHARE: f64 = 0.5;

/// From the driver's eyes, or from above the bonnet if `is_outside`. It is fixed to the body, so it rolls and pitches
/// with it.
pub(super) fn onboard<R: Road>(car: &CarInfo, body: &Body, feel: &Feel, site: &Site<R>, is_outside: bool) -> Eye {
    let (place, down, field) = if is_outside {
        (vec3(car.front.position - 0.42, 0.0, 1.00 - car.mass_height), 0.075, 58.0)
    } else {
        (cabin::EYES + feel.head - vec3(0.0, 0.0, car.mass_height), 0.085, 56.0)
    };
    let turn = body.orientation;
    let position = body.position + turn.rotate(place);
    Eye::new(
        position,
        site.height(position),
        turn.rotate(vec3(1.0, 0.0, -down)),
        turn.rotate(UP),
        degrees(field + 8.0 * growth(body)),
    )
}

/// Straight down, with the direction of travel up.
pub(super) fn top<R: Road>(body: &Body, follow: &Follow, site: &Site<R>) -> Eye {
    let growth = growth(body);
    let ahead = follow.direction();
    let car = vec3(body.position.x, body.position.y, follow.height());
    let position = car + ahead * (4.0 + 14.0 * growth) + vec3(0.0, 0.0, 26.0 + 36.0 * growth);
    Eye::new(position, site.height(position), vec3(0.0, 0.0, -1.0), ahead, degrees(50.0))
}

/// Where the tripod is, which goes with the car.
pub(super) fn standing<R: Road>(tripod: &Tripod, body: &Body, site: &Site<R>) -> Eye {
    let turn = body.orientation;
    let position = body.position + turn.rotate(tripod.eye);
    let forward = turn.rotate(tripod.target - tripod.eye);
    Eye::new(position, site.height(position), forward, turn.rotate(UP), degrees(tripod.field))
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
    let view_projection = Mat4 {
        columns: [
            [x.x, y.x, 0.0, z.x],
            [x.y, y.y, 0.0, z.y],
            [x.z, y.z, 0.0, z.z],
            [0.0, 0.0, NEAR, 0.0],
        ],
    };
    Camera {
        view_projection: view_projection.to_f32(),
        sun_direction: [SUN.x as f32, SUN.y as f32, SUN.z as f32],
        ambient: AMBIENT as f32,
        clear_colour: [HORIZON[0] as f32, HORIZON[1] as f32, HORIZON[2] as f32, 1.0],
        haze_colour: HORIZON.map(|part| part as f32),
        haze_density: HAZE_DENSITY as f32,
    }
}
