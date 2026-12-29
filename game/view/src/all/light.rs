//! The light on what a camera sees. `day` has its colours for each hour.

use day::Day;
use math::{vec3, Mat3, Mat4, Quat, Vec3};
use tb_types::Light;

use super::shadows::Shadows;
use super::water::{self, Pool};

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
}

/// Some light always comes from the sides.
const MOST_HIDDEN: f32 = 0.92;

/// For a camera at this place in the world. The cars that hide something come first.
pub(super) fn light(day: &Day, pools: &[Pool], eye: Vec3, shadows: &Shadows, undersides: &[Underside; Light::CARS]) -> Light {
    let of_car = |underside: &Underside| {
        let to_car = Mat3::of(underside.orientation, vec3(1.0, 1.0, 1.0)).transposed();
        Mat4::of(&to_car, -to_car.apply(underside.middle)).to_f32()
    };
    let (pools, pool_depths) = water::nearest(pools, eye);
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
        pools,
        pool_depths,
    }
}
