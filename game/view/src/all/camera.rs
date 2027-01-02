//! Where the camera is, and its matrix.

use math::{clamp, vec3, Mat4, Vec3, FORWARD, LEFT, UP, ZERO};
use tb_types::{Body, Camera, Light, Road};

use super::car::Places;
use super::feel::Feel;
use super::follow::Follow;
use super::site::Site;
use super::Tripod;

/// Nothing nearer is drawn, in m. There is no far limit.
pub(super) const NEAR: f64 = 0.1;
/// The camera never comes nearer to the ground.
const LEAST_HEIGHT: f64 = 0.3;

/// A camera in the world. Its three directions are unit vectors at right angles.
#[derive(Clone, Copy)]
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
    pub(super) fn new(position: Vec3, ground: f64, forward: Vec3, up: Vec3, field: f64) -> Eye {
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

pub(super) fn degrees(angle: f64) -> f64 {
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

/// How the player has set up the view from the cockpit on a monitor.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    /// How far it is from the driver's, forward and up, in m.
    pub forward: f64,
    pub up: f64,
    /// The angle from the picture's bottom to its top at rest, in degrees.
    pub field: f64,
}

impl Seat {
    pub const STANDARD: Seat = Seat { forward: 0.0, up: 0.0, field: 56.0 };
}

/// From the driver's eyes.
pub(super) fn cockpit<R: Road>(places: &Places, body: &Body, feel: &Feel, site: &Site<R>, seat: &Seat) -> Eye {
    onboard(places.eye + feel.head + vec3(seat.forward, 0.0, seat.up), 0.085, seat.field, body, site)
}

/// Nothing nearer than this is drawn in the cockpit, in m: a high seat is close to the roof, and the corners of a wide
/// field would look through it.
const COCKPIT_NEAR: f64 = 0.03;

/// As `lens`, for the cockpit.
pub(super) fn cockpit_lens(field: f64, size: (u32, u32)) -> Lens {
    Lens { near: COCKPIT_NEAR, ..lens(field, size) }
}

/// From above the bonnet.
pub(super) fn bonnet<R: Road>(places: &Places, body: &Body, site: &Site<R>) -> Eye {
    onboard(places.bonnet_camera, 0.075, 58.0, body, site)
}

/// From this place in the car, looking `down` by so much for each m ahead. It is fixed to the body, so it rolls and pitches
/// with it.
fn onboard<R: Road>(place: Vec3, down: f64, field: f64, body: &Body, site: &Site<R>) -> Eye {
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

/// Behind the driver's head in the middle of the car, looking back. It is fixed to the body.
pub(super) fn backward<R: Road>(places: &Places, body: &Body, site: &Site<R>) -> Eye {
    let turn = body.orientation;
    let position = body.position + turn.rotate(vec3(places.eye.x, 0.0, places.eye.z));
    // A little down, so that the horizon is above the middle. The angle isn't used: a mirror has a lens of its own.
    Eye::new(position, site.height(position), turn.rotate(vec3(-1.0, 0.0, -0.03)), turn.rotate(UP), degrees(15.0))
}

#[derive(Clone, Copy)]
pub(super) struct Lens {
    /// How far from the picture's middle, in halves of its width and height, a point is whose offset is as large as
    /// its depth.
    pub across: f64,
    pub upward: f64,
    /// The same in pixels, which are square.
    pub pixels: f64,
    /// How far the picture's middle is to the right of what is straight ahead, in halves of its width.
    pub shift: f64,
    /// How far it is above that, in halves of its height.
    pub rise: f64,
    /// Nothing nearer is drawn, in m.
    pub near: f64,
}

/// `field` is the angle from bottom to top for the usual window. A narrow one shows more above and below, so that
/// the car still fits, and a very wide one shows less, since the sides would be stretched.
pub(super) fn lens(field: f64, size: (u32, u32)) -> Lens {
    let width = size.0.max(1) as f64;
    let height = size.1.max(1) as f64;
    let shape = width / height;
    let usual = 1.0 / (0.5 * field).tan();
    let upward = usual * clamp(shape / 1.3, 0.0, 1.0) * (shape / 2.6).max(1.0);
    Lens { across: upward / shape, upward, pixels: 0.5 * height * upward, shift: 0.0, rise: 0.0, near: NEAR }
}

/// The same for a picture whose width is known, as `Lens::across`.
pub(super) fn lens_across(across: f64, size: (u32, u32)) -> Lens {
    let width = size.0.max(1) as f64;
    let height = size.1.max(1) as f64;
    Lens { across, upward: across * width / height, pixels: 0.5 * width * across, shift: 0.0, rise: 0.0, near: NEAR }
}

/// The angle from the left to the right side of the mirror's image.
const MIRROR_FIELD: f64 = 60.0;

/// For an image of the mirror's size, whatever its shape is.
pub(super) fn mirror_lens(size: (u32, u32)) -> Lens {
    lens_across(1.0 / degrees(0.5 * MIRROR_FIELD).tan(), size)
}

/// From the world's axes with the eye at the origin to the picture.
pub(super) fn matrix(eye: &Eye, lens: &Lens) -> [f32; 16] {
    matrix_at(eye, lens, ZERO)
}

/// The same with the eye at `place` from the origin.
pub(super) fn matrix_at(eye: &Eye, lens: &Lens, place: Vec3) -> [f32; 16] {
    let x = eye.left * -lens.across - eye.forward * lens.shift;
    let y = eye.up * -lens.upward + eye.forward * lens.rise;
    let z = eye.forward;
    // The rows are x, y, depth and w. Depth is `near / w`, so it is 1 there and 0 at infinity.
    let matrix = Mat4 {
        columns: [
            [x.x, y.x, 0.0, z.x],
            [x.y, y.y, 0.0, z.y],
            [x.z, y.z, 0.0, z.z],
            [0.0 - x.dot(place), 0.0 - y.dot(place), lens.near, 0.0 - z.dot(place)],
        ],
    };
    matrix.to_f32()
}

pub(super) fn camera(eye: &Eye, lens: &Lens, light: Light) -> Camera {
    let [red, green, blue] = light.horizon;
    Camera { view_projection: matrix(eye, lens), clear_colour: [red, green, blue, 1.0], light }
}
