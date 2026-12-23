//! Transforms from a mesh to the world relative to the camera.

use math::{Mat3, Mat4, Quat, Vec3};

use super::SUN;

/// How far shadows lie above the ground, so that the two never fight. Depth is reversed and a 32-bit float, which
/// tells planes apart that are far closer than this.
const SHADOW_LIFT: f64 = 0.006;

pub(super) struct Place {
    /// Relative to the camera.
    pub position: Vec3,
    pub orientation: Quat,
    /// Along the mesh's own axes.
    pub scale: Vec3,
}

pub(super) fn matrix(place: &Place) -> [f32; 16] {
    Mat4::of(&Mat3::of(place.orientation, place.scale), place.position).to_f32()
}

/// Lands every point on the ground, straight away from the sun.
pub(super) fn shadow(place: &Place, eye_height: f64) -> [f32; 16] {
    let Mat3 { x, y, z } = Mat3::of(place.orientation, place.scale);
    let ground = SHADOW_LIFT - eye_height;
    let position = along_sun(place.position, place.position.z - ground);
    let flat = Mat3 { x: along_sun(x, x.z), y: along_sun(y, y.z), z: along_sun(z, z.z) };
    Mat4::of(&flat, position).to_f32()
}

/// `v` after it has sunk by `drop`.
fn along_sun(v: Vec3, drop: f64) -> Vec3 {
    v - SUN * (drop / SUN.z)
}
