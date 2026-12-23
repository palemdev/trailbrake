//! One step, from the ground up.
//!
//! Every force is worked out from the state at the start of the step, in the order in which one part
//! needs another: contacts, tyres, powertrain, body. So brakes and driveshafts act on the body in the
//! same step as on the wheels. If they came a step late, a car held by its brakes would creep.

use s2_chassis::{ChassisParams, Ground, WheelContact, WheelForce, GRAVITY};
use s2_math::{clamp, vec3, Vec3};
use s2_powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use s2_tyre::{MagicFormula, TyreInput, TyreModel, TyreOutput, TyreState};

use super::fault::fault_in;
use super::{ControlInput, Fault, Feedback, State, Surface, DT};

/// Whatever turns the wheels. The tests replace it.
pub(super) trait Drive {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput;
}

impl Drive for PowertrainParams {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
        s2_powertrain::step(self, state, input)
    }
}

/// A tyre model that can be put on ground of another grip.
pub(super) trait Grip: TyreModel {
    fn on(&self, grip: f64) -> Self;
}

impl Grip for MagicFormula {
    fn on(&self, grip: f64) -> MagicFormula {
        MagicFormula { grip_forward: self.grip_forward * grip, grip_left: self.grip_left * grip, ..*self }
    }
}

/// A car, with any models of its tyres and its powertrain.
pub(super) struct Parts<'a, T, D> {
    pub(super) chassis: &'a ChassisParams,
    pub(super) front_tyre: &'a T,
    pub(super) rear_tyre: &'a T,
    pub(super) drive: &'a D,
}

pub(super) fn step<S: Surface, T: Grip, D: Drive>(
    parts: &Parts<T, D>,
    surface: &S,
    state: &mut State,
    input: &ControlInput,
) -> Result<Feedback, Fault> {
    if let Some(fault) = state.fault {
        return Err(fault);
    }
    // The state is checked first too, since its fields are public.
    if let Some(fault) = fault_in(state) {
        state.fault = Some(fault);
        return Err(fault);
    }
    let mut next = *state;
    let result = match advance(parts, surface, &mut next, &cleaned(input)) {
        Some(feedback) => checked(feedback, &next),
        None => Err(Fault::NotFinite),
    };
    match result {
        Ok(_) => *state = next,
        Err(fault) => state.fault = Some(fault),
    }
    result
}

fn checked(feedback: Feedback, state: &State) -> Result<Feedback, Fault> {
    if !is_finite(&feedback) {
        return Err(Fault::NotFinite);
    }
    match fault_in(state) {
        Some(fault) => Err(fault),
        None => Ok(feedback),
    }
}

fn cleaned(input: &ControlInput) -> ControlInput {
    ControlInput {
        steering: cleaned_axis(input.steering, -1.0),
        throttle: cleaned_axis(input.throttle, 0.0),
        brake: cleaned_axis(input.brake, 0.0),
        shift_up: input.shift_up,
        shift_down: input.shift_down,
    }
}

fn cleaned_axis(x: f64, low: f64) -> f64 {
    if x.is_finite() { clamp(x, low, 1.0) } else { 0.0 }
}

fn is_finite(feedback: &Feedback) -> bool {
    let [a, b, c, d] = feedback.loads;
    feedback.rack_force.is_finite()
        && feedback.acceleration.is_finite()
        && a.is_finite()
        && b.is_finite()
        && c.is_finite()
        && d.is_finite()
}

/// `None` if the surface gives numbers that aren't finite. The parts might hide those.
fn advance<S: Surface, T: Grip, D: Drive>(
    parts: &Parts<T, D>,
    surface: &S,
    state: &mut State,
    input: &ControlInput,
) -> Option<Feedback> {
    let ground = ground_below(parts.chassis, surface, state);
    if !are_finite(&ground) {
        return None;
    }
    let contacts = s2_chassis::contacts(parts.chassis, &state.chassis, input.steering, &ground);
    let tyres = [
        tyre_step(parts.front_tyre, state, &contacts, &ground, 0),
        tyre_step(parts.front_tyre, state, &contacts, &ground, 1),
        tyre_step(parts.rear_tyre, state, &contacts, &ground, 2),
        tyre_step(parts.rear_tyre, state, &contacts, &ground, 3),
    ];
    let driven = parts.drive.step(&mut state.powertrain, &drive_input(input, &contacts, &tyres));
    let forces = [
        wheel_force(&tyres, &driven, 0),
        wheel_force(&tyres, &driven, 1),
        wheel_force(&tyres, &driven, 2),
        wheel_force(&tyres, &driven, 3),
    ];
    let before = state.chassis;
    let rack_force = s2_chassis::advance(parts.chassis, &mut state.chassis, &contacts, &forces, DT);
    state.tick = state.tick.wrapping_add(1);
    let gained = (state.chassis.velocity - before.velocity) * (1.0 / DT);
    Some(Feedback {
        rack_force,
        loads: [contacts[0].load, contacts[1].load, contacts[2].load, contacts[3].load],
        acceleration: before.orientation.inverse().rotate(without_gravity(gained)),
    })
}

fn are_finite(ground: &[Ground; 4]) -> bool {
    for wheel in 0..4 {
        let Ground { point, normal, grip } = ground[wheel];
        if !point.is_finite() || !normal.is_finite() || !grip.is_finite() {
            return false;
        }
    }
    true
}

/// What an accelerometer shows: 1 g upwards at rest, and nothing in free fall.
fn without_gravity(acceleration: Vec3) -> Vec3 {
    acceleration + vec3(0.0, 0.0, GRAVITY)
}

fn ground_below<S: Surface>(params: &ChassisParams, surface: &S, state: &State) -> [Ground; 4] {
    let centres = s2_chassis::wheel_centres(params, &state.chassis);
    [
        surface.below(centres[0]),
        surface.below(centres[1]),
        surface.below(centres[2]),
        surface.below(centres[3]),
    ]
}

fn tyre_step<T: Grip>(
    tyre: &T,
    state: &mut State,
    contacts: &[WheelContact; 4],
    ground: &[Ground; 4],
    wheel: usize,
) -> TyreOutput {
    let contact = contacts[wheel];
    let input = TyreInput {
        load: contact.load,
        forward: contact.speed_forward,
        left: contact.speed_left,
        spin: state.powertrain.wheel_spin[wheel],
        radius: contact.rolling_radius,
        camber: contact.camber,
        dt: DT,
    };
    let mut kept: TyreState = state.tyres[wheel];
    let output = tyre.on(ground[wheel].grip).step(&mut kept, &input);
    state.tyres[wheel] = kept;
    output
}

fn drive_input(input: &ControlInput, contacts: &[WheelContact; 4], tyres: &[TyreOutput; 4]) -> PowertrainInput {
    PowertrainInput {
        throttle: input.throttle,
        brake: input.brake,
        shift_up: input.shift_up,
        shift_down: input.shift_down,
        ground_torque: [
            ground_torque(&contacts[0], &tyres[0]),
            ground_torque(&contacts[1], &tyres[1]),
            ground_torque(&contacts[2], &tyres[2]),
            ground_torque(&contacts[3], &tyres[3]),
        ],
        rolling_limit: [tyres[0].rolling, tyres[1].rolling, tyres[2].rolling, tyres[3].rolling],
        dt: DT,
    }
}

/// A force that pushes the car forward slows the wheel.
fn ground_torque(contact: &WheelContact, tyre: &TyreOutput) -> f64 {
    -tyre.forward * contact.rolling_radius
}

fn wheel_force(tyres: &[TyreOutput; 4], driven: &PowertrainOutput, wheel: usize) -> WheelForce {
    WheelForce {
        forward: tyres[wheel].forward,
        left: tyres[wheel].left,
        aligning: tyres[wheel].aligning,
        axle_torque: driven.brake_torque[wheel] + driven.drive_torque[wheel],
    }
}
