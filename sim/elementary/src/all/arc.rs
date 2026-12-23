//! The arctangent, of a slope and of a point.
//!
//! A point's angle is one of nine known angles, plus or minus a small one with a tangent of at most 7/16.

use super::TINY;

/// With `z = t^2`, `atan t` is `t - t z (ATAN[0] + ATAN[1] z + ..)`, to within 2^-57 of itself.
const ATAN: [f64; 11] = [
    0.33333333333332904,
    -0.19999999999869214,
    0.1428571427187128,
    -0.1111111037814154,
    0.0909088645375923,
    -0.07691865735859672,
    0.06660969987496353,
    -0.05832918911343315,
    0.04974329342942204,
    -0.036475271394654264,
    0.016232157721469596,
];

/// The known angles, each as a float and what that lacks.
const ANGLES: [(f64, f64); 9] = [
    (0.0, 0.0),
    (0.4636476090008061, 2.2698777452961687e-17),  // atan 1/2
    (0.7853981633974483, 3.061616997868383e-17),   // pi/4
    (1.1071487177940904, 9.40447137356638e-17),    // atan 2
    (1.5707963267948966, 6.123233995736766e-17),   // pi/2
    (2.0344439357957027, 2.841996617907152e-17),   // pi - atan 2
    (2.356194490192345, 9.184850993605148e-17),    // 3 pi/4
    (2.677945044588987, 1.5527705369303147e-16),   // pi - atan 1/2
    (3.141592653589793, 1.2246467991473532e-16),   // pi
];

/// 2^500 and 2^-500, within which nothing below overflows or loses digits.
const LARGE: f64 = 3.273390607896142e150;
const SMALL: f64 = 3.054936363499605e-151;

#[inline]
pub(super) fn atan(slope: f64) -> f64 {
    let size = slope.abs();
    if size < TINY {
        return slope;
    }
    if !(size < 1.0 / TINY) {
        return if slope.is_nan() { f64::NAN } else { near(4, -1.0 / size, 0.0).copysign(slope) };
    }
    if size < 0.4375 {
        return near(0, slope, 0.0);
    }
    if size <= 1.0 { from_axis(size, 1.0, 0, 1.0) } else { from_axis(1.0, size, 4, -1.0) }.copysign(slope)
}

#[inline]
pub(super) fn atan2(y: f64, x: f64) -> f64 {
    let (rise, run) = (y.abs(), x.abs());
    let is_steep = rise > run;
    let (small, large) = if is_steep { (run, rise) } else { (rise, run) };
    if !(large < LARGE && large > SMALL && small > large * TINY) {
        return unusual(y, x);
    }
    from_point(small, large, is_steep, x < 0.0).copysign(y)
}

/// A point that is very far out, very close to the origin or to an axis, or not a point at all.
#[inline(never)]
fn unusual(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    let (rise, run) = (y.abs(), x.abs());
    let is_steep = rise > run;
    let is_behind = x.is_sign_negative();
    let (small, large) = if is_steep { (run, rise) } else { (rise, run) };
    if small == f64::INFINITY {
        return near(if is_behind { 6 } else { 2 }, 0.0, 0.0).copysign(y);
    }
    if small <= large * TINY {
        // The slope is close enough to its own arctangent. At the origin it is 0.
        let slope = if large > 0.0 { small / large } else { 0.0 };
        return match (is_steep, is_behind) {
            (false, false) => slope,
            (true, false) => near(4, -slope, 0.0),
            (true, true) => near(4, slope, 0.0),
            (false, true) => near(8, -slope, 0.0),
        }
        .copysign(y);
    }
    // Neither is too far from the other, so this is exact.
    let scale = if large > 1.0 { SMALL } else { LARGE };
    from_point(small * scale, large * scale, is_steep, is_behind).copysign(y)
}

/// The angle of a point from its smaller and its larger coordinate, without the sign of `y`.
#[inline]
fn from_point(small: f64, large: f64, is_steep: bool, is_behind: bool) -> f64 {
    match (is_steep, is_behind) {
        (false, false) => from_axis(small, large, 0, 1.0),
        (true, false) => from_axis(small, large, 4, -1.0),
        (true, true) => from_axis(small, large, 4, 1.0),
        (false, true) => from_axis(small, large, 8, -1.0),
    }
}

/// The angle that is `atan(small / large)` from the axis at `ANGLES[axis]`, in the direction of `sign`.
#[inline]
fn from_axis(small: f64, large: f64, axis: usize, sign: f64) -> f64 {
    // The next known angles in that direction are those of the slopes 1/2 and 1. The numerators are exact.
    let next = |count: usize| if sign > 0.0 { axis + count } else { axis - count };
    if 16.0 * small < 7.0 * large {
        let slope = small / large;
        // Only next to the axis at 0 is the result as small as what the division loses.
        return near(axis, sign * slope, if axis == 0 { lost(small, large, slope) } else { 0.0 });
    }
    if 16.0 * small < 11.0 * large {
        return near(next(1), sign * ((2.0 * small - large) / (2.0 * large + small)), 0.0);
    }
    near(next(2), sign * ((small - large) / (small + large)), 0.0)
}

/// What the division `slope = small / large` rounds away.
#[inline]
fn lost(small: f64, large: f64, slope: f64) -> f64 {
    // The first two products are exact, since the upper halves have 26 bits.
    let (large_top, slope_top) = (top(large), top(slope));
    let left = (small - slope_top * large_top) - slope_top * (large - large_top);
    (left - (slope - slope_top) * large) / large
}

/// The first 26 bits of a number.
#[inline]
fn top(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & !0x7ff_ffff)
}

/// `ANGLES[angle] + atan(t + low)`, for a `t` of at most 7/16 in size.
#[inline]
fn near(angle: usize, t: f64, low: f64) -> f64 {
    let (high, more) = ANGLES[angle];
    let z = t * t;
    let w = z * z;
    let v = w * w;
    let start = (ATAN[0] + z * ATAN[1]) + w * (ATAN[2] + z * ATAN[3]);
    let middle = (ATAN[4] + z * ATAN[5]) + w * (ATAN[6] + z * ATAN[7]);
    let end = (ATAN[8] + z * ATAN[9]) + w * ATAN[10];
    let bent = t * (z * (start + v * (middle + v * end)));
    high + (t - (bent - (more + low)))
}
