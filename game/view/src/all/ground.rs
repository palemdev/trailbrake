//! The ground: a plain disc that goes with the camera, and lines that stand still on it.

use s2_math::{vec3, Vec3};
use tb_backend::LineVertex;

use super::camera::Eye;
use super::follow::smooth_step;
use super::mesh::{angles_of, Builder, Colour};
use super::pose::mix;
use super::{Shape, AMBIENT, SKY, SUN};

const ASPHALT: Colour = [0.150, 0.158, 0.165];
/// How much of the sky's colour the ground takes on at the horizon. Less than all of it, so that the horizon shows.
const HAZE: f64 = 0.62;
/// How far the haze takes to get two thirds as thick as it gets, in m.
const HAZE_DISTANCE: f64 = 350.0;

const RINGS: [f64; 11] = [0.0, 15.0, 40.0, 80.0, 150.0, 250.0, 400.0, 700.0, 1200.0, 3000.0, 20_000.0];
const SIDES: usize = 48;

pub(super) fn shape() -> Shape {
    let mut builder = Builder::new();
    let up = vec3(0.0, 0.0, 1.0);
    // The haze is in the colours, which the light then dims by this much.
    let light = AMBIENT + (1.0 - AMBIENT) * SUN.z;
    for i in 1..RINGS.len() {
        let (inner, outer) = (hazy(RINGS[i - 1], light), hazy(RINGS[i], light));
        for side in 0..SIDES {
            let (start, end) = angles_of(side, SIDES);
            let at = |radius: f64, angle: f64| vec3(radius * angle.cos(), radius * angle.sin(), 0.0);
            let a = builder.vertex(at(RINGS[i - 1], start), up, inner);
            let b = builder.vertex(at(RINGS[i], start), up, outer);
            let c = builder.vertex(at(RINGS[i], end), up, outer);
            let d = builder.vertex(at(RINGS[i - 1], end), up, inner);
            builder.joined(a, b, c, d);
        }
    }
    builder.finish()
}

fn hazy(distance: f64, light: f64) -> Colour {
    let share = HAZE * (1.0 - (-distance / HAZE_DISTANCE).exp());
    [
        mix(ASPHALT[0], SKY[0] / light, share),
        mix(ASPHALT[1], SKY[1] / light, share),
        mix(ASPHALT[2], SKY[2] / light, share),
    ]
}

struct Level {
    /// Between two lines, in m.
    step: f64,
    /// Every so many lines belong to the next level.
    skip: i64,
    opacity: f64,
}

/// The strongest first. Lines write their depth, so a faint one that comes first would cut gaps into a strong one.
const LEVELS: [Level; 3] = [
    Level { step: 50.0, skip: 0, opacity: 0.85 },
    Level { step: 10.0, skip: 5, opacity: 0.42 },
    Level { step: 2.0, skip: 5, opacity: 0.16 },
];

/// Lines fade out where neighbours would come nearer to each other than this. They are one pixel wide, so closer ones
/// would flicker.
const LEAST_PIXELS: f64 = 3.5;
/// The most lines to either side of the camera, for one level and direction.
const MOST_LINES: f64 = 90.0;
const PIECES: usize = 10;
const LINE: [f32; 3] = [0.85, 0.88, 0.92];

/// `pixels` is from the lens.
pub(super) fn grid(eye: &Eye, pixels: f64, velocity: Vec3) -> Vec<LineVertex> {
    let mut lines = Vec::new();
    let height = eye.position.z.max(0.1);
    let mut depth = Depth { pull: SHADOW_PULL, forward: eye.forward, per_metre: 1.0 / (pixels * height).max(1.0) };
    for level in &LEVELS {
        // Lines across the view are `pixels * height * step / distance^2` apart in the picture.
        let sight = (pixels * height * level.step / LEAST_PIXELS).sqrt();
        let reach = sight.min(level.step * MOST_LINES);
        let along_x = (vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), velocity.y);
        let along_y = (vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), velocity.x);
        // Those that the car crosses more slowly are the stronger ones.
        let is_x_first = velocity.y.abs() <= velocity.x.abs();
        for (across, along, speed) in if is_x_first { [along_x, along_y] } else { [along_y, along_x] } {
            let opacity = level.opacity * steadiness(speed, level.step);
            if opacity > 0.0 {
                let family = Family { across, along, reach, opacity, height };
                add_level(&mut lines, level, &family, &mut depth, eye.position.dot(across));
            }
        }
    }
    lines
}

/// Lines that pass by faster than half a step in each frame seem to go backwards, so they fade out before that. This
/// is for 60 frames per second.
fn steadiness(speed: f64, step: f64) -> f64 {
    let steps = speed.abs() / 60.0 / step;
    1.0 - smooth_step(0.2, 0.42, steps)
}

/// Lines of one level that go the same way.
struct Family {
    across: Vec3,
    along: Vec3,
    /// How far from the camera they end.
    reach: f64,
    opacity: f64,
    /// Of the camera.
    height: f64,
}

fn add_level(lines: &mut Vec<LineVertex>, level: &Level, family: &Family, depth: &mut Depth, eye: f64) {
    let first = ((eye - family.reach) / level.step).ceil();
    let count = (2.0 * family.reach / level.step) as usize + 1;
    // The strongest ones are three lines beside each other.
    let strands: &[f64] = if level.skip == 0 { &[0.0, -0.06, 0.06] } else { &[0.0] };
    for strand in strands {
        for i in 0..count {
            let number = first + i as f64;
            if level.skip == 0 || (number as i64) % level.skip != 0 {
                add_line(lines, family, depth, number * level.step - eye + strand);
            }
        }
        depth.pull += STRAND_PULL;
    }
}

/// `offset` is across, from the camera. The line is in pieces, and their ends are fixed to the camera too, so that
/// nothing moves along it.
fn add_line(lines: &mut Vec<LineVertex>, family: &Family, depth: &Depth, offset: f64) {
    let left = family.reach * family.reach - offset * offset;
    if !(left > 0.0) {
        return;
    }
    let half = left.sqrt();
    let end = |i: usize| {
        // Shorter pieces near the camera.
        let share = i as f64 / PIECES as f64 * 2.0 - 1.0;
        let distance = half * share * share.abs();
        let far = (distance * distance + offset * offset).sqrt() / family.reach;
        let alpha = family.opacity * (1.0 - smooth_step(0.25, 1.0, far));
        let place = family.across * offset + family.along * distance + vec3(0.0, 0.0, -family.height);
        let place = depth.pulled(place);
        LineVertex {
            position: [place.x as f32, place.y as f32, place.z as f32],
            colour: [LINE[0], LINE[1], LINE[2], alpha as f32],
        }
    };
    for i in 0..PIECES {
        lines.push(end(i));
        lines.push(end(i + 1));
    }
}

/// Clears the shadows, which lie on the ground.
const SHADOW_PULL: f64 = 0.006;
/// Each set of lines comes this much nearer than the last. Where two overlap at the same depth, rounding would
/// otherwise choose between them pixel by pixel.
const STRAND_PULL: f64 = 3e-5;

/// Pulls lines towards the camera so that the ground doesn't hide them. This moves nothing in the picture, but for
/// what is in front of what.
///
/// A line is a pixel wide, and the ground's depth changes within that pixel. So the line has to come nearer by as
/// much as the ground does from one row of pixels to the next, which is `depth^2 / (pixels * height)`.
struct Depth {
    pull: f64,
    forward: Vec3,
    per_metre: f64,
}

impl Depth {
    fn pulled(&self, place: Vec3) -> Vec3 {
        let depth = place.dot(self.forward).max(0.0);
        place * (1.0 / (1.0 + self.pull + depth * self.per_metre))
    }
}
