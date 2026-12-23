//! What is far away: the sky, hills on the horizon, and the land around the scenery. It all goes with the camera.
//!
//! The sky's colours are in its vertices and don't depend on the light.

use math::{smooth_step, vec3, Vec3};
use tb_types::{Finish, Material, Shape};

use super::mesh::{angles_of, Builder};
use super::SUN;

/// Where everything ends in the distance, and what the haze looks like.
pub(super) const HORIZON: Finish = Finish::new(Material::Glow, [0.56, 0.69, 0.82]);
/// For each metre. The land has it in its own colours, and the shader adds it to everything nearer.
pub(super) const HAZE_DENSITY: f64 = 1.0 / 4000.0;
const MIDDLE: Finish = Finish::new(Material::Glow, [0.215, 0.42, 0.74]);
const ZENITH: Finish = Finish::new(Material::Glow, [0.070, 0.18, 0.47]);
const WARMTH: [f64; 3] = [0.42, 0.30, 0.14];
const SUN_COLOUR: Finish = Finish::new(Material::Glow, [3.0, 2.9, 2.6]);
const GRASS: Finish = Finish::new(Material::Grass, [0.062, 0.112, 0.030]);
/// What the grass turns into further away.
const FOREST: Finish = Finish::new(Material::Grass, [0.030, 0.062, 0.026]);
const FAR_HILLS: Finish = Finish::new(Material::Glow, [0.31, 0.43, 0.57]);
const NEAR_HILLS: Finish = Finish::new(Material::Glow, [0.135, 0.225, 0.255]);

/// The radius of the sky in m, and those of the hills in front of it.
const FAR: f64 = 40_000.0;
const HILLS: f64 = 15_000.0;
/// The land's edge, which is behind the foot of the hills.
const LAND: f64 = 20_000.0;
const SIDES: usize = 64;

/// `share` of the haze's colour in `colour`.
pub(super) fn hazy(finish: Finish, share: f64) -> Finish {
    finish.mixed(HORIZON, share)
}

/// The sky in a direction of length 1.
fn colour_of(direction: Vec3) -> Finish {
    let up = direction.z.max(0.0);
    let clear = 1.0 - (-7.0 * up).exp();
    let sky = HORIZON.mixed(MIDDLE, clear).mixed(ZENITH, smooth_step(0.05, 1.0, up));
    // Brighter and warmer around the sun.
    let near = direction.dot(SUN).max(0.0);
    let (wide, close) = (near * near * near * near, near.powi(40));
    let glow = 0.22 * wide + 0.9 * close;
    let [red, green, blue] = sky.colour;
    Finish { colour: [red + glow * WARMTH[0], green + glow * WARMTH[1], blue + glow * WARMTH[2]], ..sky }
}

fn direction(angle: f64, height: f64) -> Vec3 {
    vec3(angle.cos() * height.cos(), angle.sin() * height.cos(), height.sin())
}

pub(super) fn sky() -> Shape {
    let mut builder = Builder::new();
    builder.is_lit = false;
    // In degrees above the horizon.
    let heights = [-4.0, 0.0, 1.5, 3.0, 5.0, 8.0, 12.0, 17.0, 23.0, 29.0, 35.0, 41.0, 47.0, 54.0, 62.0, 72.0, 82.0, 90.0f64];
    let mut before: Vec<u32> = Vec::new();
    for height in heights {
        let mut row = Vec::new();
        for i in 0..SIDES {
            let out = direction(angles_of(i, SIDES).0, height.to_radians());
            row.push(builder.vertex(out * FAR, -out, colour_of(out)));
        }
        join(&mut builder, &before, &row);
        before = row;
    }
    // The sun, a little larger than the real one, with a bright rim.
    let across = vec3(-SUN.y, SUN.x, 0.0).normalized_or(vec3(1.0, 0.0, 0.0));
    let up = SUN.cross(across);
    let mut before: Vec<u32> = Vec::new();
    for (size, share) in [(0.0, 0.0), (0.0075, 0.0), (0.011, 0.75), (0.028, 0.93), (0.055, 1.0)] {
        let mut row = Vec::new();
        for i in 0..24 {
            let angle = angles_of(i, 24).0;
            let out = (SUN + across * (size * angle.cos()) + up * (size * angle.sin())).normalized_or(SUN);
            row.push(builder.vertex(out * (0.9 * FAR), -out, SUN_COLOUR.mixed(colour_of(out), share)));
        }
        join(&mut builder, &before, &row);
        before = row;
    }
    builder.finish()
}

/// A ring of cells between two rows round the camera.
fn join(builder: &mut Builder, before: &[u32], row: &[u32]) {
    for i in 0..before.len().min(row.len()) {
        let next = (i + 1) % before.len();
        builder.joined(before[i], before[next], row[next], row[i]);
    }
}

/// Grass that fades into the haze, and two rows of hills.
pub(super) fn land() -> Shape {
    let mut builder = Builder::new();
    builder.is_lit = false;
    let mut before: Vec<u32> = Vec::new();
    for radius in [0.0, 60.0, 150.0, 300.0, 500.0, 800.0, 1200.0, 2000.0, 3500.0, 7000.0, LAND] {
        let finish = hazy(GRASS.mixed(FOREST, smooth_step(100.0, 700.0, radius)), haze(radius));
        let mut row = Vec::new();
        for i in 0..SIDES {
            row.push(builder.vertex(direction(angles_of(i, SIDES).0, 0.0) * radius, vec3(0.0, 0.0, 1.0), finish));
        }
        join(&mut builder, &before, &row);
        before = row;
    }
    hills(&mut builder, HILLS, 0.040, 3.0, FAR_HILLS);
    hills(&mut builder, 0.9 * HILLS, 0.019, 7.0, NEAR_HILLS);
    builder.finish()
}

/// How much of the haze's colour something takes on at a distance in m.
fn haze(distance: f64) -> f64 {
    1.0 - (-distance * HAZE_DENSITY).exp()
}

/// A wavy ring, as high as `height` times its radius. `waves` go once round the horizon.
fn hills(builder: &mut Builder, radius: f64, height: f64, waves: f64, finish: Finish) {
    const PARTS: usize = 160;
    let (mut foot, mut top) = (Vec::new(), Vec::new());
    for i in 0..PARTS {
        let angle = angles_of(i, PARTS).0;
        let wave = 0.55 + 0.25 * (waves * angle + 1.0).sin() + 0.14 * ((2.3 * waves).round() * angle + 2.0).sin()
            + 0.06 * ((5.7 * waves).round() * angle).sin();
        let out = direction(angle, 0.0) * radius;
        foot.push(builder.vertex(out - vec3(0.0, 0.0, 0.004 * radius), -out, hazy(finish, 0.35)));
        top.push(builder.vertex(out + vec3(0.0, 0.0, height * wave * radius), -out, finish));
    }
    join(builder, &foot, &top);
}
