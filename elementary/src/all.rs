//! The simulation's own sine, cosine and arctangent.
//!
//! Every compiler gives the same bits for these, because they use only operations whose results IEEE 754 fixes:
//! `+ - * /`, comparisons, and moves between floats and their bits. A library's functions differ in the last bit
//! from one library to the next, and then two runs of the simulation drift apart. For the same reason nothing here
//! may use a fused multiply-add, or be rearranged as if it were real arithmetic.
//!
//! **Accuracy:** made to stay below 1 ulp for every finite argument, however large. That isn't proved, but
//! `accuracy.py` measured 7 million arguments of all sizes. The worst errors were 0.77 ulp for `sin`, 0.76 for `cos`
//! and `atan`, and 0.89 for `atan2`.
//!
//! **Special arguments** get what C's standard asks for. A sine or cosine of an infinity or a NaN is NaN. An odd
//! function keeps the sign of a zero. `atan2` tells the sides of its cut apart by the sign of a zero, and takes
//! two infinities for a diagonal. Nothing panics, and nothing loops.
//!
//! **Method:** that of Sun's fdlibm, written anew. An angle loses its nearest multiple of a quarter turn, a slope
//! that of a nearby angle, and a polynomial does the rest. `accuracy.py coefficients` works out all the constants.

mod arc;
mod huge;
#[cfg(test)]
mod tests;
mod turns;
mod waves;

use waves::{cos_near, sin_near};

/// Below this size an angle is its own sine and arctangent. It is 2^-27.
const TINY: f64 = 7.450580596923828e-9;
const EIGHTH_TURN: f64 = std::f64::consts::FRAC_PI_4;

#[inline]
pub fn sin(x: f64) -> f64 {
    if x.abs() <= EIGHTH_TURN {
        return if x.abs() < TINY { x } else { sin_near(x, 0.0) };
    }
    let rest = turns::reduce(x);
    match rest.quarters {
        0 => sin_near(rest.high, rest.low),
        1 => cos_near(rest.high, rest.low),
        2 => -sin_near(rest.high, rest.low),
        _ => -cos_near(rest.high, rest.low),
    }
}

#[inline]
pub fn cos(x: f64) -> f64 {
    if x.abs() <= EIGHTH_TURN {
        return cos_near(x, 0.0);
    }
    let rest = turns::reduce(x);
    match rest.quarters {
        0 => cos_near(rest.high, rest.low),
        1 => -sin_near(rest.high, rest.low),
        2 => -cos_near(rest.high, rest.low),
        _ => sin_near(rest.high, rest.low),
    }
}

/// The same as `(sin(x), cos(x))`, to the bit, in less time.
#[inline]
pub fn sin_cos(x: f64) -> (f64, f64) {
    if x.abs() <= EIGHTH_TURN {
        return (if x.abs() < TINY { x } else { sin_near(x, 0.0) }, cos_near(x, 0.0));
    }
    let rest = turns::reduce(x);
    let (sin, cos) = (sin_near(rest.high, rest.low), cos_near(rest.high, rest.low));
    match rest.quarters {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

/// Between -pi/2 and pi/2.
#[inline]
pub fn atan(slope: f64) -> f64 {
    arc::atan(slope)
}

/// The angle from the x axis to the point `(x, y)`, between -pi and pi.
#[inline]
pub fn atan2(y: f64, x: f64) -> f64 {
    arc::atan2(y, x)
}
