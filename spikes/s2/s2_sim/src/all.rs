//! One car as one step function. STUB: the types and signatures are fixed, the bodies are not written.
//!
//! It reads no clock and does no IO. Equal states and inputs give equal results.

use s2_chassis::{ChassisParams, ChassisState, Ground};
use s2_math::Vec3;
use s2_powertrain::{PowertrainParams, PowertrainState};
use s2_tyre::{MagicFormula, TyreState};

pub const DT: f64 = 0.001;

#[derive(Clone, Debug)]
pub struct Car {
    pub chassis: ChassisParams,
    pub powertrain: PowertrainParams,
    pub front_tyre: MagicFormula,
    pub rear_tyre: MagicFormula,
}

impl Car {
    pub fn is_valid(&self) -> bool {
        self.chassis.is_valid() && self.powertrain.is_valid() && self.front_tyre.is_valid() && self.rear_tyre.is_valid()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlInput {
    /// -1 to 1, positive to the left.
    pub steering: f64,
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// Counts of the requests so far, which wrap.
    pub shift_up: u32,
    pub shift_down: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A number in the state stopped being finite.
    NotFinite,
    /// A speed, spin or position left the range that the model is good for.
    OutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub tick: u64,
    pub chassis: ChassisState,
    pub tyres: [TyreState; 4],
    pub powertrain: PowertrainState,
    pub fault: Option<Fault>,
}

/// What the driver feels, and what telemetry plots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
    pub rack_force: f64,
    pub loads: [f64; 4],
    /// Acceleration of the body without gravity, in its own axes.
    pub acceleration: Vec3,
}

/// Where the ground is. A real track replaces `Plane` later.
pub trait Surface {
    fn below(&self, point: Vec3) -> Ground;
}

/// Goes through the origin.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub normal: Vec3,
    pub grip: f64,
}

impl Surface for Plane {
    fn below(&self, point: Vec3) -> Ground {
        Ground { point, normal: self.normal, grip: self.grip }
    }
}

pub fn initial(car: &Car) -> State {
    State {
        tick: 0,
        chassis: s2_chassis::initial(&car.chassis),
        tyres: [TyreState { slip_ratio: 0.0, slip_tangent: 0.0 }; 4],
        powertrain: s2_powertrain::initial(&car.powertrain),
        fault: None,
    }
}

/// Advances by `DT`. A faulted state stays as it is. `car` has to be valid.
pub fn step<S: Surface>(_car: &Car, _surface: &S, state: &mut State, _input: &ControlInput) -> Result<Feedback, Fault> {
    if let Some(fault) = state.fault {
        return Err(fault);
    }
    state.tick += 1;
    Ok(Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: s2_math::ZERO })
}

/// FNV-1a over the bits of every field, so that two runs can be compared.
pub fn hash(_state: &State) -> u64 {
    0
}
