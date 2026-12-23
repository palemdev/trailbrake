//! Functions of plain numbers.

use std::f64::consts::{PI, TAU};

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

/// `clamp`, but 0 for what isn't finite. For what comes from a device or a file.
pub fn clamp_finite(x: f64, low: f64, high: f64) -> f64 {
    if x.is_finite() { clamp(x, low, high) } else { 0.0 }
}

/// Whether `x` is in `low..=high`, which NaN never is.
pub fn is_within(x: f64, low: f64, high: f64) -> bool {
    x >= low && x <= high
}

/// `share` of the way from `a` to `b`: `a` at 0 and `b` at 1. Not limited to that range.
pub fn blend(a: f64, b: f64, share: f64) -> f64 {
    a + (b - a) * share
}

/// From 0 at `low` to 1 at `high`, level at both. `low` has to be less than `high`. NaN gives 0.
pub fn smooth_step(low: f64, high: f64, x: f64) -> f64 {
    let share = clamp((x - low) / (high - low), 0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// From `from` by `step` towards `to`, but no further. `step` isn't negative. A NaN in either end gives `to`.
pub fn toward(from: f64, to: f64, step: f64) -> f64 {
    if to > from + step {
        from + step
    } else if to < from - step {
        from - step
    } else {
        to
    }
}

/// An angle without its whole turns, from -pi to pi. NaN if it isn't finite.
pub fn wrap_half(angle: f64) -> f64 {
    let rest = angle % TAU;
    if rest > PI {
        rest - TAU
    } else if rest < -PI {
        rest + TAU
    } else {
        rest
    }
}

/// An angle without its whole turns, at least 0 and less than 2 pi. NaN if it isn't finite.
pub fn wrap_turn(angle: f64) -> f64 {
    let rest = angle % TAU;
    let positive = if rest < 0.0 { rest + TAU } else { rest };
    // A tiny negative angle has just become 2 pi itself.
    if positive >= TAU { 0.0 } else { positive }
}

/// `share` of the way from angle `a` to angle `b`, the shorter way round. It isn't wrapped again.
pub fn blend_angle(a: f64, b: f64, share: f64) -> f64 {
    a + wrap_half(b - a) * share
}
