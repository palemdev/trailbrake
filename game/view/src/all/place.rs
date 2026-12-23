//! Transforms from a mesh to the world relative to the camera.

use s2_math::{vec3, Quat, Vec3};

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
    let [x, y, z] = columns(place);
    of_columns(x, y, z, place.position)
}

/// Lands every point on the ground, straight away from the sun.
pub(super) fn shadow(place: &Place, eye_height: f64) -> [f32; 16] {
    let [x, y, z] = columns(place);
    let ground = SHADOW_LIFT - eye_height;
    let position = along_sun(place.position, place.position.z - ground);
    of_columns(along_sun(x, x.z), along_sun(y, y.z), along_sun(z, z.z), position)
}

/// `v` after it has sunk by `drop`.
fn along_sun(v: Vec3, drop: f64) -> Vec3 {
    v - SUN * (drop / SUN.z)
}

fn columns(place: &Place) -> [Vec3; 3] {
    let turn = place.orientation;
    [
        turn.rotate(vec3(place.scale.x, 0.0, 0.0)),
        turn.rotate(vec3(0.0, place.scale.y, 0.0)),
        turn.rotate(vec3(0.0, 0.0, place.scale.z)),
    ]
}

fn of_columns(x: Vec3, y: Vec3, z: Vec3, position: Vec3) -> [f32; 16] {
    #[rustfmt::skip]
    let matrix = [
        x.x as f32, x.y as f32, x.z as f32, 0.0,
        y.x as f32, y.y as f32, y.z as f32, 0.0,
        z.x as f32, z.y as f32, z.z as f32, 0.0,
        position.x as f32, position.y as f32, position.z as f32, 1.0,
    ];
    matrix
}
