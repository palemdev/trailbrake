//! One car as one step function.
//!
//! It reads no clock and does no IO. Equal states and inputs give equal results.

use s2_chassis::{ChassisParams, ChassisState, Ground};
use s2_math::{vec3, Vec3};
use s2_powertrain::{PowertrainParams, PowertrainState};
use s2_tyre::{MagicFormula, TyreState};

mod compose;
mod fault;
mod hash;
#[cfg(test)]
mod tests;

pub use hash::hash;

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

/// Goes through the origin. The normal doesn't need to have length 1.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub normal: Vec3,
    pub grip: f64,
}

impl Surface for Plane {
    fn below(&self, point: Vec3) -> Ground {
        let normal = self.normal.normalized_or(vec3(0.0, 0.0, 1.0));
        Ground { point: point - normal * point.dot(normal), normal, grip: self.grip }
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
///
/// If the state is or would become unusable, it keeps its last good value and only gets the fault.
/// Inputs are clamped, and one that isn't finite counts as zero.
pub fn step<S: Surface>(car: &Car, surface: &S, state: &mut State, input: &ControlInput) -> Result<Feedback, Fault> {
    let parts = compose::Parts {
        chassis: &car.chassis,
        front_tyre: &car.front_tyre,
        rear_tyre: &car.rear_tyre,
        drive: &car.powertrain,
    };
    compose::step(&parts, surface, state, input)
}
