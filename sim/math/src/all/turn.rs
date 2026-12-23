//! Rotations.

use super::vector::{vec3, Vec3, FORWARD, LEFT, UP};

/// A rotation, as a unit quaternion. A car's `orientation` turns its own axes into the world's.
///
/// Where a number isn't finite, `times`, `inverse` and `rotate` give numbers that aren't, and all else `IDENTITY`.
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

    /// The shortest rotation that takes the unit vector `from` to the unit vector `to`.
    pub fn between(from: Vec3, to: Vec3) -> Quat {
        let axis = from.cross(to);
        let (sin, cos) = (axis.length(), from.dot(to));
        if sin > 1e-9 && sin.is_finite() {
            Quat::about(axis * (1.0 / sin), elementary::atan2(sin, cos))
        } else if cos < 0.0 {
            // Half a turn, about any axis across `from`.
            let across = if from.x.abs() < 0.8 { FORWARD } else { LEFT };
            Quat::about(from.cross(across).normalized_or(UP), std::f64::consts::PI)
        } else {
            IDENTITY
        }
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

    /// `share` of the way from this rotation to `other`, the shorter way round. It turns a little faster in the middle
    /// than at the ends, by less than 1% up to an angle of 50 degrees.
    pub fn blend(self, other: Quat, share: f64) -> Quat {
        let dot = self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z;
        // A quaternion and its negative are the same rotation.
        let side = if dot < 0.0 { -share } else { share };
        let rest = 1.0 - share;
        Quat {
            w: self.w * rest + other.w * side,
            x: self.x * rest + other.x * side,
            y: self.y * rest + other.y * side,
            z: self.z * rest + other.z * side,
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
