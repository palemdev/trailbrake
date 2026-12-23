//! One tyre on a flat belt: it holds a slip until the forces are steady.

use tb_types::{DT, Surface};
use tyre::{MagicFormula, TyreInput, TyreModel, TyreOutput, TyreState};

pub const RADIUS: f64 = 0.302;
/// Between the static loads of the roadster's two axles. The tyres' data is for this one.
pub const LOAD: f64 = 2500.0;
pub const SPEED: f64 = 20.0;
pub const UNSTRESSED: TyreState = TyreState { slip_ratio: 0.0, slip_tangent: 0.0 };
pub const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// The tyre on this ground, as `sim` puts it there.
pub fn on(tyre: &MagicFormula, surface: &Surface) -> MagicFormula {
    MagicFormula {
        grip_forward: tyre.grip_forward * surface.grip,
        grip_left: tyre.grip_left * surface.grip,
        rolling_resistance: tyre.rolling_resistance + surface.rolling_resistance,
        ..*tyre
    }
}

/// A wheel whose hub moves at `speed`, turned by the slip angle with this tangent.
pub fn slipping(speed: f64, slip_ratio: f64, slip_tangent: f64) -> TyreInput {
    TyreInput {
        load: LOAD,
        forward: speed,
        left: -slip_tangent * speed.abs(),
        spin: (speed + slip_ratio * speed.abs()) / RADIUS,
        radius: RADIUS,
        camber: 0.0,
        dt: DT,
    }
}

pub fn settled(tyre: &MagicFormula, input: &TyreInput) -> TyreOutput {
    let mut state = UNSTRESSED;
    for _ in 0..600 {
        tyre.step(&mut state, input);
    }
    tyre.step(&mut state, input)
}

/// The tangent of an angle in degrees.
pub fn tangent(degrees: f64) -> f64 {
    let (sin, cos) = elementary::sin_cos(degrees * DEGREE);
    math::divide_or(sin, cos, 0.0)
}

/// The greatest value of a curve over `count` steps, and where it is.
pub fn greatest(count: i32, step: f64, mut curve: impl FnMut(f64) -> f64) -> (f64, f64) {
    let (mut at, mut most) = (0.0, f64::MIN);
    for i in 0..count + 1 {
        let x = i as f64 * step;
        let y = curve(x);
        if y > most {
            (at, most) = (x, y);
        }
    }
    (at, most)
}
