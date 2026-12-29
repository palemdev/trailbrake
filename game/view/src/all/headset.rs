//! What a headset shows: from the driver's seat or the bonnet, the world for each eye, with a pane like glass before it that has
//! the displays and the pages. Every other camera is on a big screen instead, since it moves by itself, and that makes people
//! sick.
//!
//! The seat goes with the car, and the headset says where the eyes are from there. Whoever sits feels no kerbs, so the seat
//! follows the car's nodding, rolling and heaving a little later than the car itself. It turns with the car at once. The player
//! may also have it level, so that the horizon stays and the car tilts around them.

use math::{clamp, vec3, Mat3, Mat4, Quat, Vec3, IDENTITY, LEFT, UP};
use tb_types::{Body, EyeView, HeadEye, Headset};

use super::camera::{self, Eye, Lens};
use super::follow::Spring;

/// The size of the pane in pixels. All that is on it is laid out as in a window of this size.
pub const PANE: (u32, u32) = (1920, 1080);

/// Where it is from the seat, in m.
struct Pane {
    ahead: f64,
    width: f64,
    /// Of its upper edge.
    top: f64,
}

/// Its lower edge is just above the dashboard, since it lies over everything, also over what is nearer. With a level seat that
/// is so on a level road.
const IN_CAR: Pane = Pane { ahead: 1.0, width: 1.2, top: 0.375 };
const SCREEN: Pane = Pane { ahead: 2.0, width: 2.4, top: 0.675 };

/// How the seat goes with the car.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sway {
    /// It leaves out the short jolts.
    Calm,
    /// It is fixed to the car.
    Car,
    /// It leaves out the jolts and stays level.
    Level,
}

/// How the player has set up the car's inside for the headset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    /// How far the seat is from the driver's, forward and up, in m.
    pub forward: f64,
    pub up: f64,
    /// Of the pane, with 1 as it comes. It looks as large at any distance, which is in m.
    pub size: f64,
    pub distance: f64,
    /// How much higher it is, in m at a distance of 1 m.
    pub height: f64,
    pub sway: Sway,
}

impl Fit {
    pub const STANDARD: Fit = Fit { forward: 0.0, up: 0.0, size: 1.0, distance: 1.0, height: 0.0, sway: Sway::Calm };

    /// The lower edge stays above the dashboard, whatever the size is.
    fn pane(&self) -> Pane {
        let tall = IN_CAR.width * PANE.1 as f64 / PANE.0 as f64;
        let top = IN_CAR.top + tall * (self.size - 1.0) + self.height;
        let far = self.distance;
        Pane { ahead: IN_CAR.ahead * far, width: IN_CAR.width * self.size * far, top: top * far }
    }
}

impl Pane {
    /// From (0, 0) at its top left corner to (1, 1), to the seat.
    fn matrix(&self) -> [f32; 16] {
        let height = self.width * PANE.1 as f64 / PANE.0 as f64;
        let columns = [
            [0.0, -self.width, 0.0, 0.0],
            [0.0, 0.0, -height, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [self.ahead, 0.5 * self.width, self.top, 1.0],
        ];
        Mat4 { columns }.to_f32()
    }
}

/// What the headset says about whoever wears it.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// The left one and the right one.
    pub eyes: [HeadEye; 2],
    /// Of the picture for each eye, in pixels.
    pub size: (u32, u32),
}

/// Nothing nearer is drawn, in m. One can lean towards the dashboard.
const NEAR: f64 = 0.03;
/// No eye looks further to a side than this, as a tangent.
const WIDEST: f64 = 20.0;

/// The two eyes in the world.
#[derive(Clone, Copy)]
pub(super) struct Eyes {
    /// In the middle between them, with a lens that sees all that either of them sees.
    pub middle: Eye,
    pub lens: Lens,
    /// How far each is from the middle, in m.
    pub apart: f64,
    each: [(Eye, Lens); 2],
    seat: (Vec3, Quat),
}

fn quat_of(turn: [f32; 4]) -> Quat {
    let [x, y, z, w] = turn.map(|part| part as f64);
    Quat { w, x, y, z }.normalized()
}

/// Forward, left and up of a rotation.
fn axes_of(turn: Quat) -> [Vec3; 3] {
    [turn.rotate(math::FORWARD), turn.rotate(LEFT), turn.rotate(UP)]
}

fn eye_at(position: Vec3, turn: Quat) -> Eye {
    let [forward, left, up] = axes_of(turn);
    Eye { position, forward, left, up, field: 0.0 }
}

/// The lens that sees so far to the left, to the right, up and down, as tangents.
fn lens_of(sides: [f64; 4], pixels: f64) -> Lens {
    let [left, right, up, down] = sides;
    let across = 2.0 / (left + right).max(1e-3);
    let upward = 2.0 / (up + down).max(1e-3);
    Lens { across, upward, pixels, shift: right * across - 1.0, rise: up * upward - 1.0, near: NEAR }
}

impl Eyes {
    /// `seat` is its place and its rotation in the world.
    pub fn new(head: &Head, seat: (Vec3, Quat)) -> Eyes {
        let (place, turn) = seat;
        let turns = head.eyes.map(|eye| turn.times(quat_of(eye.turn)));
        let places = head.eyes.map(|eye| {
            let [x, y, z] = eye.place.map(|part| part as f64);
            place + turn.rotate(vec3(x, y, z))
        });
        let middle = eye_at(places[0].blend(places[1], 0.5), turns[0].blend(turns[1], 0.5));
        let half = 0.5 * head.size.0.max(1) as f64;
        let mut sides = [-WIDEST; 4];
        let mut pixels: f64 = 0.0;
        let each = [0, 1].map(|i| {
            let eye = eye_at(places[i], turns[i]);
            let own = head.eyes[i].sides.map(|side| clamp(side as f64, -WIDEST, WIDEST));
            let [left, right, up, down] = own;
            // Where the corners of its picture are, as the one in the middle would see them if they were far away.
            for (beside, above) in [(left, up), (-right, up), (left, -down), (-right, -down)] {
                let way = eye.forward + eye.left * beside + eye.up * above;
                let ahead = way.dot(middle.forward).max(1e-6);
                let (beside, above) = (way.dot(middle.left) / ahead, way.dot(middle.up) / ahead);
                for (side, reach) in sides.iter_mut().zip([beside, -beside, above, -above]) {
                    *side = side.max(reach.min(WIDEST));
                }
            }
            let across = 2.0 / (left + right).max(1e-3);
            pixels = pixels.max(half * across);
            (eye, lens_of(own, half * across))
        });
        // Never quite 0, which stands for no headset.
        let apart = (places[0] - middle.position).length().max(1e-6);
        Eyes { middle, lens: lens_of(sides, pixels), apart, each, seat }
    }

    /// For the picture whose camera is in the middle.
    pub fn headset(&self, fit: &Fit) -> Headset {
        let eyes = self.each.map(|(eye, lens)| {
            let place = eye.position - self.middle.position;
            EyeView { view_projection: camera::matrix_at(&eye, &lens, place), place: [place.x as f32, place.y as f32, place.z as f32] }
        });
        let (place, turn) = self.seat;
        let seat = Mat4::of(&Mat3::of(turn, vec3(1.0, 1.0, 1.0)), place - self.middle.position).to_f32();
        Headset { eyes, seat, pane: fit.pane().matrix(), pane_width: PANE.0, pane_height: PANE.1, flags: 0 }
    }
}

/// The whole picture on a big screen, for any camera that isn't in the car, or for a picture without the world.
pub fn screen_of(size: (u32, u32)) -> Headset {
    let seat = Mat4::of(&Mat3::of(IDENTITY, vec3(1.0, 1.0, 1.0)), math::ZERO).to_f32();
    Headset { seat, pane: SCREEN.matrix(), pane_width: size.0, pane_height: size.1, flags: Headset::HAS_WORLD, ..Headset::NONE }
}

/// How fast the seat follows the car's body, per second. Of what shakes it ten times a second, a fifth is left.
const RATE: f64 = 6.0;
/// The seat is never further off than this, in rad and in m, so that the head stays out of the dashboard, and whoever is in a car
/// that rolls over goes with it. A level seat turns further, by `levelled`, but only about the driver's eyes.
const MOST_TILT: f64 = 3.0 * std::f64::consts::PI / 180.0;
const MOST_HEAVE: f64 = 0.03;

/// How far the seat is behind the body.
#[derive(Clone, Copy, Debug)]
pub(super) struct Calm {
    epoch: u64,
    /// Where in the body the seat is.
    place: Vec3,
    /// The body when this was worked out: its rotation, and how high the seat's place was.
    turn: Quat,
    height: f64,
    /// About the body's forward axis and its left one, in rad. All three have their targets at 0: what is left is the way that the
    /// seat still has to go.
    tilt: [Spring; 2],
    heave: Spring,
}

impl Calm {
    /// Where the seat is in the world, and its rotation, with the car at `body`.
    pub fn seat(&self, body: &Body) -> (Vec3, Quat) {
        let place = body.position + body.orientation.rotate(self.place) + UP * self.heave.value;
        let lean = vec3(self.tilt[0].value, self.tilt[1].value, 0.0);
        let angle = lean.length();
        let turn = if angle > 1e-12 { Quat::about(lean * (1.0 / angle), angle) } else { IDENTITY };
        (place, body.orientation.times(turn))
    }
}

/// Up to this tilt, in rad, a level seat is quite level. No road is as steep.
const LEVEL_TILT: f64 = 25.0 * std::f64::consts::PI / 180.0;
/// From here on it isn't levelled at all.
const LOOSE_TILT: f64 = 0.5 * std::f64::consts::PI;

/// A seat's rotation with the horizon level, by the shortest way, which leaves where it faces. The seat's place stays, so the
/// eyes are where they are in the car. In a car that rolls over the seat goes back to the car, without a jump: upside down, no
/// way to the level is the shortest.
pub(super) fn levelled(turn: Quat) -> Quat {
    let up = turn.rotate(UP);
    let axis = up.cross(UP);
    let sine = axis.length();
    if !(sine > 1e-12) {
        return turn;
    }
    let tilt = sine.atan2(up.z);
    let back = if tilt > LEVEL_TILT { LEVEL_TILT * ((LOOSE_TILT - tilt) / (LOOSE_TILT - LEVEL_TILT)).max(0.0) } else { tilt };
    Quat::about(axis * (1.0 / sine), back).times(turn)
}

/// `before` counts only if it is of the same epoch and of the same place in the car.
pub(super) fn advance(before: &Option<Calm>, epoch: u64, place: Vec3, body: &Body, seconds: f64) -> Calm {
    let turn = body.orientation;
    let height = body.position.z + turn.rotate(place).z;
    let still = Spring::at(0.0);
    let old = match before {
        Some(old) if old.epoch == epoch && old.place == place => old,
        _ => return Calm { epoch, place, turn, height, tilt: [still; 2], heave: still },
    };
    if !(seconds > 1e-6) {
        // The next picture covers this one.
        return *old;
    }
    // How the body has turned since, about its own axes. It is little from one picture to the next.
    let step = old.turn.inverse().times(turn);
    let sign = if step.w < 0.0 { -2.0 } else { 2.0 };
    let tilt = [follow(&old.tilt[0], step.x * sign, seconds), follow(&old.tilt[1], step.y * sign, seconds)];
    // Both together aren't too far either.
    let far = (tilt[0].value * tilt[0].value + tilt[1].value * tilt[1].value).sqrt();
    let tilt = tilt.map(|spring| kept(spring, if far > MOST_TILT { MOST_TILT / far } else { 1.0 }));
    let heave = follow(&old.heave, height - old.height, seconds);
    let far = heave.value.abs();
    let heave = kept(heave, if far > MOST_HEAVE { MOST_HEAVE / far } else { 1.0 });
    Calm { epoch, place, turn, height, tilt, heave }
}

/// The body has moved by `step`. The numbers stay small, however far it goes.
fn follow(spring: &Spring, step: f64, seconds: f64) -> Spring {
    let next = spring.advanced(step, RATE, seconds);
    Spring { value: next.value - step, target: 0.0, ..next }
}

/// Where the seat is dragged along, it has no speed of its own that would throw it beyond afterwards.
fn kept(spring: Spring, share: f64) -> Spring {
    Spring { value: spring.value * share, ..spring }
}
