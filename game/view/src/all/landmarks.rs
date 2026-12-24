//! Cones that stand still in the world: a straight, a slalom and a circle to drive round. They show where the car
//! is and how fast it goes.

use math::vec3;
use tb_types::{Finish, Material, Shape};

use super::mesh::Builder;

const LIGHT: Finish = Finish::new(Material::Plain, [1.0, 1.0, 1.0]);
const BAND: Finish = Finish::new(Material::Plain, [0.30, 0.30, 0.30]);
const FOOT: Finish = Finish::new(Material::Plain, [0.12, 0.12, 0.12]);

const ORANGE: [f32; 4] = [1.0, 0.20, 0.02, 1.0];
const RED: [f32; 4] = [0.75, 0.03, 0.03, 1.0];
const BLUE: [f32; 4] = [0.05, 0.20, 0.85, 1.0];
const GREEN: [f32; 4] = [0.05, 0.45, 0.12, 1.0];
const PALE: [f32; 4] = [0.90, 0.90, 0.86, 1.0];

pub(super) struct Landmark {
    pub x: f64,
    pub y: f64,
    /// Against the shape's 0.4 m and 0.7 m.
    pub width: f64,
    pub height: f64,
    pub tint: [f32; 4],
}

/// 0.7 m high, on a square foot.
pub(super) fn shape() -> Shape {
    let mut builder = Builder::new();
    builder.block(vec3(-0.2, -0.2, 0.0), vec3(0.2, 0.2, 0.035), FOOT);
    builder.round(&[(0.145, 0.035), (0.100, 0.30)], 14, LIGHT);
    builder.round(&[(0.100, 0.30), (0.073, 0.46)], 14, BAND);
    builder.round(&[(0.073, 0.46), (0.035, 0.68), (0.0, 0.70)], 14, LIGHT);
    builder.finish()
}

pub(super) fn all() -> Vec<Landmark> {
    let mut all = Vec::new();
    straight(&mut all);
    slalom(&mut all);
    circle(&mut all, 15.0, 20, ORANGE);
    circle(&mut all, 23.0, 30, BLUE);
    towers(&mut all);
    all
}

fn cone(x: f64, y: f64, tint: [f32; 4]) -> Landmark {
    Landmark { x, y, width: 1.0, height: 1.0, tint }
}

/// 500 m from the start along x and 10 m wide, with a pair of posts every 100 m. The last pair is red.
fn straight(all: &mut Vec<Landmark>) {
    for i in 0..26 {
        let x = i as f64 * 20.0;
        for y in [-5.0, 5.0] {
            if i % 5 == 0 {
                let tint = if i == 25 { RED } else { PALE };
                all.push(Landmark { x, y, width: 1.6, height: 4.0, tint });
            } else {
                all.push(cone(x, y, ORANGE));
            }
        }
    }
}

/// To the right of the straight: ten cones, 18 m apart.
fn slalom(all: &mut Vec<Landmark>) {
    for i in 0..10 {
        all.push(cone(60.0 + i as f64 * 18.0, -25.0, if i % 2 == 0 { RED } else { PALE }));
    }
}

/// To the left of the straight.
fn circle(all: &mut Vec<Landmark>, radius: f64, count: usize, tint: [f32; 4]) {
    for i in 0..count {
        let angle = 2.0 * std::f64::consts::PI * i as f64 / count as f64;
        all.push(cone(80.0 + radius * angle.cos(), 40.0 + radius * angle.sin(), tint));
    }
}

/// Far off and 25 m high, one colour for each side of the world.
fn towers(all: &mut Vec<Landmark>) {
    for (x, y, tint) in [(900.0, 0.0, RED), (250.0, 500.0, BLUE), (-400.0, 0.0, PALE), (250.0, -500.0, GREEN)] {
        for offset in [-40.0, 40.0] {
            let (x, y) = if y == 0.0 { (x, y + offset) } else { (x + offset, y) };
            all.push(Landmark { x, y, width: 14.0, height: 36.0, tint });
        }
    }
}
