//! What is far away: the sky, hills on the horizon, and the land around the scenery. It all goes with the camera.

use math::{smooth_step, vec3, Vec3, UP};
use tb_types::{Finish, Material, Shape};

use super::mesh::{angles_of, Builder};

/// The shader paints it, by the direction.
const SKY: Finish = Finish::new(Material::Sky, [0.0; 3]);
const GRASS: Finish = Finish::new(Material::Grass, [0.062, 0.112, 0.030]);
/// What the grass turns into further away.
const FOREST: Finish = Finish::new(Material::Grass, [0.030, 0.062, 0.026]);
/// The haze at the foot of the hills.
const FOOT: Finish = Finish::new(Material::Glow, [0.56, 0.69, 0.82]);
const FAR_HILLS: Finish = Finish::new(Material::Glow, [0.31, 0.43, 0.57]);
const NEAR_HILLS: Finish = Finish::new(Material::Glow, [0.135, 0.225, 0.255]);

/// The radius of the sky in m, and those of the hills in front of it.
const FAR: f64 = 40_000.0;
const HILLS: f64 = 15_000.0;
/// The land's edge, which is behind the foot of the hills.
const LAND: f64 = 20_000.0;
/// Two rows of forest that hide where the land pales in the haze: how far, how high, and their colours in that haze. Both
/// are further away than any scenery.
const WOODS: [(f64, f64, Finish); 2] = [
    (6000.0, 75.0, Finish::new(Material::Glow, [0.135, 0.215, 0.225])),
    (2600.0, 22.0, Finish::new(Material::Glow, [0.085, 0.150, 0.125])),
];
const SIDES: usize = 64;

fn direction(angle: f64, height: f64) -> Vec3 {
    vec3(angle.cos() * height.cos(), angle.sin() * height.cos(), height.sin())
}

pub(super) fn sky() -> Shape {
    let mut builder = Builder::new();
    let mut before: Vec<u32> = Vec::new();
    for height in [-0.1, 0.4, 0.9, 1.3, 0.5 * std::f64::consts::PI] {
        let mut row = Vec::new();
        for i in 0..SIDES {
            let out = direction(angles_of(i, SIDES).0, height);
            row.push(builder.vertex(out * FAR, -out, SKY));
        }
        join(&mut builder, &before, &row);
        before = row;
    }
    builder.finish()
}

/// A ring of cells between two rows round the camera, which sees them from inside or from above.
fn join(builder: &mut Builder, before: &[u32], row: &[u32]) {
    for i in 0..before.len().min(row.len()) {
        let next = (i + 1) % before.len();
        builder.joined(before[i], row[i], row[next], before[next]);
    }
}

/// Grass, a forest far away, and two rows of hills, whose haze is in their own colours.
pub(super) fn land() -> Shape {
    let mut builder = Builder::new();
    let mut before: Vec<u32> = Vec::new();
    for radius in [0.0, 60.0, 150.0, 300.0, 500.0, 800.0, 1200.0, 2000.0, 3500.0, 7000.0, LAND] {
        let finish = GRASS.mixed(FOREST, smooth_step(100.0, 700.0, radius));
        let mut row = Vec::new();
        for i in 0..SIDES {
            row.push(builder.vertex(direction(angles_of(i, SIDES).0, 0.0) * radius, UP, finish));
        }
        join(&mut builder, &before, &row);
        before = row;
    }
    for (radius, height, finish) in WOODS {
        woods(&mut builder, radius, height, finish);
    }
    hills(&mut builder, HILLS, 0.040, 3.0, FAR_HILLS);
    hills(&mut builder, 0.9 * HILLS, 0.019, 7.0, NEAR_HILLS);
    builder.finish()
}

/// A ring of tree tops, about as high as `height` in m. Its foot is below the land, wherever the camera is.
fn woods(builder: &mut Builder, radius: f64, height: f64, finish: Finish) {
    const PARTS: usize = 720;
    let (mut foot, mut top) = (Vec::new(), Vec::new());
    for i in 0..PARTS {
        let angle = angles_of(i, PARTS).0;
        // Waves that don't fit each other, so that no pattern shows. All go round in whole numbers.
        let slow = 0.6 * (5.0 * angle + 0.001 * radius).sin() + 0.4 * (13.0 * angle + 1.0).sin();
        let quick = 0.5 * (97.0 * angle).sin() + 0.5 * (211.0 * angle + 2.0).sin();
        let out = direction(angle, 0.0);
        foot.push(builder.vertex(out * radius - UP * 40.0, -out, finish));
        top.push(builder.vertex(out * radius + UP * (height * (1.0 + 0.16 * slow) + 2.2 * quick), -out, finish));
    }
    join(builder, &foot, &top);
}

/// A wavy ring, as high as `height` times its radius. `waves` go once round the horizon.
fn hills(builder: &mut Builder, radius: f64, height: f64, waves: f64, finish: Finish) {
    const PARTS: usize = 160;
    let (mut foot, mut top) = (Vec::new(), Vec::new());
    for i in 0..PARTS {
        let angle = angles_of(i, PARTS).0;
        let wave = 0.55 + 0.25 * (waves * angle + 1.0).sin() + 0.14 * ((2.3 * waves).round() * angle + 2.0).sin()
            + 0.06 * ((5.7 * waves).round() * angle).sin();
        let out = direction(angle, 0.0);
        foot.push(builder.vertex((out - UP * 0.004) * radius, -out, finish.mixed(FOOT, 0.35)));
        top.push(builder.vertex((out + UP * (height * wave)) * radius, -out, finish));
    }
    join(builder, &foot, &top);
}
