//! Where the shadow maps are, and what is in them.
//!
//! Each map is a square across the sun's rays. It moves with the car or the camera in steps of whole texels, so that the
//! edges of shadows stand still on the ground.
//!
//! From the cockpit, there is a small one more for the dashboard and the bonnet. Its texels go with the car, or else the
//! shadows there, which the driver sees from half a metre away, would crawl and flicker.

use math::{vec3, Vec3, UP};
use tb_types::{Body, Draw, Light};

use super::SUN;

/// So many maps show the world. The cabin's comes after them.
const WORLD: usize = Light::CABIN;
/// Half of each map's side in m.
const HALVES: [f64; WORLD] = [8.0, 40.0, 200.0];
/// How far the middle of each map is ahead of the camera, in m. The smallest is round the car.
const AHEAD: [f64; WORLD] = [0.0, 30.0, 165.0];
/// The same of the largest one if there is a mirror, which shows what is behind the camera.
const AHEAD_WITH_MIRROR: f64 = 100.0;
/// How far a map reaches towards the sun and away from it, by half its side. Level ground takes 1.21 of it, since the
/// sun is 40 degrees high.
const DEPTH: f64 = 1.3;
/// And in m, for slopes and what stands on the ground.
const MORE_DEPTH: f64 = 15.0;
/// A map has a multiple of this many texels along its side, at every quality.
const TEXELS: f64 = 1024.0;
/// The same of the cabin's. Whatever is nearer to the sun counts, so it need not reach far.
const CABIN_HALF: f64 = 1.6;
const CABIN_DEPTH: f64 = 3.0;
/// Its middle, from the driver's eyes, in the car's axes.
const CABIN_MIDDLE: Vec3 = Vec3 { x: 0.8, y: 0.0, z: -0.25 };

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
    maps: [Map; WORLD],
    cabin: Option<Map>,
}

impl Shadows {
    /// Two cars are both within the smallest map, if it is around the middle between them and they are no further from it
    /// than this, in m.
    pub const BOTH: f64 = HALVES[0] - 2.6;

    /// `car` is on or near the ground, and in the world. A camera that `is_far` from it sees little but what is around it.
    /// `ahead` is the way that it looks, and with `has_mirror` one sees far back too. `cabin` is the body, and where the driver's eyes are in it, if one looks through them.
    pub fn new(car: Vec3, eye: Vec3, ahead: Vec3, is_far: bool, has_mirror: bool, cabin: Option<(&Body, Vec3)>) -> Shadows {
        let right = UP.cross(SUN).normalized_or(UP);
        let axes = [right, SUN.cross(right), SUN];
        let level = vec3(ahead.x, ahead.y, 0.0);
        let map = |i: usize| {
            let half = HALVES[i];
            let ahead = if has_mirror && i == WORLD - 1 { AHEAD_WITH_MIRROR } else { AHEAD[i] };
            let around = if i == 0 || is_far { car } else { vec3(eye.x, eye.y, car.z) + level * ahead };
            let step = 2.0 * half / TEXELS;
            let snapped = |axis: Vec3| (around.dot(axis) / step).round() * step;
            let middle = vec3(snapped(axes[0]), snapped(axes[1]), snapped(axes[2]));
            Map { middle, half, depth: DEPTH * half + MORE_DEPTH }
        };
        let cabin = cabin.map(|(body, eyes)| {
            let middle = body.position + body.orientation.rotate(eyes + CABIN_MIDDLE);
            let middle = vec3(middle.dot(axes[0]), middle.dot(axes[1]), middle.dot(axes[2]));
            Map { middle, half: CABIN_HALF, depth: CABIN_DEPTH }
        });
        Shadows { axes, maps: [map(0), map(1), map(2)], cabin }
    }

    /// The flags of the maps into which the player's car throws its shadow.
    pub fn of_player(&self) -> u32 {
        // The smallest map goes with it.
        Draw::MAPS[0] | if self.cabin.is_some() { Draw::MAPS[Light::CABIN] } else { 0 }
    }

    fn all(&self) -> [Option<&Map>; Light::MAPS] {
        let [near, middle, far] = &self.maps;
        [Some(near), Some(middle), Some(far), self.cabin.as_ref()]
    }

    /// The flags of the maps into which something throws its shadow. No point of it is further than `radius` from
    /// `place`, which is in the world.
    pub fn flags(&self, place: Vec3, radius: f64) -> u32 {
        let mut flags = 0;
        for (map, flag) in self.all().into_iter().zip(Draw::MAPS) {
            let Some(map) = map else { continue };
            let beside = |axis: Vec3, middle: f64| (place.dot(axis) - middle).abs() - radius < map.half;
            // Whatever is nearer to the sun counts, however far away.
            let is_before = place.dot(self.axes[2]) + radius > map.middle.z - map.depth;
            if beside(self.axes[0], map.middle.x) && beside(self.axes[1], map.middle.y) && is_before {
                flags |= flag;
            }
        }
        flags
    }

    /// As `Light` has them, for a camera at `eye`.
    pub fn matrices(&self, eye: Vec3) -> [[f32; 16]; Light::MAPS] {
        self.all().map(|map| {
            let Some(map) = map else { return [0.0; 16] };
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
        })
    }
}
