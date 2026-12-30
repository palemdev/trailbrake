//! What one picture is taken with: a camera, and for three monitors two more at the same place, each with a lens for where
//! its monitor stands. From the driver's seat, the world then runs on from one monitor to the next.
//!
//! Whatever there is to draw is listed once, with marks that say which of the pictures don't show it. `shared_out` then makes
//! a list for each of them. So a car or a tree across a frame has the same shape on both monitors.

use math::{clamp_finite, Vec3, LEFT};
use tb_types::{Draw, Side};

use super::camera::{self, Eye, Lens};
use super::headset::Eyes;
use super::scenery;

/// Three equal, flat monitors at the same height, whose frames touch, with the driver in front of the middle one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitors {
    /// Of each picture, in m.
    pub width: f64,
    /// Between a picture and the edge of its monitor, in m.
    pub frame: f64,
    /// From the driver's eyes to the middle monitor, in m.
    pub distance: f64,
    /// How far the side monitors are turned towards the driver, in rad: 0 is all in one plane.
    pub angle: f64,
    /// 1 is as real. Less shows more, as if the driver sat so many times as close.
    pub view: f64,
}

/// No picture looks further round than this, in degrees from straight ahead. The cabins of the cars are made for it.
const FURTHEST: f64 = 120.0;
/// The eyes count as no nearer than this, in widths of a monitor.
const NEAREST: f64 = 0.4;

/// The monitors as the lenses need them, in any one unit.
#[derive(Clone, Copy, Debug)]
struct Row {
    width: f64,
    frame: f64,
    /// From the eyes to the middle one.
    away: f64,
    angle: f64,
}

impl Row {
    /// How far the plane of a side monitor is from the eyes, and how far its picture's inner edge is outwards from the place of
    /// that plane that is nearest to them.
    fn side(&self, angle: f64) -> (f64, f64) {
        let hinge = 0.5 * self.width + self.frame;
        let (sine, cosine) = (angle.sin(), angle.cos());
        (hinge * sine + self.away * cosine, hinge * cosine - self.away * sine + self.frame)
    }

    /// The direction of the outermost edge, in rad from straight ahead.
    fn end(&self, angle: f64) -> f64 {
        let (depth, inner) = self.side(angle);
        angle + (inner + self.width).atan2(depth)
    }

    /// The same, turned in less if they would show what is too far round.
    fn limited(self) -> Row {
        let most = camera::degrees(FURTHEST);
        if self.end(self.angle) <= most {
            return self;
        }
        // Beyond 90 degrees, the edge only goes further round as the monitor turns in, so there is one place where it is at the
        // limit.
        let (mut low, mut high) = (0.0, self.angle);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if self.end(middle) <= most { low = middle } else { high = middle }
        }
        Row { angle: low, ..self }
    }
}

impl Monitors {
    fn row(&self) -> Row {
        let width = clamp_finite(self.width, 0.01, 100.0).max(0.01);
        let frame = clamp_finite(self.frame, 0.0, width);
        let view = clamp_finite(self.view, 0.01, 1.0).max(0.01);
        let away = clamp_finite(self.distance, 0.01, 1000.0) * view;
        Row { width, frame, away: away.max(NEAREST * width), angle: self.turned_in() }
    }

    fn turned_in(&self) -> f64 {
        clamp_finite(self.angle, 0.0, 0.5 * std::f64::consts::PI)
    }

    /// Whether the picture is as from further away than `distance` and `view` say, since the eyes would be too near.
    pub fn is_too_near(&self) -> bool {
        let Row { width, away, .. } = self.row();
        clamp_finite(self.distance, 0.01, 1000.0) * clamp_finite(self.view, 0.01, 1.0) < away - 1e-9 * width
    }

    /// The angle of the side pictures in rad. It is less than the monitors' if those would show what is too far round.
    pub fn shown_angle(&self) -> f64 {
        self.row().limited().angle
    }
}

/// In `Draw::flags`, while the lists of a picture are one: the left and the right side don't show it. They are bits that the
/// backend doesn't know, so `shared_out` has to take them away.
const NOT_BESIDE: [u32; 2] = [1 << 30, 1 << 31];
/// No picture shows it: it is there for its shadow at most.
pub(super) const NOWHERE: u32 = Draw::UNSEEN | NOT_BESIDE[0] | NOT_BESIDE[1];
/// Of all shadow maps.
const MAPS: u32 = Draw::MAPS[0] | Draw::MAPS[1] | Draw::MAPS[2] | Draw::MAPS[3];

/// The cameras of one picture.
pub(super) struct Views {
    pub eye: Eye,
    pub lens: Lens,
    /// Left and right. Their eyes are at the same place.
    sides: Option<[(Eye, Lens); 2]>,
    /// The lenses are those of real monitors, and none is there to bring something far away near.
    pub is_measured: bool,
    /// How far the two eyes of a headset are from `eye`, in m, or 0.
    apart: f64,
}

impl Views {
    pub fn one(eye: Eye, lens: Lens) -> Views {
        Views { eye, lens, sides: None, is_measured: false, apart: 0.0 }
    }

    /// For the two eyes of a headset. All that one of them sees is listed.
    pub fn worn(eyes: &Eyes) -> Views {
        Views { eye: eyes.middle, lens: eyes.lens, sides: None, is_measured: true, apart: eyes.apart }
    }

    /// `size` is that of the middle picture. The measures of the monitors count in full if it `is_measured`. If not, the middle
    /// one shows what the eye's own field says, and the sides go by that.
    pub fn three(eye: Eye, monitors: &Monitors, is_measured: bool, size: (u32, u32)) -> Views {
        let mut row = monitors.row();
        let mut lens = if is_measured {
            camera::lens_across(2.0 * row.away / row.width, size)
        } else {
            camera::lens(eye.field, size)
        };
        row.away = 0.5 * row.width * lens.across;
        let row = row.limited();
        let (depth, inner) = row.side(row.angle);
        let (from, to) = (inner / depth, (inner + row.width) / depth);
        let side = |sign: f64| {
            // `sign` is 1 on the right.
            let forward = (eye.forward * row.angle.cos() - eye.left * (sign * row.angle.sin())).normalized_or(eye.forward);
            let left = eye.up.cross(forward).normalized_or(LEFT);
            let across = 2.0 / (to - from);
            let shift = sign * (to + from) / (to - from);
            let mut lens = Lens { shift, ..camera::lens_across(across, size) };
            lens.near = near(from.abs().max(to.abs()), lens.upward);
            (Eye { forward, left, ..eye }, lens)
        };
        let sides = Some([side(-1.0), side(1.0)]);
        lens.near = near(1.0 / lens.across, lens.upward);
        Views { eye, lens, sides, is_measured, apart: 0.0 }
    }

    /// Whether more than one camera shows it.
    pub fn are_several(&self) -> bool {
        self.sides.is_some() || self.is_worn()
    }

    /// Whether they are the eyes of a headset.
    pub fn is_worn(&self) -> bool {
        self.apart > 0.0
    }

    /// How far any of the cameras is from `eye` at most, in m.
    pub fn apart(&self) -> f64 {
        self.apart
    }

    /// Who looks at the world, and by how many m more than it says each sees to all sides.
    pub fn onlookers(&self) -> impl Iterator<Item = (Eye, Lens, f64)> {
        let sides = self.sides.into_iter().flatten().map(|(eye, lens)| (eye, lens, 0.0));
        std::iter::once((self.eye, self.lens, self.apart)).chain(sides)
    }

    /// The marks for a ball round `place`, which is relative to the eye.
    pub fn hidden(&self, place: Vec3, radius: f64) -> u32 {
        let Some(sides) = &self.sides else {
            return if scenery::is_seen(&self.eye, &self.lens, place, radius + self.apart, place.length()) { 0 } else { NOWHERE };
        };
        let mut marks = 0;
        for ((eye, lens), mark) in [(&self.eye, &self.lens), (&sides[0].0, &sides[0].1), (&sides[1].0, &sides[1].1)]
            .into_iter()
            .zip([Draw::UNSEEN, NOT_BESIDE[0], NOT_BESIDE[1]])
        {
            // Far off the axis, a thing is larger in the picture than its distance says.
            if !scenery::is_seen(eye, lens, place, radius, place.dot(eye.forward).max(0.0)) {
                marks |= mark;
            }
        }
        marks
    }

    /// Takes the marks out of the list, and what is only for the sides. Gives the sides, and what they show.
    pub fn shared_out(&self, draws: &mut Vec<Draw>) -> (Vec<Side>, Vec<Draw>) {
        let mut sides = Vec::new();
        let mut side_draws = Vec::new();
        if let Some(views) = &self.sides {
            side_draws.reserve(draws.len());
            for ((eye, lens), mark) in views.iter().zip(NOT_BESIDE) {
                let before = side_draws.len();
                for draw in draws.iter().filter(|draw| draw.flags & mark == 0) {
                    side_draws.push(Draw { flags: draw.flags & !(NOWHERE | MAPS), ..*draw });
                }
                let view_projection = camera::matrix(eye, lens);
                sides.push(Side { view_projection, draws: (side_draws.len() - before) as u32 });
            }
            draws.retain(|draw| draw.flags & (Draw::UNSEEN | MAPS) != Draw::UNSEEN);
        }
        for draw in draws.iter_mut() {
            draw.flags &= !(NOT_BESIDE[0] | NOT_BESIDE[1]);
        }
        (sides, side_draws)
    }
}

/// The part of the window for all that isn't the world.
#[derive(Clone, Copy)]
pub struct Middle {
    /// In pixels.
    pub size: (u32, u32),
    /// How much of the window is on its left and on its right.
    pub beside: (u32, u32),
}

impl Middle {
    pub fn of(window: (u32, u32), has_three: bool) -> Middle {
        let (width, height) = window;
        if !has_three {
            return Middle { size: window, beside: (0, 0) };
        }
        let (from, to) = Side::edges(width);
        Middle { size: (to.saturating_sub(from).max(1), height), beside: (from, width.saturating_sub(to)) }
    }
}

/// How far ahead a picture begins, in m, so that also in its corners nothing is missing that is further away than usual.
/// The corner is so far beside the axis and above it, by its depth.
fn near(beside: f64, upward: f64) -> f64 {
    let above = 1.0 / upward.max(1e-6);
    camera::NEAR / (1.0 + beside * beside + above * above).sqrt()
}
