//! One car as one step function, and what others may see of it.
//!
//! `step` reads no clock and does no IO. Equal states and inputs give equal results.

use aids::{AidsParams, AidsState};
use chassis::{ChassisParams, ChassisState};
use math::{Vec3, ZERO};
use powertrain::{PowertrainParams, PowertrainState};
use tb_types::{Blow, ControlInput, Fault, Road, Segment, DT};
use tyre::{MagicFormula, TyreState};

mod compose;
mod fault;
mod hash;
mod impulse;
mod info;
mod observer;
mod physics;
mod shell;
mod standing;
#[cfg(test)]
mod tests;
mod touch;

pub use hash::hash;
pub use info::info;
pub use observer::Observer;
pub use physics::PHYSICS;
pub use shell::BodyParams;
pub use standing::{has_rolled_over, standing};

#[derive(Clone, Debug)]
pub struct Car {
    pub chassis: ChassisParams,
    pub body: BodyParams,
    pub powertrain: PowertrainParams,
    pub front_tyre: MagicFormula,
    pub rear_tyre: MagicFormula,
    pub aids: AidsParams,
}

impl Car {
    pub fn is_valid(&self) -> bool {
        self.chassis.is_valid()
            && self.body.is_valid()
            && self.powertrain.is_valid()
            && self.front_tyre.is_valid()
            && self.rear_tyre.is_valid()
            && self.aids.is_valid()
    }
}

/// All that a step depends on, apart from the car, the road and the input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub tick: u64,
    pub chassis: ChassisState,
    pub tyres: [TyreState; 4],
    pub powertrain: PowertrainState,
    pub aids: AidsState,
    /// Where each wheel found the road last.
    pub segments: [Segment; 4],
    /// The last time the body hit a wall. For a moment after it, only a harder blow is a new one.
    pub last_blow: Option<Blow>,
    pub fault: Option<Fault>,
}

/// What a step finds out on its way that isn't part of the state. `Observer` puts it into the snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feedback {
    /// In N, positive if it turns the wheels to the left.
    pub rack_force: f64,
    /// Of each wheel in N, never negative.
    pub loads: [f64; 4],
    /// Acceleration of the body in m/s^2 without gravity, in its own axes.
    pub acceleration: Vec3,
    /// On the crankshaft without the clutch, in N m.
    pub engine_torque: f64,
}

impl Feedback {
    /// In free fall.
    pub const NONE: Feedback = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO, engine_torque: 0.0 };
}

/// At rest above the origin, at the design position and facing x, in first gear.
pub fn initial(car: &Car) -> State {
    State {
        tick: 0,
        chassis: chassis::initial(&car.chassis),
        tyres: [TyreState { slip_ratio: 0.0, slip_tangent: 0.0 }; 4],
        powertrain: powertrain::initial(&car.powertrain),
        aids: aids::initial(),
        segments: [Segment::UNKNOWN; 4],
        last_blow: None,
        fault: None,
    }
}

/// Advances by `DT`. A faulted state stays as it is. `car` has to be valid.
///
/// If the state is or would become unusable, it keeps its last good value and only gets the fault.
/// Inputs are clamped, and one that isn't finite counts as zero.
pub fn step<R: Road>(car: &Car, road: &R, state: &mut State, input: &ControlInput) -> Result<Feedback, Fault> {
    step_by(car, road, state, input, DT)
}

/// `step` with another length of the tick in s, for tests of the timestep. `is_valid` promises a stable car only up to
/// `DT`.
///
/// Whatever counts ticks still takes each for a `DT`: `State::tick` and so `Snapshot::tick`, the ticks after a blow in
/// which only a harder one is new, and the wheels' angles in `Observer`.
pub fn step_by<R: Road>(
    car: &Car,
    road: &R,
    state: &mut State,
    input: &ControlInput,
    dt: f64,
) -> Result<Feedback, Fault> {
    let parts = compose::Parts {
        chassis: &car.chassis,
        body: &car.body,
        front_tyre: &car.front_tyre,
        rear_tyre: &car.rear_tyre,
        drive: &car.powertrain,
        aids: compose::Aiding { params: &car.aids, build: compose::build_of(car) },
    };
    compose::step(&parts, road, state, input, dt)
}
