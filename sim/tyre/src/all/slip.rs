//! How slip follows the motion of the contact patch.

use super::{TyreInput, TyreState};
use math::clamp;

/// Speeds in m/s beyond this are cut to it.
const GREATEST_SPEED: f64 = 1e4;
/// Below this speed in m/s, slip gets damping from the sliding speed itself. Rolling damps it above.
const DAMPED_BELOW: f64 = 5.0;
/// Seconds of sliding that the damping adds to the tyre's deflection, and the greatest damping in
/// N s/m. Beyond that, a light wheel with a heavy load would be unstable at a step of 1 ms.
const DAMPING_TIME: f64 = 0.02;
const GREATEST_DAMPING: f64 = 1e4;
/// The greatest combined slip at rest, in the formula's own unit, and what each m/s adds. The first is below the peak
/// of the curve. More would hold on steeper slopes than 60%, but a car that stops sideways would spring back further.
const SLIP_AT_REST: f64 = 0.8;
const SLIP_PER_SPEED: f64 = 4.0;
/// An unloaded tyre loses its slip as if it rolled at least this fast, in m/s.
const RELEASE_SPEED: f64 = 5.0;

pub(super) struct Motion {
    /// The hub's velocity over the ground.
    pub(super) forward: f64,
    pub(super) left: f64,
    pub(super) radius: f64,
    /// Sliding of the tread, in the direction of the force that it causes.
    slide_forward: f64,
    slide_left: f64,
    dt: f64,
}

impl Motion {
    pub(super) fn of(input: &TyreInput) -> Motion {
        let forward = bounded(input.forward);
        let radius = input.radius.min(10.0).max(0.0);
        let surface = bounded(input.spin * radius);
        let left = bounded(input.left);
        Motion {
            forward,
            left,
            radius,
            slide_forward: surface - forward,
            slide_left: -left,
            dt: clamp(input.dt, 0.0, 0.1),
        }
    }

    /// The power in W that these forces on the tread turn into heat, never negative. A tyre that springs back gives none.
    /// A NaN stays one.
    pub(super) fn power(&self, forward: f64, left: f64) -> f64 {
        let power = forward * self.slide_forward + left * self.slide_left;
        if power < 0.0 { 0.0 } else { power }
    }

    /// Zero only if the wheel neither rolls nor slides.
    fn total_speed(&self) -> f64 {
        self.forward.abs() + self.slide_forward.abs() + self.slide_left.abs()
    }

    /// 1 at rest, falling smoothly to 0 at `DAMPED_BELOW`.
    pub(super) fn damped_share(&self) -> f64 {
        let part = clamp(self.total_speed() / DAMPED_BELOW, 0.0, 1.0);
        0.5 + 0.5 * elementary::cos(std::f64::consts::PI * part)
    }

    /// The slips to add for damping, which counts by `share`. `stiffness` is in N, that of the slip which is lagged.
    pub(super) fn damping_forward(&self, share: f64, relaxation: f64, stiffness: f64) -> f64 {
        self.slide_forward * share * damping(relaxation, stiffness)
    }

    pub(super) fn damping_left(&self, share: f64, relaxation: f64, stiffness: f64) -> f64 {
        self.slide_left * share * damping(relaxation, stiffness)
    }
}

/// Slip for each m/s of sliding.
fn damping(relaxation: f64, stiffness: f64) -> f64 {
    let wanted = math::divide_or(DAMPING_TIME, relaxation, 0.0);
    wanted.min(math::divide_or(GREATEST_DAMPING, stiffness, wanted))
}

/// A NaN stays one, so that the simulation notices it.
fn bounded(speed: f64) -> f64 {
    if speed > GREATEST_SPEED {
        GREATEST_SPEED
    } else if speed < -GREATEST_SPEED {
        -GREATEST_SPEED
    } else {
        speed
    }
}

/// One implicit step of `relaxation * slip' = slide - speed * slip`, which is stable at any speed.
fn lagged(slip: f64, slide: f64, speed: f64, relaxation: f64, dt: f64) -> f64 {
    let share = math::divide_or(dt, relaxation, 0.0);
    (slip + share * slide) / (1.0 + share * speed)
}

pub(super) fn follow(state: &mut TyreState, motion: &Motion, forward: f64, left: f64) {
    let speed = motion.forward.abs();
    state.slip_ratio = lagged(bounded(state.slip_ratio), motion.slide_forward, speed, forward, motion.dt);
    state.slip_tangent = lagged(bounded(state.slip_tangent), motion.slide_left, speed, left, motion.dt);
}

/// Lets the slip of a tyre in the air die away.
pub(super) fn release(state: &mut TyreState, motion: &Motion, forward: f64, left: f64) {
    let speed = motion.forward.abs().max(RELEASE_SPEED);
    state.slip_ratio = lagged(bounded(state.slip_ratio), 0.0, speed, forward, motion.dt);
    state.slip_tangent = lagged(bounded(state.slip_tangent), 0.0, speed, left, motion.dt);
}

/// Cuts the slip to what is left of it once the tread slides otherwise. On the road, slip that builds up is on its way
/// to `slide / speed` and never passes it. But where that value falls quickly, as at the end of a slide or where one
/// turns round, the lag keeps slip that nothing causes any more. The tyre would push on in the old direction and throw
/// the car back. So it keeps no more than a tyre at rest can.
fn lasting(slip: f64, slide: f64, speed: f64, scale: f64) -> f64 {
    let rest = math::divide_or(SLIP_AT_REST, scale, 0.0);
    let caused = math::divide_or(slide, speed.abs(), slide * 1e12);
    let (low, high) = (caused.min(0.0) - rest, caused.max(0.0) + rest);
    // A NaN stays one.
    if slip > high {
        high
    } else if slip < low {
        low
    } else {
        slip
    }
}

/// Cuts the slip to what the tyre can hold in this motion. Without it, a wheel that locks or spins would stop with a
/// slip of 1 or more and then push the car back.
pub(super) fn hold(state: &mut TyreState, motion: &Motion, scale_forward: f64, scale_left: f64) {
    state.slip_ratio = lasting(state.slip_ratio, motion.slide_forward, motion.forward, scale_forward);
    state.slip_tangent = lasting(state.slip_tangent, motion.slide_left, motion.forward, scale_left);
    let x = scale_forward * state.slip_ratio;
    let y = scale_left * state.slip_tangent;
    let size = (x * x + y * y).sqrt();
    let limit = SLIP_AT_REST + SLIP_PER_SPEED * motion.total_speed();
    if size > limit {
        state.slip_ratio *= limit / size;
        state.slip_tangent *= limit / size;
    }
}
