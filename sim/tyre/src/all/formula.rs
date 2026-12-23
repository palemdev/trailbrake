//! The Magic Formula `sin(C atan(B x - E (B x - atan(B x))))`, for a peak of 1.

/// `B`, which makes the slope at zero slip `stiffness` times the load.
pub(super) fn slip_scale(stiffness: f64, shape: f64, friction: f64) -> f64 {
    math::divide_or(stiffness, shape * friction.max(1e-3), 0.0)
}

/// The curve divided by the slip, and how far the tyre is from its peak: 1 without slip, and 0 at the peak and beyond.
/// `slip` is `B x` and not negative, and `angle` is its arctangent. The curve stays within 0 and 1.
///
/// Multiplying by each part of a combined slip then splits the force between the two directions, which keeps it inside
/// the friction ellipse.
pub(super) fn force_per_slip(slip: f64, angle: f64, shape: f64, curvature: f64) -> (f64, f64) {
    if !(slip > 1e-9) {
        return (shape, 1.0);
    }
    let bent = slip - curvature * (slip - angle);
    let (curve, rest) = elementary::sin_cos(shape * elementary::atan(bent));
    (curve / slip, rest.max(0.0))
}
