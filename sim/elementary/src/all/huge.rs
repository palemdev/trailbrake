//! The same as `turns`, for any angle, by the method of Payne and Hanek.
//!
//! An angle is a whole number of 53 bits times a power of two. Its number of quarter turns is that times 2/pi, of
//! which only some binary digits matter: the first ones give whole turns, and the last ones next to nothing.

use super::turns::Rest;

/// 64 zeros and then 2/pi, in binary after the point.
const DIGITS: [u64; 20] = [
    0x0000_0000_0000_0000,
    0xa2f9_836e_4e44_1529,
    0xfc27_57d1_f534_ddc0,
    0xdb62_9599_3c43_9041,
    0xfe51_63ab_debb_c561,
    0xb724_6e3a_424d_d2e0,
    0x0649_2eea_09d1_921c,
    0xfe1d_eb1c_b129_a73e,
    0xe882_35f5_2ebb_4484,
    0xe99c_7026_b45f_7e41,
    0x3991_d639_8353_39f4,
    0x9c84_5f8b_bdf9_283b,
    0x1ff8_97ff_de05_980f,
    0xef2f_118b_5a0a_6d1f,
    0x6d36_7ecf_27cb_09b7,
    0x4f46_3f66_9e5f_ea2d,
    0x7527_bac7_ebe5_f17b,
    0x3d07_39f7_8a52_92ea,
    0x6bfb_5fb1_1f8d_5d08,
    0x5603_3046_fc7b_6bab,
];

/// A quarter turn: a float, the first 26 bits of that float and the others, and what the float lacks.
const QUARTER: f64 = std::f64::consts::FRAC_PI_2;
const QUARTER_TOP: f64 = 1.5707963109016418;
const QUARTER_BOTTOM: f64 = 1.5893254712295857e-8;
const QUARTER_LOW: f64 = 6.123233995736766e-17;

const FRACTION: u64 = (1 << 52) - 1;
/// 2^-53
const LAST_PLACE: f64 = 1.1102230246251565e-16;

/// `x` is at least an eighth of a turn in size, or not finite.
#[inline(never)]
pub(super) fn reduce(x: f64) -> Rest {
    if !x.is_finite() {
        return Rest { quarters: 0, high: f64::NAN, low: 0.0 };
    }
    let rest = reduce_size(x.abs());
    if x > 0.0 {
        rest
    } else {
        Rest { quarters: (4 - rest.quarters) & 3, high: -rest.high, low: -rest.low }
    }
}

fn reduce_size(size: f64) -> Rest {
    let exponent = (size.to_bits() >> 52) as usize;
    let whole = (size.to_bits() & FRACTION) | (FRACTION + 1);

    // `size` is `whole` * 2^(exponent - 1075). The first digit to matter is the one worth 2 quarter turns, after
    // the product. So this has two bits before the point, and 190 after it.
    let start = exponent.saturating_sub(1013);
    let bottom = digits(start + 128) as u128 * whole as u128;
    let middle = digits(start + 64) as u128 * whole as u128 + (bottom >> 64);
    let top = digits(start).wrapping_mul(whole).wrapping_add((middle >> 64) as u64);
    let above = (top as u128) << 64 | (middle as u64) as u128;
    let below = bottom as u64;

    // The nearest multiple may be the next one, and then the rest is negative.
    let quarters = (top >> 62) + ((top >> 61) & 1);
    let is_negative = (top >> 61) & 1 == 1;
    let (above, below) =
        if is_negative { ((!above).wrapping_add((below == 0) as u128), below.wrapping_neg()) } else { (above, below) };
    let above = above & (u128::MAX >> 2);

    // No float comes closer to a multiple than 2^-62 or so, so there are digits left.
    let zeros = above.leading_zeros().min(127).max(2);
    let fraction = above << zeros | (((below as u128) << 64) >> (128 - zeros));
    let scale = f64::from_bits((1025 - zeros as u64) << 52);
    let high = (fraction >> 75) as u64 as f64 * LAST_PLACE * scale;
    let low = ((fraction >> 22) as u64 & (2 * FRACTION + 1)) as f64 * LAST_PLACE * LAST_PLACE * scale;
    in_radians(quarters & 3, if is_negative { -high } else { high }, if is_negative { -low } else { low })
}

/// The 64 digits from this one on.
fn digits(start: usize) -> u64 {
    let (word, shift) = ((start / 64).min(18), start % 64);
    if shift == 0 { DIGITS[word] } else { DIGITS[word] << shift | DIGITS[word + 1] >> (64 - shift) }
}

/// Takes a rest of `high + low` quarter turns.
fn in_radians(quarters: u64, high: f64, low: f64) -> Rest {
    // A product of two halves of 26 or 27 bits is exact, so this finds what `high * QUARTER` rounds away.
    let high_top = f64::from_bits(high.to_bits() & !0x7ff_ffff);
    let high_bottom = high - high_top;
    let product = high * QUARTER;
    let lost = ((high_top * QUARTER_TOP - product) + high_top * QUARTER_BOTTOM + high_bottom * QUARTER_TOP)
        + high_bottom * QUARTER_BOTTOM;
    let tail = lost + (high * QUARTER_LOW + low * QUARTER);
    let sum = product + tail;
    Rest { quarters, high: sum, low: tail - (sum - product) }
}
