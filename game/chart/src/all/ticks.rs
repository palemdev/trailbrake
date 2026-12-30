//! Even numbers for the lines behind a curve.

/// From where to where, in steps of 1, 2 or 5 times a power of ten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ticks {
    pub first: f64,
    pub step: f64,
    pub count: usize,
}

impl Ticks {
    /// They reach at least from `least` to `most`, in at most about `most_steps` steps.
    pub fn around(least: f64, most: f64, most_steps: usize) -> Ticks {
        let (least, most) = if least.is_finite() && most.is_finite() && least <= most { (least, most) } else { (0.0, 1.0) };
        // Nothing at all, such as a brake that nobody touched, lies at the bottom.
        let most = if least == 0.0 && most == 0.0 { 1.0 } else { most };
        // One value alone is in the middle.
        let room = if most - least > 1e-6 * least.abs().max(most.abs()).max(1e-3) { 0.0 } else { 0.5 * most.abs().max(1.0) };
        let (least, most) = (least - room, most + room);
        let step = step_for((most - least) / most_steps.max(1) as f64);
        let first = (least / step + 1e-6).floor();
        let last = (most / step - 1e-6).ceil();
        let count = ((last - first).max(1.0) as usize).min(2 * most_steps.max(1)) + 1;
        Ticks { first: first * step, step, count }
    }

    pub fn last(&self) -> f64 {
        self.at(self.count - 1)
    }

    pub fn at(&self, number: usize) -> f64 {
        self.first + self.step * number as f64
    }

    /// Where a value is between the first and the last one, from 0 to 1.
    pub fn share(&self, value: f64) -> f64 {
        let share = (value - self.first) / (self.last() - self.first);
        if share.is_finite() { share.max(0.0).min(1.0) } else { 0.0 }
    }

    /// With as many places as the step has.
    pub fn text(&self, number: usize) -> String {
        let places = if self.step >= 1.0 { 0 } else { (-self.step.log10()).ceil().max(0.0).min(6.0) as usize };
        let value = self.at(number);
        // No -0.
        let value = if value.abs() < 0.01 * self.step { 0.0 } else { value };
        format!("{value:.places$}")
    }
}

/// The smallest even step that is no less than this.
pub(super) fn step_for(least: f64) -> f64 {
    if !(least > 1e-9 && least < 1e12) {
        return if least >= 1e12 { 1e12 } else { 1e-9 };
    }
    let power = 10.0_f64.powi(least.log10().floor() as i32);
    for even in [1.0, 2.0, 5.0] {
        if even * power >= 0.999999 * least {
            return even * power;
        }
    }
    10.0 * power
}
