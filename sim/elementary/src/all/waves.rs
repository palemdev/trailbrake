//! The sine and cosine of an angle of at most an eighth of a turn.
//!
//! The angle is `x + low`, where `low` is less than half an ulp of `x`: a reduced angle needs more bits than a
//! float has.

/// With `z = x^2`, `sin x` is `x + x z (SIN[0] + SIN[1] z + ..)`, to within 2^-57 of itself.
const SIN: [f64; 6] = [
    -0.16666666666666632,
    0.008333333333322418,
    -0.00019841269829812066,
    2.755731369363644e-6,
    -2.505075841826956e-8,
    1.5896815007836776e-10,
];

/// `cos x` is `1 - z / 2 + z^2 (COS[0] + COS[1] z + ..)`, to within 2^-60.
const COS: [f64; 6] = [
    0.041666666666666644,
    -0.0013888888888882061,
    2.480158729442023e-5,
    -2.755731576479866e-7,
    2.0875912664852156e-9,
    -1.1369298846560313e-11,
];

/// `x` isn't tiny, or a zero would lose its sign.
#[inline]
pub(super) fn sin_near(x: f64, low: f64) -> f64 {
    let z = x * x;
    let w = z * z;
    let cube = x * z;
    let rest = (SIN[1] + z * SIN[2]) + w * ((SIN[3] + z * SIN[4]) + w * SIN[5]);
    // `low` adds `low cos x`, for which `low (1 - z / 2)` is enough.
    x - ((z * (0.5 * low - cube * rest) - low) - cube * SIN[0])
}

#[inline]
pub(super) fn cos_near(x: f64, low: f64) -> f64 {
    let z = x * x;
    let w = z * z;
    let rest = w * ((COS[0] + z * COS[1]) + w * ((COS[2] + z * COS[3]) + w * (COS[4] + z * COS[5])));
    // What `1 - half` loses comes back with the small terms. `low` takes away `low sin x`.
    let half = 0.5 * z;
    let most = 1.0 - half;
    most + (((1.0 - most) - half) + (rest - x * low))
}
