//! Transforms from a mesh to the world relative to the camera.

use math::{Mat3, Mat4, Quat, Vec3};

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
