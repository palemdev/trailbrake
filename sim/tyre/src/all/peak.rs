//! Where a tyre pushes hardest.

use math::divide_or;

use super::{MagicFormula, TyreState};

/// Slips beyond this, in the formula's own unit, don't count as a peak.
const GREATEST_PEAK: f64 = 20.0;

/// The slips with the most force, each alone. They depend only on the shape of the curves, so one of these serves the
/// tyre on any ground and under any load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    /// In the formula's own unit.
    forward: f64,
    left: f64,
}

/// Where `sin(C atan(x - E (x - atan(x))))` has its greatest value.
fn peak(shape: f64, curvature: f64) -> f64 {
    let (sin, cos) = elementary::sin_cos(0.5 * std::f64::consts::PI / shape.max(1.01));
    let wanted = divide_or(sin, cos, GREATEST_PEAK);
    let (mut low, mut high) = (0.0, GREATEST_PEAK);
    for _ in 0..50 {
        let middle = 0.5 * (low + high);
        if middle - curvature * (middle - elementary::atan(middle)) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

impl MagicFormula {
    /// It takes some microseconds, so find it once for a car.
    pub fn peak(&self) -> Peak {
        Peak {
            forward: peak(self.shape_forward, self.curvature_forward),
            left: peak(self.shape_left, self.curvature_left),
        }
    }

    /// The slip ratio and the slip tangent with the most force under `load`. `peak` is this tyre's.
    pub fn peak_slips(&self, peak: &Peak, load: f64) -> (f64, f64) {
        let (forward, left) = self.slip_scales(load);
        (divide_or(peak.forward, forward, 0.0), divide_or(peak.left, left, 0.0))
    }

    /// Both slips together, as a share of the slip with the most force under `load`. Camber isn't in it.
    pub fn grip_used(&self, peak: &Peak, state: &TyreState, load: f64) -> f64 {
        let (forward, left) = self.slip_scales(load);
        let forward = divide_or(state.slip_ratio * forward, peak.forward, 0.0);
        let left = divide_or(state.slip_tangent * left, peak.left, 0.0);
        (forward * forward + left * left).sqrt()
    }
}
