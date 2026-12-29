//! Where the shadow maps are, and what is in them.
//!
//! Each map is a square across the sun's rays. It moves with the car or the camera in steps of whole texels, so that the
//! edges of shadows stand still on the ground.
//!
//! From the cockpit, there is a small one more for the dashboard and the bonnet. Its texels go with the car, or else the
//! shadows there, which the driver sees from half a metre away, would crawl and flicker.

use day::Day;
use math::{vec3, Vec3, UP};
use tb_types::{Body, Draw, Light};

use super::camera::{Eye, Lens};
use super::scenery;

/// So many maps show the world. The cabin's comes after them.
const WORLD: usize = Light::CABIN;
/// Half of each map's side in m.
const HALVES: [f64; WORLD] = [8.0, 40.0, 200.0];
/// How far the middle of each map is ahead of the camera, in m. The smallest is round the car.
const AHEAD: [f64; WORLD] = [0.0, 30.0, 165.0];
/// The same of the largest one if there is a mirror, which shows what is behind the camera.
const AHEAD_WITH_MIRROR: f64 = 100.0;
/// How far from its middle a map shows shadows on level ground along the sun's way, by half its side. That is all of the map
/// while the sun is 40 degrees high or more. Below that the map would reach over kilometres of trees, for ground that the next
/// larger one shows as well.
const REACH: f64 = 1.5714;
/// The depth of a map in each direction, by that of level ground so far off.
const DEPTH: f64 = 1.0744;
/// And in m, for slopes and what stands on the ground.
const MORE_DEPTH: f64 = 15.0;
/// How much lower than its middle the ground in a map may be: so many m, and more by its reach. Whatever throws no shadow so far
/// isn't in it.
const LOWER: f64 = 1.5;
const FALL: f64 = 0.15;
/// The sun counts as no lower than this, as a sine. Its light is gone by then.
const LOWEST: f64 = 0.02;
/// The sun is low below this, as a sine: 25 degrees. No slope is steeper than the rays of a higher one, so then the ground shades
/// nothing. `LOW_SUN` in `backend/shaders/light.glsl` is the same.
const LOW_SUN: f64 = 0.4226;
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
    /// The ground in its middle, in the world, and how far from there it has to show shadows, in m.
    ground: Vec3,
    reach: f64,
}

pub(super) struct Shadows {
    /// To the right and up in a map, and towards the sun.
    axes: [Vec3; 3],
    maps: [Map; WORLD],
    cabin: Option<Map>,
    /// Without a sun there are no maps.
    has_sun: bool,
    /// Who looks at the ground on which the shadows fall. While there is nobody here, all of it counts as seen.
    onlookers: Vec<(Eye, Lens, f64)>,
}

impl Shadows {
    /// Two cars are both within the smallest map, if it is around the middle between them and they are no further from it
    /// than this, in m.
    pub const BOTH: f64 = HALVES[0] - 2.6;

    /// `car` is on or near the ground, and in the world. A camera that `is_far` from it sees little but what is around it.
    /// `ahead` is the way that it looks, and with `has_mirror` one sees far back too. `cabin` is the body, and where the driver's eyes are in it, if one looks through them.
    pub fn new(day: &Day, car: Vec3, eye: Vec3, ahead: Vec3, is_far: bool, has_mirror: bool, cabin: Option<(&Body, Vec3)>) -> Shadows {
        let sun = day.sun;
        let right = UP.cross(sun).normalized_or(UP);
        let axes = [right, sun.cross(right), sun];
        let along = vec3(sun.x, sun.y, 0.0).length();
        let level = vec3(ahead.x, ahead.y, 0.0);
        let map = |i: usize| {
            let half = HALVES[i];
            let ahead = if has_mirror && i == WORLD - 1 { AHEAD_WITH_MIRROR } else { AHEAD[i] };
            let around = if i == 0 || is_far { car } else { vec3(eye.x, eye.y, car.z) + level * ahead };
            let step = 2.0 * half / TEXELS;
            let snapped = |axis: Vec3| (around.dot(axis) / step).round() * step;
            let middle = vec3(snapped(axes[0]), snapped(axes[1]), snapped(axes[2]));
            let reach = half * REACH.min(1.0 / sun.z.max(LOWEST));
            // A low sun makes little of heights. But the player's car is in no other map than the smallest, and its shadow is long.
            let more = if i == 0 { 1.0 } else { (sun.z * REACH).min(1.0) };
            let depth = DEPTH * reach * along + MORE_DEPTH * more;
            // While the sun is low, the shader looks into it for all of its depth.
            let reach = if sun.z < LOW_SUN { depth / along } else { reach };
            Map { middle, half, depth, ground: around, reach }
        };
        let cabin = cabin.map(|(body, eyes)| {
            let middle = body.position + body.orientation.rotate(eyes + CABIN_MIDDLE);
            let middle = vec3(middle.dot(axes[0]), middle.dot(axes[1]), middle.dot(axes[2]));
            // It has all that the smallest one has.
            Map { middle, half: CABIN_HALF, depth: CABIN_DEPTH, ground: car, reach: HALVES[0] * REACH }
        });
        Shadows { axes, maps: [map(0), map(1), map(2)], cabin, has_sun: day.has_sun(), onlookers: Vec::new() }
    }

    /// Somebody looks at the shadows: a camera, and by how many m more it sees to all sides. From then on, only what throws a
    /// shadow into a picture gets flags.
    pub fn look(&mut self, onlookers: impl IntoIterator<Item = (Eye, Lens, f64)>) {
        self.onlookers.extend(onlookers);
    }

    /// Towards the sun.
    pub fn sun(&self) -> Vec3 {
        self.axes[2]
    }

    pub fn is_low(&self) -> bool {
        self.sun().z < LOW_SUN
    }

    /// The flags of the maps into which the player's car throws its shadow.
    pub fn of_player(&self) -> u32 {
        if !self.has_sun {
            return 0;
        }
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
        if !self.has_sun || !self.is_seen(place, radius) {
            return 0;
        }
        let sun = self.sun();
        let along = vec3(sun.x, sun.y, 0.0).length();
        let mut flags = 0;
        for (map, flag) in self.all().into_iter().zip(Draw::MAPS) {
            let Some(map) = map else { continue };
            let beside = |axis: Vec3, middle: f64| (place.dot(axis) - middle).abs() - radius < map.half;
            // Whatever is nearer to the sun counts, as long as its shadow gets as far as the map.
            let is_before = place.dot(self.axes[2]) + radius > map.middle.z - map.depth;
            let from = place - map.ground;
            let away = (from.x * sun.x + from.y * sun.y) / along.max(LOWEST) - radius - map.reach;
            let height = from.z + radius + LOWER + FALL * map.reach;
            let is_long = away * sun.z.max(LOWEST) < height.max(0.0) * along;
            if is_long && beside(self.axes[0], map.middle.x) && beside(self.axes[1], map.middle.y) && is_before {
                flags |= flag;
            }
        }
        flags
    }

    /// The same for the ground, since hills hide a low sun. The shader looks into the middle map for the smaller ones too,
    /// unless it `is_missing`, as at the lowest quality. Of `level`, see `Placed`: on its way up from a place in the shade, a ray
    /// of the sun meets the ground where that is steeper than the ray, so nothing that is flatter everywhere has to be there.
    pub fn of_ground(&self, place: Vec3, radius: f64, level: f64, is_missing: bool) -> u32 {
        let maps = if is_missing { Draw::MAPS[0] | Draw::MAPS[2] | Draw::MAPS[Light::CABIN] } else { Draw::MAPS[1] | Draw::MAPS[2] };
        let along = vec3(self.sun().x, self.sun().y, 0.0).length();
        if self.is_low() && level < along { self.flags(place, radius) & maps } else { 0 }
    }

    /// Whether an onlooker may see a shadow that something throws, or the light that it takes away from another thing.
    fn is_seen(&self, place: Vec3, radius: f64) -> bool {
        let [.., largest] = &self.maps;
        let height = place.z - largest.ground.z + radius + LOWER + FALL * largest.reach;
        let end = place - self.sun() * (height.max(0.0) / self.sun().z.max(LOWEST));
        self.onlookers.is_empty()
            || self.onlookers.iter().any(|(eye, lens, more)| {
                scenery::is_way_seen(eye, lens, [place - eye.position, end - eye.position], radius + more)
            })
    }

    /// As `Light` has them, for a camera at `eye`.
    pub fn matrices(&self, eye: Vec3) -> [[f32; 16]; Light::MAPS] {
        self.all().map(|map| {
            let Some(map) = map.filter(|_| self.has_sun) else { return [0.0; 16] };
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
