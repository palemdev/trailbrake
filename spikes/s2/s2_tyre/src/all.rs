//! Tyre forces from slip. STUB: the types and signatures are fixed, the bodies are not written.
//!
//! In the wheel's contact frame, x points where the wheel rolls, y to its left and z out of the ground.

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
    /// Rolling resistance about the axle, opposite in sign to the spin.
    pub rolling: f64,
}

/// A later thermal model replaces `MagicFormula` behind this.
pub trait TyreModel {
    fn step(&self, state: &mut TyreState, input: &TyreInput) -> TyreOutput;
}

/// A Pacejka-style model with load sensitivity and combined slip.
#[derive(Clone, Copy, Debug)]
pub struct MagicFormula {
    /// Peak friction at `nominal_load`, and how much each falls when the load doubles.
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
    /// Rolling resistance force divided by load.
    pub rolling_resistance: f64,
}

impl MagicFormula {
    /// Whether every parameter is finite and in a range that `step` can work with.
    pub fn is_valid(&self) -> bool {
        false
    }
}

impl TyreModel for MagicFormula {
    fn step(&self, _state: &mut TyreState, _input: &TyreInput) -> TyreOutput {
        TyreOutput { forward: 0.0, left: 0.0, aligning: 0.0, rolling: 0.0 }
    }
}
