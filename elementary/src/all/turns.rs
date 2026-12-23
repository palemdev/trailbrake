//! Takes the nearest multiple of a quarter turn from an angle.

use super::huge;

/// What is left of an angle: `high + low`, at most an eighth of a turn, and `low` less than half an ulp of `high`.
pub(super) struct Rest {
    /// The quarter turns that were taken away, from 0 to 3. Whole turns don't count.
    pub(super) quarters: u64,
    pub(super) high: f64,
    pub(super) low: f64,
}

/// Up to this size, the number of quarter turns has at most 20 bits.
const GREATEST: f64 = 1.6e6;
const QUARTERS_PER_RADIAN: f64 = 0.6366197723675814;
/// 1.5 * 2^52. A number of quarter turns that is added to it is rounded to a whole one, in its lowest bits.
const WHOLE: f64 = 6755399441055744.0;
/// A quarter turn in three parts. The first two have 33 bits, so that 20 bits times one of them is exact.
const QUARTER: [f64; 3] = [1.5707963267341256, 6.077100506303966e-11, 2.0222662487959506e-21];
/// 2^-60
const TOO_CLOSE: f64 = 8.673617379884035e-19;

#[inline]
pub(super) fn reduce(x: f64) -> Rest {
    if !(x.abs() <= GREATEST) {
        return huge::reduce(x);
    }
    let shifted = x * QUARTERS_PER_RADIAN + WHOLE;
    let count = shifted - WHOLE;

    // Both steps are exact, once `lost` has what the second one rounds away.
    let first = x - count * QUARTER[0];
    let second = count * QUARTER[1];
    let near = first - second;
    let back = near - first;
    let lost = (first - (near - back)) - (second + back);

    let tail = lost - count * QUARTER[2];
    let high = near + tail;
    // The parts are off by about `count` * 2^-118. That is too much for an angle this close to a multiple.
    if high.abs() < count.abs() * TOO_CLOSE {
        return huge::reduce(x);
    }
    Rest { quarters: shifted.to_bits() & 3, high, low: tail - (high - near) }
}
