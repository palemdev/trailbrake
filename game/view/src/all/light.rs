//! The light of one sunny afternoon. Another hour needs other numbers here and no other code.

use math::{vec3, Mat3, Mat4, Quat, Vec3};
use tb_types::Light;

use super::shadows::Shadows;
use super::SUN;

/// For each metre: two thirds of the light are lost over 4 km.
const HAZE_DENSITY: f32 = 1.0 / 4000.0;
/// A white surface that lies flat then gets about 1 from the sun and the sky together.
const SUN_COLOUR: [f32; 3] = [1.34, 1.22, 1.02];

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
pub(super) fn light(eye: Vec3, shadows: &Shadows, undersides: &[Underside; Light::CARS]) -> Light {
    let of_car = |underside: &Underside| {
        let to_car = Mat3::of(underside.orientation, vec3(1.0, 1.0, 1.0)).transposed();
        Mat4::of(&to_car, -to_car.apply(underside.middle)).to_f32()
    };
    let part = |x: f64| x.rem_euclid(Light::GRAIN_WORLD) as f32;
    Light {
        sun_direction: [SUN.x as f32, SUN.y as f32, SUN.z as f32],
        haze_density: HAZE_DENSITY,
        sun_colour: SUN_COLOUR,
        tree_line: 0.07,
        horizon: [0.56, 0.69, 0.82],
        middle: [0.215, 0.42, 0.74],
        zenith: [0.070, 0.18, 0.47],
        glow: [0.42, 0.30, 0.14],
        // The mean of the sky above, a little less blue.
        from_above: [0.235, 0.305, 0.41],
        from_below: [0.095, 0.105, 0.075],
        trees: [0.030, 0.055, 0.030],
        eye: [part(eye.x), part(eye.y), part(eye.z)],
        maps: shadows.matrices(eye),
        cars: undersides.each_ref().map(of_car),
        car_sizes: undersides.each_ref().map(|car| [car.half.0 as f32, car.half.1 as f32, MOST_HIDDEN * car.strength as f32]),
    }
}
