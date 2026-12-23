//! How near each tyre is to the end of its grip.

use s2_math::{clamp, divide_or};
use s2_sim::{Car, State};
use s2_tyre::MagicFormula;

/// Slips beyond this, in the formula's own unit, don't count as a peak.
const GREATEST_PEAK: f64 = 20.0;
/// Of the slip that gives the most force: where a tyre comes near its limit, and where it clearly slides. Between
/// them the force hardly changes.
const NEAR: f64 = 0.75;
const SLIDING: f64 = 1.2;
/// Below this speed in m/s a wheel isn't called locked, and one that doesn't turn either isn't sliding.
const SLOW: f64 = 1.0;
/// A wheel is locked if its tread moves at less than this share of the car's speed.
const LOCKED_SHARE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Calm,
    Near,
    /// Beyond the slip with the most force, to the side, under power or under braking.
    Sliding,
    /// The brakes hold the wheel still while the car moves.
    Locked,
}

/// What the display needs to know of one tyre model.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    tyre: MagicFormula,
    /// The slips with the most force, in the formula's own unit.
    peak_forward: f64,
    peak_left: f64,
}

/// Where `sin(C atan(x - E (x - atan(x))))` has its greatest value.
fn peak(shape: f64, curvature: f64) -> f64 {
    let wanted = (0.5 * std::f64::consts::PI / shape.max(1.01)).tan();
    let (mut low, mut high) = (0.0, GREATEST_PEAK);
    for _ in 0..50 {
        let middle = 0.5 * (low + high);
        if middle - curvature * (middle - middle.atan()) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

impl Limits {
    pub(super) fn of(tyre: &MagicFormula) -> Limits {
        Limits {
            tyre: *tyre,
            peak_forward: peak(tyre.shape_forward, tyre.curvature_forward),
            peak_left: peak(tyre.shape_left, tyre.curvature_left),
        }
    }

    /// What turns a slip into the formula's own, which is less for a tyre with more friction.
    fn scale(&self, grip: f64, stiffness: f64, shape: f64, load: f64) -> f64 {
        let excess = divide_or(load, self.tyre.nominal_load, 1.0) - 1.0;
        let friction = grip * clamp(1.0 - self.tyre.load_sensitivity * excess, 0.2, 2.0);
        divide_or(stiffness, shape * friction, 0.0)
    }

    /// The tyre's slip as a share of the slip with the most force, on dry ground. Camber isn't in it.
    pub(super) fn used(&self, slip_ratio: f64, slip_tangent: f64, load: f64) -> f64 {
        let tyre = &self.tyre;
        let forward = slip_ratio * self.scale(tyre.grip_forward, tyre.stiffness_forward, tyre.shape_forward, load);
        let left = slip_tangent * self.scale(tyre.grip_left, tyre.stiffness_left, tyre.shape_left, load);
        let (x, y) = (divide_or(forward, self.peak_forward, 0.0), divide_or(left, self.peak_left, 0.0));
        (x * x + y * y).sqrt()
    }
}

/// The state of one tyre whose slip is `used` times that with the most force. `radius` is the wheel's.
pub(super) fn grip(state: &State, wheel: usize, used: f64, load: f64, radius: f64) -> Grip {
    let speed = state.chassis.velocity.length();
    let tread = state.powertrain.wheel_spin[wheel.min(3)].abs() * radius;
    // At rest the slip is the twist of a tyre that holds the car, and in the air it means nothing.
    if !(load > 0.0) || !(speed > SLOW || tread > SLOW) {
        Grip::Calm
    } else if speed > SLOW && tread < LOCKED_SHARE * speed && used > SLIDING {
        Grip::Locked
    } else if used > SLIDING {
        Grip::Sliding
    } else if used > NEAR {
        Grip::Near
    } else {
        Grip::Calm
    }
}

/// The load of each wheel in N when the car stands on level ground.
pub(super) fn loads_at_rest(car: &Car) -> [f64; 4] {
    let chassis = &car.chassis;
    let (front, rear) = (&chassis.front, &chassis.rear);
    let share = clamp(divide_or(-rear.position, front.position - rear.position, 0.5), 0.0, 1.0);
    let on_front = s2_chassis::GRAVITY * (0.5 * chassis.sprung_mass * share + front.unsprung_mass);
    let on_rear = s2_chassis::GRAVITY * (0.5 * chassis.sprung_mass * (1.0 - share) + rear.unsprung_mass);
    [on_front, on_front, on_rear, on_rear]
}
