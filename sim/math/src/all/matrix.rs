//! Matrices. Both kinds are kept by their columns, as the graphics card reads them. A number that isn't finite spreads
//! to the results that it has a part in.

use super::turn::Quat;
use super::vector::{vec3, Vec3};

/// Takes a vector's x, y and z to so much of each of its three columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Mat3 {
    /// First stretches along each axis by `scale`, then turns.
    pub fn of(turn: Quat, scale: Vec3) -> Mat3 {
        Mat3 {
            x: turn.rotate(vec3(scale.x, 0.0, 0.0)),
            y: turn.rotate(vec3(0.0, scale.y, 0.0)),
            z: turn.rotate(vec3(0.0, 0.0, scale.z)),
        }
    }

    pub fn apply(&self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// First `other`, then `self`.
    pub fn times(&self, other: &Mat3) -> Mat3 {
        Mat3 { x: self.apply(other.x), y: self.apply(other.y), z: self.apply(other.z) }
    }

    /// Rows and columns swapped. For a rotation, that is its inverse.
    pub fn transposed(&self) -> Mat3 {
        Mat3 {
            x: vec3(self.x.x, self.y.x, self.z.x),
            y: vec3(self.x.y, self.y.y, self.z.y),
            z: vec3(self.x.z, self.y.z, self.z.z),
        }
    }
}

/// A move, a rotation or a projection of points, by its columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub columns: [[f64; 4]; 4],
}

impl Mat4 {
    /// First `axes`, then a move by `position`.
    pub fn of(axes: &Mat3, position: Vec3) -> Mat4 {
        let column = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        Mat4 { columns: [column(axes.x, 0.0), column(axes.y, 0.0), column(axes.z, 0.0), column(position, 1.0)] }
    }

    /// Where a point goes, as x, y, z and w. A projection's result still has to be divided by w.
    pub fn apply(&self, point: Vec3) -> [f64; 4] {
        self.apply_to([point.x, point.y, point.z, 1.0])
    }

    /// First `other`, then `self`.
    pub fn times(&self, other: &Mat4) -> Mat4 {
        let [x, y, z, w] = other.columns;
        Mat4 { columns: [self.apply_to(x), self.apply_to(y), self.apply_to(z), self.apply_to(w)] }
    }

    /// Column by column, as `Draw` and `Camera` have it.
    pub fn to_f32(&self) -> [f32; 16] {
        let mut out = [0.0; 16];
        for i in 0..16 {
            out[i] = self.columns[i / 4][i % 4] as f32;
        }
        out
    }

    fn apply_to(&self, v: [f64; 4]) -> [f64; 4] {
        let [x, y, z, w] = self.columns;
        let row = |i: usize| x[i] * v[0] + y[i] * v[1] + z[i] * v[2] + w[i] * v[3];
        [row(0), row(1), row(2), row(3)]
    }
}
