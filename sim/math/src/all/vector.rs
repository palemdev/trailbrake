//! Vectors.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// A place in m, or any other quantity with a direction. An operation on numbers that aren't finite gives numbers that
/// aren't, unless it says otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
/// The unit vectors along the axes, of the world or of a car.
pub const FORWARD: Vec3 = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
pub const LEFT: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
pub const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

pub fn vec3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3 {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The unit vector, or `fallback` if this one has no direction: if it is shorter than 1e-9, or so long that its
    /// length isn't finite, or not finite itself.
    pub fn normalized_or(self, fallback: Vec3) -> Vec3 {
        let length = self.length();
        if length > 1e-9 && length.is_finite() { self * (1.0 / length) } else { fallback }
    }

    /// `share` of the way from this one to `other`.
    pub fn blend(self, other: Vec3, share: f64) -> Vec3 {
        self + (other - self) * share
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, other: Vec3) -> Vec3 {
        Vec3 { x: self.x + other.x, y: self.y + other.y, z: self.z + other.z }
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, other: Vec3) {
        *self = *self + other;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, other: Vec3) -> Vec3 {
        Vec3 { x: self.x - other.x, y: self.y - other.y, z: self.z - other.z }
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, scale: f64) -> Vec3 {
        Vec3 { x: self.x * scale, y: self.y * scale, z: self.z * scale }
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3 { x: -self.x, y: -self.y, z: -self.z }
    }
}
