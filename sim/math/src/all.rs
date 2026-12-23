//! Vectors, rotations, matrices, lookup tables and curves.
//!
//! Axes are ISO 8855 (x forward, y left, z up), angles are in radians and units are SI. Nothing here panics, whatever
//! the numbers, and each part says what it makes of numbers that aren't finite. The only functions that aren't exact in
//! every compiler, sine and its kin, come from `elementary`.

mod matrix;
mod scalar;
mod spline;
mod table;
#[cfg(test)]
mod tests;
mod turn;
mod vector;

pub use matrix::{Mat3, Mat4};
pub use scalar::{
    blend, blend_angle, clamp, clamp_finite, divide_or, is_within, sign, smooth_step, toward, wrap_half, wrap_turn,
};
pub use spline::{Along, Spline};
pub use table::Lut;
pub use turn::{Quat, IDENTITY};
pub use vector::{vec3, Vec3, FORWARD, LEFT, UP, ZERO};
