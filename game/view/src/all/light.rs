//! The light on what a camera sees. `day` has its colours for each hour.

use day::Day;
use math::{vec3, Mat3, Mat4, Quat, Vec3};
use tb_types::Light;

use super::shadows::Shadows;
use super::water::{self, Puddle};

/// The car's underside, which hides the sky from the ground below it.
#[derive(Clone, Copy)]
pub(super) struct Underside {
    /// Its middle, from the camera.
    pub middle: Vec3,
    pub orientation: Quat,
    /// Half its length and width.
    pub half: (f64, f64),
    /// From 0 to 1, of what it hides. At 0 it isn't there.
    pub strength: f64,
    /// How much of the light of the car's headlamps counts, from 0 to 1.
    pub lamps: f64,
}

/// Where the lamps beside a track light the ground, as `Images::Pools` has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pools {
    /// The least x and y of the image, in the world, and its width in m.
    pub corner: [f64; 2],
    pub width: f64,
    /// Of the light, where the image is white.
    pub colour: [f64; 3],
}

/// Of headlamps in the darkest night, as `lamplight` in light.glsl takes it, and of white in `Images::Pools`.
const HEADLAMPS: f64 = 6000.0;
const POOLS: f64 = 2.4;

/// Some light always comes from the sides.
const MOST_HIDDEN: f32 = 0.92;

/// For a camera at this place in the world. The cars that hide something come first.
/// `is_inside` if it is in the first of them.
pub(super) fn light(
    day: &Day,
    puddles: &[Puddle],
    pools: Option<&Pools>,
    eye: Vec3,
    shadows: &Shadows,
    undersides: &[Underside; Light::CARS],
    is_inside: bool,
) -> Light {
    let of_car = |underside: &Underside| {
        let to_car = Mat3::of(underside.orientation, vec3(1.0, 1.0, 1.0)).transposed();
        Mat4::of(&to_car, -to_car.apply(underside.middle)).to_f32()
    };
    let (puddles, puddle_depths) = water::nearest(puddles, eye);
    let dark = day.lamps as f64;
    let (of_pools, pool_place) = match pools {
        Some(Pools { corner: [x, y], width, colour }) if *width > 0.0 => {
            (colour.map(|part| (POOLS * dark * part) as f32), [(x - eye.x) as f32, (y - eye.y) as f32, (1.0 / width) as f32])
        }
        _ => ([0.0; 3], [0.0; 3]),
    };
    let part = |x: f64| x.rem_euclid(Light::GRAIN_WORLD) as f32;
    Light {
        sun_direction: [day.sun.x as f32, day.sun.y as f32, day.sun.z as f32],
        haze_density: day.haze_density,
        sun_colour: day.sun_colour,
        tree_line: 0.07,
        horizon: day.horizon,
        middle: day.middle,
        zenith: day.zenith,
        glow: day.glow,
        from_above: day.from_above,
        from_below: day.from_below,
        trees: day.trees,
        eye: [part(eye.x), part(eye.y), part(eye.z)],
        maps: shadows.matrices(eye),
        cars: undersides.each_ref().map(of_car),
        car_sizes: undersides.each_ref().map(|car| [car.half.0 as f32, car.half.1 as f32, MOST_HIDDEN * car.strength as f32]),
        land: day.land,
        clouds: day.clouds,
        wetness: day.wetness,
        veil: day.veil,
        puddles,
        puddle_depths,
        lamps: undersides.each_ref().map(|car| (HEADLAMPS * dark * car.lamps) as f32),
        pools: of_pools,
        pool_place,
        shine: day.shine,
        stars: day.stars,
        inside: if is_inside { 1.0 } else { 0.0 },
        photo: 0.0,
        place: [eye.x as f32, eye.y as f32, eye.z as f32],
        scans: 0.0,
        wear: 0.0,
        rain: [0.0; 4],
    }
}
