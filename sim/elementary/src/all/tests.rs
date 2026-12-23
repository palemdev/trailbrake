//! The tables are what `accuracy.py tests` prints: arguments, and the float nearest to the true value.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use super::{atan, atan2, cos, sin, sin_cos};

const SIN: [(f64, f64); 16] = [
    (-0.007313, -0.0073129348170054165),
    (0.486407, 0.4674526352269977),
    (0.369284, 0.36094779295038854),
    (-1.469586, -0.994882605462123),
    (-0.073039, -0.07297407718190005),
    (-0.808143, -0.723005527682717),
    (303.185945, 0.9997523915502666),
    (577446.702271, 0.018606305374944995),
    (5.319372648326541e+255, 1.0),
    (9.130679891308386e+16, 6.780074343220099e-15),
    (6.0221409e+23, -0.9914474694943038),
    (1e+22, -0.8522008497671888),
    (8.98846567431158e+307, 0.563127779850884),
    (1.7976931348623157e+308, 0.004961954789184062),
    (3.141592653589793, 1.2246467991473532e-16),
    (1.5707963267948966, 1.0),
];
const COS: [(f64, f64); 16] = [
    (-0.007313, 0.9999732601346709),
    (0.486407, 0.8840181184904161),
    (0.369284, 0.9325860232516052),
    (-1.469586, 0.10103762343254928),
    (-0.073039, 0.9973338378193383),
    (-0.808143, 0.6908422446117753),
    (303.185945, -0.02225209180104899),
    (577446.702271, -0.9998268877162158),
    (5.319372648326541e+255, -4.687165924254628e-19),
    (9.130679891308386e+16, 1.0),
    (6.0221409e+23, -0.13050638004841517),
    (1e+22, 0.523214785395139),
    (8.98846567431158e+307, -0.826369834614148),
    (1.7976931348623157e+308, -0.9999876894265599),
    (3.141592653589793, -1.0),
    (1.5707963267948966, 6.123233995736766e-17),
];
const ATAN: [(f64, f64); 10] = [
    (-0.008123, -0.008122821346753852),
    (-0.377322, -0.3608048406100623),
    (0.402918, 0.38301936047731383),
    (-0.134466, -0.13366424882380315),
    (0.734384, 0.6334317297323033),
    (-1.991576, -1.1054582231081218),
    (-0.327677, -0.3166512455038664),
    (3.544641, 1.2958265218990148),
    (-54.247556, -1.5523644042179903),
    (890541391.107845, 1.5707963256719841),
];
const ATAN2: [(f64, f64, f64); 12] = [
    (0.080285, -0.093882, 2.4341052151267357),
    (-0.949108, 0.082825, -1.4837506928877369),
    (0.878298, -0.237592, 1.8349872752688725),
    (-0.566801, -0.155767, -1.8389931335935767),
    (-7.535347, -4.452933, -2.1045269402833133),
    (-0.993799, -0.067004, -1.6381165278452954),
    (-4.270649, -4.306135, -2.360331914839312),
    (-4.499503, -0.646345, -1.7134684210303086),
    (0.03, 0.999, 0.030021007857168925),
    (-1e-200, 3e-200, -0.3217505543966422),
    (1e+300, -3e+300, 2.819842099193151),
    (3e-310, 1e-310, 1.2490457723982544),
];

const TINIEST: f64 = 5e-324;
const MAX: f64 = f64::MAX;
const INFINITY: f64 = f64::INFINITY;
const NAN: f64 = f64::NAN;

/// The same float or the next one. A result with an error below 1 ulp can't be further from the nearest float.
fn is_close(a: f64, b: f64) -> bool {
    a.to_bits().abs_diff(b.to_bits()) <= 1
}

fn is_same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

#[test]
fn agrees_with_the_true_values() {
    for (x, wanted) in SIN {
        assert!(is_close(sin(x), wanted) && is_close(sin(-x), -wanted));
    }
    for (x, wanted) in COS {
        assert!(is_close(cos(x), wanted) && is_close(cos(-x), wanted));
    }
    for (x, wanted) in ATAN {
        assert!(is_close(atan(x), wanted) && is_close(atan(-x), -wanted));
    }
    for (y, x, wanted) in ATAN2 {
        assert!(is_close(atan2(y, x), wanted) && is_close(atan2(-y, x), -wanted));
    }
}

/// One float of every size, with both signs. This also takes every path through the reduction of huge angles.
#[test]
fn holds_for_every_size() {
    let mut fraction = 0x9_e377_9b97_f4a7;
    for exponent in 0..2047u64 {
        fraction = (fraction * 5 + 1) & ((1 << 52) - 1);
        let x = f64::from_bits(exponent << 52 | fraction);
        let (s, c) = (sin(x), cos(x));
        assert!((s * s + c * c - 1.0).abs() < 1e-15);
        assert!(is_same(sin(-x), -s) && is_same(cos(-x), c));
        let both = sin_cos(x);
        assert!(is_same(both.0, s) && is_same(both.1, c));
        let angle = atan(x);
        assert!(angle >= 0.0 && angle <= FRAC_PI_2 && is_same(atan(-x), -angle));
        assert!(is_close(atan2(x, 1.0), angle) && is_close(atan2(x, x), FRAC_PI_4));
    }
}

#[test]
fn sin_cos_is_both() {
    for i in -4000..4000 {
        let x = i as f64 * 0.01;
        let (s, c) = sin_cos(x);
        assert!(is_same(s, sin(x)) && is_same(c, cos(x)));
    }
}

#[test]
fn zeros_keep_their_sign() {
    assert!(is_same(sin(0.0), 0.0) && is_same(sin(-0.0), -0.0));
    assert!(is_same(sin_cos(-0.0).0, -0.0) && is_same(cos(-0.0), 1.0));
    assert!(is_same(atan(0.0), 0.0) && is_same(atan(-0.0), -0.0));
    assert!(is_same(sin(-TINIEST), -TINIEST) && is_same(atan(-TINIEST), -TINIEST));
}

#[test]
fn what_is_no_number_gives_none() {
    for x in [NAN, INFINITY, -INFINITY] {
        assert!(sin(x).is_nan() && cos(x).is_nan());
        assert!(sin_cos(x).0.is_nan() && sin_cos(x).1.is_nan());
    }
    assert!(atan(NAN).is_nan() && atan2(NAN, 1.0).is_nan() && atan2(1.0, NAN).is_nan());
    assert!(atan2(NAN, INFINITY).is_nan() && atan2(0.0, NAN).is_nan());
}

#[test]
fn arctangent_ends_at_a_quarter_turn() {
    for x in [1e9, 1e300, MAX, INFINITY] {
        assert!((atan(x) - FRAC_PI_2).abs() < 2e-9 && is_same(atan(-x), -atan(x)));
    }
    assert!(is_same(atan(INFINITY), FRAC_PI_2) && is_same(atan(MAX), FRAC_PI_2));
}

#[test]
fn atan2_knows_every_edge() {
    let edges = [
        // On the x axis, where the sign of a zero counts.
        (0.0, 1.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, -0.0, PI),
        (0.0, -1.0, PI),
        (0.0, TINIEST, 0.0),
        (0.0, -TINIEST, PI),
        // On the y axis.
        (1.0, 0.0, FRAC_PI_2),
        (1.0, -0.0, FRAC_PI_2),
        (TINIEST, -0.0, FRAC_PI_2),
        // On a diagonal.
        (1.0, 1.0, FRAC_PI_4),
        (1.0, -1.0, 3.0 * FRAC_PI_4),
        (MAX, MAX, FRAC_PI_4),
        (TINIEST, TINIEST, FRAC_PI_4),
        (TINIEST, -TINIEST, 3.0 * FRAC_PI_4),
        // Far out.
        (INFINITY, INFINITY, FRAC_PI_4),
        (INFINITY, -INFINITY, 3.0 * FRAC_PI_4),
        (INFINITY, 1.0, FRAC_PI_2),
        (INFINITY, -MAX, FRAC_PI_2),
        (1.0, INFINITY, 0.0),
        (1.0, -INFINITY, PI),
        (0.0, -INFINITY, PI),
        // A slope too large or too small for a float.
        (MAX, TINIEST, FRAC_PI_2),
        (TINIEST, MAX, 0.0),
        (TINIEST, -MAX, PI),
        (TINIEST, 1.0, TINIEST),
    ];
    for (y, x, wanted) in edges {
        assert!(is_same(atan2(y, x), wanted) && is_same(atan2(-y, x), -wanted));
    }
}
