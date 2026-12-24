//! Where the shadow maps are, and what is in them.
//!
//! Each map is a square across the sun's rays. It moves with the car or the camera in steps of whole texels, so that the
//! edges of shadows stand still on the ground.

use math::{vec3, Vec3, UP};
use tb_types::{Draw, Light};

use super::camera::Eye;
use super::SUN;

/// Half of each map's side in m.
const HALVES: [f64; Light::MAPS] = [8.0, 40.0, 200.0];
/// How far the middle of each map is ahead of the camera, in m. The smallest is round the car.
const AHEAD: [f64; Light::MAPS] = [0.0, 30.0, 165.0];
/// How far a map reaches towards the sun and away from it, by half its side. Level ground takes 1.21 of it, since the
/// sun is 40 degrees high.
const DEPTH: f64 = 1.3;
/// And in m, for slopes and what stands on the ground.
const MORE_DEPTH: f64 = 15.0;
/// A map has a multiple of this many texels along its side, at every quality.
const TEXELS: f64 = 1024.0;

#[derive(Clone, Copy)]
struct Map {
    /// Of its middle, in the world, along `Shadows::axes`.
    middle: Vec3,
    half: f64,
    depth: f64,
}

pub(super) struct Shadows {
    /// To the right and up in a map, and towards the sun.
    axes: [Vec3; 3],
    maps: [Map; Light::MAPS],
}

impl Shadows {
    /// `car` is on or near the ground, and in the world. A camera that `is_far` from it sees little but what is around it.
    pub fn new(car: Vec3, eye: &Eye, is_far: bool) -> Shadows {
        let right = UP.cross(SUN).normalized_or(UP);
        let axes = [right, SUN.cross(right), SUN];
        let level = vec3(eye.forward.x, eye.forward.y, 0.0);
        let map = |i: usize| {
            let half = HALVES[i];
            let around = if i == 0 || is_far { car } else { vec3(eye.position.x, eye.position.y, car.z) + level * AHEAD[i] };
            let step = 2.0 * half / TEXELS;
            let snapped = |axis: Vec3| (around.dot(axis) / step).round() * step;
            let middle = vec3(snapped(axes[0]), snapped(axes[1]), snapped(axes[2]));
            Map { middle, half, depth: DEPTH * half + MORE_DEPTH }
        };
        Shadows { axes, maps: [map(0), map(1), map(2)] }
    }

    /// The flags of the maps into which something throws its shadow. No point of it is further than `radius` from
    /// `place`, which is in the world.
    pub fn flags(&self, place: Vec3, radius: f64) -> u32 {
        let mut flags = 0;
        for i in 0..Light::MAPS {
            let map = &self.maps[i];
            let beside = |axis: Vec3, middle: f64| (place.dot(axis) - middle).abs() - radius < map.half;
            // Whatever is nearer to the sun counts, however far away.
            let is_before = place.dot(self.axes[2]) + radius > map.middle.z - map.depth;
            if beside(self.axes[0], map.middle.x) && beside(self.axes[1], map.middle.y) && is_before {
                flags |= Draw::MAPS[i];
            }
        }
        flags
    }

    /// As `Light` has them, for a camera at `eye`.
    pub fn matrices(&self, eye: Vec3) -> [[f32; 16]; Light::MAPS] {
        let matrix = |i: usize| {
            let map = &self.maps[i];
            let (x, y, z) = (self.axes[0] * (1.0 / map.half), self.axes[1] * (1.0 / map.half), self.axes[2] * (0.5 / map.depth));
            let from_middle = |axis: Vec3, middle: f64| eye.dot(axis) - middle;
            let columns = [
                [x.x, y.x, z.x, 0.0],
                [x.y, y.y, z.y, 0.0],
                [x.z, y.z, z.z, 0.0],
                [
                    from_middle(self.axes[0], map.middle.x) / map.half,
                    from_middle(self.axes[1], map.middle.y) / map.half,
                    0.5 + 0.5 * from_middle(self.axes[2], map.middle.z) / map.depth,
                    1.0,
                ],
            ];
            math::Mat4 { columns }.to_f32()
        };
        [matrix(0), matrix(1), matrix(2)]
    }
}
