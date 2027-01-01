//! Tyre forces from slip.
//!
//! In the wheel's contact frame, x points where the wheel rolls, y to its left and z out of the ground.
//!
//! The slip in `TyreState` lags behind the wheel's motion by the relaxation length. At a standstill
//! that makes it the deflection of a spring, so a parked car is held without sliding.

mod formula;
mod ground;
mod peak;
mod rubber;
mod slip;
mod water;
#[cfg(test)]
mod tests;

use math::{clamp, is_within};
use slip::Motion;

pub use peak::Peak;
pub use rubber::{Rubber, Tread, Work};
pub use water::Water;

/// What one tyre keeps between steps: slip that lags behind by the relaxation length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreState {
    pub slip_ratio: f64,
    pub slip_tangent: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct TyreInput {
    /// Normal load in N, never negative.
    pub load: f64,
    /// Velocity of the contact patch over the ground in m/s, along the wheel and to its left.
    pub forward: f64,
    pub left: f64,
    /// Spin in rad/s, positive when rolling forward.
    pub spin: f64,
    /// Effective rolling radius in m.
    pub radius: f64,
    /// Radians, positive if the top of the wheel leans to its left.
    pub camber: f64,
    pub dt: f64,
}

/// Forces of the ground on the tyre in N, and moments in N m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreOutput {
    pub forward: f64,
    pub left: f64,
    /// Aligning moment about z, positive turning the wheel to the left.
    pub aligning: f64,
    /// Rolling resistance about the axle as the greatest moment that it can give, never negative. It
    /// acts like dry friction: all of it against a wheel that turns, and what it takes to hold one at rest.
    pub rolling: f64,
    /// The power in W that the tread turns into heat as it slides, never negative. On loose ground it is a part of the
    /// whole, since there the ground gives way too.
    pub sliding: f64,
}

/// `Rubber` says how warm and worn the tyre is, and what that leaves of its grip.
pub trait TyreModel {
    fn step(&self, state: &mut TyreState, input: &TyreInput) -> TyreOutput;
}

/// A Pacejka-style model with load sensitivity and combined slip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagicFormula {
    /// Peak friction at `nominal_load`, and the fraction of it that is lost when the load doubles.
    pub grip_forward: f64,
    pub grip_left: f64,
    pub load_sensitivity: f64,
    pub nominal_load: f64,
    /// Slip stiffness divided by load.
    pub stiffness_forward: f64,
    pub stiffness_left: f64,
    pub shape_forward: f64,
    pub shape_left: f64,
    pub curvature_forward: f64,
    pub curvature_left: f64,
    /// Lateral force per radian of camber and N of load.
    pub camber_thrust: f64,
    /// Pneumatic trail in m at zero slip.
    pub trail: f64,
    pub relaxation_forward: f64,
    pub relaxation_left: f64,
    /// Rolling resistance force divided by load. Together with the ground's, more than 0.03 means loose ground.
    pub rolling_resistance: f64,
}

/// Loads above this in N are cut to it, so that the forces stay finite.
const GREATEST_LOAD: f64 = 1e6;
/// The rolling speed in m/s at which the pneumatic trail reaches its full size.
const TRAIL_SPEED: f64 = 1.0;
/// How fast the pneumatic trail fades as the tyre starts to slide. A sixth of it is left at the peak of the side force,
/// and none from 1.4 times that slip on, which is at 13 degrees for the roadster's front tyres. Published tyres of this
/// size lose theirs between 7 and 14 degrees.
///
/// With 1.53 it would end right at the peak, as theirs does. But then the rear tyres steady the car less at the limit,
/// and after a swerve it takes 2.2 s to calm down. That was 1.4 s with a trail that never ended, and is 1.8 s now.
const TRAIL_SHAPE: f64 = 1.35;

const NO_FORCE: TyreOutput = TyreOutput { forward: 0.0, left: 0.0, aligning: 0.0, rolling: 0.0, sliding: 0.0 };

impl MagicFormula {
    /// Whether every parameter is finite and in a range that `step` can work with.
    pub fn is_valid(&self) -> bool {
        self.has_valid_grip() && self.has_valid_curves() && self.has_valid_lengths()
    }

    /// The same tyre with this share of its grip, on ground that adds this to its rolling resistance.
    pub fn with_grip(&self, share: f64, resistance: f64) -> MagicFormula {
        MagicFormula {
            grip_forward: self.grip_forward * share,
            grip_left: self.grip_left * share,
            rolling_resistance: self.rolling_resistance + resistance,
            ..*self
        }
    }

    fn has_valid_grip(&self) -> bool {
        is_within(self.grip_forward, 0.01, 5.0)
            && is_within(self.grip_left, 0.01, 5.0)
            && is_within(self.load_sensitivity, 0.0, 0.5)
            && is_within(self.nominal_load, 100.0, 1e5)
    }

    fn has_valid_curves(&self) -> bool {
        is_within(self.stiffness_forward, 1.0, 50.0)
            && is_within(self.stiffness_left, 1.0, 50.0)
            && is_within(self.shape_forward, 1.0, 2.0)
            && is_within(self.shape_left, 1.0, 2.0)
            && is_within(self.curvature_forward, -20.0, 1.0)
            && is_within(self.curvature_left, -20.0, 1.0)
    }

    fn has_valid_lengths(&self) -> bool {
        is_within(self.camber_thrust, 0.0, 5.0)
            && is_within(self.trail, 0.0, 0.2)
            && is_within(self.relaxation_forward, 0.1, 2.0)
            && is_within(self.relaxation_left, 0.1, 2.0)
            && is_within(self.rolling_resistance, 0.0, 0.2)
    }

    /// Peak friction at `load`. It falls in a straight line, by `load_sensitivity` of the nominal
    /// value for each `nominal_load`.
    fn friction(&self, grip: f64, load: f64) -> f64 {
        let excess = math::divide_or(load, self.nominal_load, 1.0) - 1.0;
        grip * clamp(1.0 - self.load_sensitivity * excess, 0.2, 2.0)
    }

    /// The forces of a tyre with this lagged slip under `load`, which is above 0.
    fn forces(&self, state: &TyreState, motion: &Motion, input: &TyreInput, load: f64) -> TyreOutput {
        let (scale_forward, scale_left) = self.slip_scales(load);
        let friction_forward = self.friction(self.grip_forward, load);
        let friction_left = self.friction(self.grip_left, load);

        // Friction limits slip, camber and damping together, so all three are slips here.
        let firmness = ground::firmness(self.rolling_resistance);
        let stiffness_forward = self.stiffness_forward * firmness;
        let stiffness_left = self.stiffness_left * firmness;
        let lean = math::divide_or(self.camber_thrust, self.stiffness_left, 0.0) * clamp(input.camber, -1.5, 1.5);
        let damped = motion.damped_share();
        let damping_forward = motion.damping_forward(damped, self.relaxation_forward, stiffness_forward * load);
        let damping_left = motion.damping_left(damped, self.relaxation_left, stiffness_left * load);
        let slip_forward = scale_forward * (state.slip_ratio + damping_forward);
        let slip_left = scale_left * (state.slip_tangent + damping_left);
        let total_left = slip_left + scale_left * lean;
        let size = (slip_forward * slip_forward + total_left * total_left).sqrt();

        let angle = elementary::atan(size);
        let per_forward = formula::force_per_slip(size, angle, self.shape_forward, self.curvature_forward);
        let per_left = formula::force_per_slip(size, angle, self.shape_left, self.curvature_left);
        let peak_left = friction_left * load;
        let (wedge_forward, wedge_left) = ground::wedge(self.rolling_resistance, load, motion);

        // Camber moves the force to the side but not back, so only slip has a lever arm.
        let lever = elementary::cos(TRAIL_SHAPE * angle).max(0.0);
        let trail = self.trail * lever * clamp(motion.forward / TRAIL_SPEED, -1.0, 1.0);
        let (forward, left) = (friction_forward * load * per_forward * slip_forward, peak_left * per_left * total_left);
        TyreOutput {
            forward: forward + wedge_forward,
            left: left + wedge_left,
            aligning: -trail * peak_left * per_left * slip_left,
            rolling: self.rolling_resistance * load * motion.radius,
            // How soft loose ground is stands in for how little of the sliding is the tread's.
            sliding: firmness * motion.power(forward, left),
        }
    }

    /// What turns the slip ratio and the slip tangent into the formula's own slip.
    fn slip_scales(&self, load: f64) -> (f64, f64) {
        let forward = self.friction(self.grip_forward, load);
        let left = self.friction(self.grip_left, load);
        let firmness = ground::firmness(self.rolling_resistance);
        (
            formula::slip_scale(self.stiffness_forward * firmness, self.shape_forward, forward),
            formula::slip_scale(self.stiffness_left * firmness, self.shape_left, left),
        )
    }
}

impl TyreModel for MagicFormula {
    fn step(&self, state: &mut TyreState, input: &TyreInput) -> TyreOutput {
        let motion = Motion::of(input);
        let load = clamp(input.load, 0.0, GREATEST_LOAD);
        if !(load > 0.0) {
            slip::release(state, &motion, self.relaxation_forward, self.relaxation_left);
            return NO_FORCE;
        }
        slip::follow(state, &motion, self.relaxation_forward, self.relaxation_left);
        let (scale_forward, scale_left) = self.slip_scales(load);
        slip::hold(state, &motion, scale_forward, scale_left);
        self.forces(state, &motion, input, load)
    }
}
