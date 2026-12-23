//! Vectors, rotations and lookup tables. Axes are ISO 8855 (x forward, y left, z up), units are SI.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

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

    /// The unit vector, or `fallback` if this one is too short to have a direction.
    pub fn normalized_or(self, fallback: Vec3) -> Vec3 {
        let length = self.length();
        if length > 1e-9 { self * (1.0 / length) } else { fallback }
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

/// A rotation from body to world axes, as a unit quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const IDENTITY: Quat = Quat { w: 1.0, x: 0.0, y: 0.0, z: 0.0 };

impl Quat {
    /// The rotation by `angle` radians about the unit vector `axis`.
    pub fn about(axis: Vec3, angle: f64) -> Quat {
        let half = 0.5 * angle;
        let (s, c) = elementary::sin_cos(half);
        Quat { w: c, x: axis.x * s, y: axis.y * s, z: axis.z * s }
    }

    /// First `other`, then `self`.
    pub fn times(self, other: Quat) -> Quat {
        Quat {
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
        }
    }

    pub fn inverse(self) -> Quat {
        Quat { w: self.w, x: -self.x, y: -self.y, z: -self.z }
    }

    pub fn rotate(self, v: Vec3) -> Vec3 {
        let q = vec3(self.x, self.y, self.z);
        let t = q.cross(v) * 2.0;
        v + t * self.w + q.cross(t)
    }

    /// Advances by a world-frame angular velocity over `dt`, and renormalises.
    pub fn advanced(self, omega: Vec3, dt: f64) -> Quat {
        let spin = Quat { w: 0.0, x: omega.x, y: omega.y, z: omega.z }.times(self);
        let h = 0.5 * dt;
        Quat {
            w: self.w + spin.w * h,
            x: self.x + spin.x * h,
            y: self.y + spin.y * h,
            z: self.z + spin.z * h,
        }
        .normalized()
    }

    /// The identity if the length is zero or not finite.
    pub fn normalized(self) -> Quat {
        let squared = self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z;
        if squared > 1e-18 && squared.is_finite() {
            let k = 1.0 / squared.sqrt();
            Quat { w: self.w * k, x: self.x * k, y: self.y * k, z: self.z * k }
        } else {
            IDENTITY
        }
    }

    pub fn is_finite(self) -> bool {
        self.w.is_finite() && self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// `x` held to `low..=high`. NaN gives `low`, so the result is always a number if the bounds are.
pub fn clamp(x: f64, low: f64, high: f64) -> f64 {
    if x > high {
        high
    } else if x > low {
        x
    } else {
        low
    }
}

/// `-1`, `0` or `1`.
pub fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// `a / b`, or `fallback` if `b` is too near zero.
pub fn divide_or(a: f64, b: f64, fallback: f64) -> f64 {
    if b.abs() > 1e-12 { a / b } else { fallback }
}

/// A piecewise linear function, held constant beyond its ends.
#[derive(Clone, Debug)]
pub struct Lut {
    points: Vec<(f64, f64)>,
}

impl Lut {
    /// `None` unless there is a point, all are finite, and the first numbers strictly increase.
    pub fn new(points: Vec<(f64, f64)>) -> Option<Lut> {
        if points.is_empty() {
            return None;
        }
        for i in 0..points.len() {
            let (x, y) = points[i];
            if !x.is_finite() || !y.is_finite() || (i > 0 && points[i - 1].0 >= x) {
                return None;
            }
        }
        Some(Lut { points })
    }

    pub fn at(&self, x: f64) -> f64 {
        let last = self.points.len() - 1;
        if !(x > self.points[0].0) {
            return self.points[0].1;
        }
        if x >= self.points[last].0 {
            return self.points[last].1;
        }
        let mut low = 0;
        let mut high = last;
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.points[middle].0 <= x {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (x0, y0) = self.points[low];
        let (x1, y1) = self.points[high];
        y0 + (y1 - y0) * ((x - x0) / (x1 - x0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn yaw_turns_forward_to_left() {
        let turned = Quat::about(vec3(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2).rotate(vec3(1.0, 0.0, 0.0));
        assert!(near(turned.x, 0.0) && near(turned.y, 1.0) && near(turned.z, 0.0));
    }

    #[test]
    fn inverse_undoes() {
        let q = Quat::about(vec3(0.6, 0.0, 0.8), 1.1);
        let v = vec3(1.0, -2.0, 3.0);
        assert!((q.inverse().rotate(q.rotate(v)) - v).length() < 1e-9);
    }

    #[test]
    fn table_interpolates_and_clamps() {
        let table = Lut::new(vec![(0.0, 1.0), (1.0, 3.0), (2.0, 0.0)]).unwrap();
        assert!(near(table.at(-5.0), 1.0) && near(table.at(0.5), 2.0) && near(table.at(1.5), 1.5));
        assert!(near(table.at(9.0), 0.0) && near(table.at(f64::NAN), 1.0));
        assert!(Lut::new(vec![(1.0, 0.0), (1.0, 0.0)]).is_none());
    }
}
