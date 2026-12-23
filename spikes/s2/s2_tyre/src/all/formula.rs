//! The Magic Formula `sin(C atan(B x - E (B x - atan(B x))))`, for a peak of 1.

/// `B`, which makes the slope at zero slip `stiffness` times the load.
pub(super) fn slip_scale(stiffness: f64, shape: f64, friction: f64) -> f64 {
    s2_math::divide_or(stiffness, shape * friction.max(1e-3), 0.0)
}

/// The curve at `slip`, which is `B x` and not negative. It stays within 0 and 1. `angle` is the slip's arctangent.
fn curve(slip: f64, angle: f64, shape: f64, curvature: f64) -> f64 {
    let bent = slip - curvature * (slip - angle);
    elementary::sin(shape * elementary::atan(bent))
}

/// The curve divided by the slip. Multiplying by each part of a combined slip then splits the
/// force between the two directions, which keeps it inside the friction ellipse.
pub(super) fn force_per_slip(slip: f64, angle: f64, shape: f64, curvature: f64) -> f64 {
    if slip > 1e-9 { curve(slip, angle, shape, curvature) / slip } else { shape }
}
