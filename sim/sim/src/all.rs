//! One car as one step function, and what others may see of it. `Together` does the same for cars that race each other.
//!
//! `step` reads no clock and does no IO. Equal states and inputs give equal results.

use aids::{AidsParams, AidsState};
use chassis::{ChassisParams, ChassisState};
use math::{Vec3, ZERO};
use powertrain::{PowertrainParams, PowertrainState};
use tb_types::{Blow, ControlInput, Fault, Road, Segment, Weather, DT};
use tyre::{MagicFormula, Rubber, Tread, TyreState, Water};

mod compose;
mod crash;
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
mod together;
mod touch;

pub use crash::TOW;
pub use hash::hash;
pub use info::{info, info_in};
pub use observer::Observer;
pub use physics::{physics, PHYSICS, WET_PHYSICS};
pub use shell::BodyParams;
pub use standing::{has_rolled_over, standing};
pub use together::{Presence, Together, Touch};

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub chassis: ChassisParams,
    pub body: BodyParams,
    pub powertrain: PowertrainParams,
    pub front_tyre: MagicFormula,
    pub rear_tyre: MagicFormula,
    pub rubber: Rubber,
    /// How the tyres that are on the car cope with water. All else that differs between dry and rain tyres is in `rubber`,
    /// so the slip at which they grip best stays about the same.
    pub water: Water,
    /// What `for_weather` puts on. A car may have none.
    pub rain_tyres: Option<RainTyres>,
    pub aids: AidsParams,
    /// The tyres stay in this condition, front left first, so that a test sees nothing else change. A car from a file has
    /// none held, and neither does one in the game, since no recording would say so.
    pub held: Option<[Tread; 4]>,
}

/// What a set of rain tyres changes of a `Car`.
#[derive(Clone, Debug, PartialEq)]
pub struct RainTyres {
    pub water: Water,
    pub rubber: Rubber,
}

impl RainTyres {
    pub fn is_valid(&self) -> bool {
        self.water.is_valid() && self.rubber.is_valid()
    }
}

impl Car {
    pub fn is_valid(&self) -> bool {
        self.chassis.is_valid()
            && self.body.is_valid()
            && self.powertrain.is_valid()
            && self.front_tyre.is_valid()
            && self.rear_tyre.is_valid()
            && self.rubber.is_valid()
            && self.water.is_valid()
            && self.rain_tyres.as_ref().is_none_or(RainTyres::is_valid)
            && self.aids.is_valid()
    }

    /// The car as it goes out in this weather, on its rain tyres if it is wet. A set that is held stays held, warm and new.
    /// Ask it of the car from the file, before anything else is made from the car.
    pub fn for_weather(&self, weather: Weather) -> Car {
        let mut car = self.clone();
        if let (true, Some(RainTyres { water, rubber })) = (weather.is_wet(), &self.rain_tyres) {
            car.water = *water;
            car.rubber = rubber.clone();
            car.held = self.held.map(|_| [rubber.reference; 4]);
        }
        car
    }

    /// The same car with tyres that neither warm nor wear, and have just the grip that the car file gives them.
    pub fn with_held_tyres(&self) -> Car {
        self.with_tyres_held_at([self.rubber.reference; 4])
    }

    pub fn with_tyres_held_at(&self, treads: [Tread; 4]) -> Car {
        Car { held: Some(treads), ..self.clone() }
    }

    /// A warm set, or the one that is held.
    pub fn new_tyres(&self) -> [Tread; 4] {
        self.held.unwrap_or([self.rubber.start(); 4])
    }

    /// A set that is as cold as the air, or the one that is held.
    pub fn cold_tyres(&self) -> [Tread; 4] {
        self.held.unwrap_or([Rubber::COLD; 4])
    }
}

/// All that a step depends on, apart from the car, the road and the input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub tick: u64,
    pub chassis: ChassisState,
    pub tyres: [TyreState; 4],
    /// How warm and worn each tyre is. All else about the tyres is gone when the car is put somewhere else.
    pub treads: [Tread; 4],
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
    /// How fast the body closed on a wall in m/s, or 0. It is also above 0 where the car leans on one.
    pub wall_speed: f64,
}

impl Feedback {
    /// In free fall.
    pub const NONE: Feedback =
        Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO, engine_torque: 0.0, wall_speed: 0.0 };
}

/// At rest above the origin, at the design position and facing x, in first gear and on new tyres.
pub fn initial(car: &Car) -> State {
    State {
        tick: 0,
        chassis: chassis::initial(&car.chassis),
        tyres: [TyreState { slip_ratio: 0.0, slip_tangent: 0.0 }; 4],
        treads: car.new_tyres(),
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
    compose::step(&parts_of(car), road, state, input, dt)
}

fn parts_of(car: &Car) -> compose::Parts<'_, MagicFormula, PowertrainParams> {
    compose::Parts {
        chassis: &car.chassis,
        body: &car.body,
        front_tyre: &car.front_tyre,
        rear_tyre: &car.rear_tyre,
        drive: &car.powertrain,
        aids: compose::Aiding { params: &car.aids, build: compose::build_of(car) },
        heat: compose::heat_of(car),
    }
}
