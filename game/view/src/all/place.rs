//! Transforms from a mesh to the world relative to the camera.

use math::{Mat3, Mat4, Quat, Vec3};
use tb_types::Ground;

use super::SUN;

/// How far shadows lie above the ground, so that the two never fight. Depth is reversed and a 32-bit float, which
/// tells planes apart that are far closer than this.
const SHADOW_LIFT: f64 = 0.006;

#[derive(Clone, Copy)]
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

/// Lands every point on the ground, straight away from the sun. The ground is relative to the camera. The shadow comes
/// nearer to the camera by `pull` of its distance, which moves nothing in the picture and keeps it in front of a road
/// whose picture differs from `ground` by a little.
pub(super) fn shadow(place: &Place, ground: &Ground, pull: f64) -> [f32; 16] {
    let Mat3 { x, y, z } = Mat3::of(place.orientation, place.scale);
    let normal = ground.normal;
    // The sun is never lower than this over the ground.
    let sink = SUN * (1.0 / SUN.dot(normal).max(0.15));
    let flat = |v: Vec3| (v - sink * v.dot(normal)) * (1.0 - pull);
    let above = place.position - ground.point - normal * SHADOW_LIFT;
    let position = (place.position - sink * above.dot(normal)) * (1.0 - pull);
    Mat4::of(&Mat3 { x: flat(x), y: flat(y), z: flat(z) }, position).to_f32()
}
