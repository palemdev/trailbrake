//! One step, from the ground up.
//!
//! Every force is worked out from the state at the start of the step, in the order in which one part
//! needs another: contacts, tyres, powertrain, body. So brakes and driveshafts act on the body in the
//! same step as on the wheels. If they came a step late, a car held by its brakes would creep.

use s2_chassis::{ChassisParams, Ground, WheelContact, WheelForce, GRAVITY};
use s2_math::{clamp, vec3, Vec3};
use s2_powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use s2_tyre::{TyreInput, TyreModel, TyreOutput, TyreState};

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

/// A car, with any models of its tyres and its powertrain.
pub(super) struct Parts<'a, T, D> {
    pub(super) chassis: &'a ChassisParams,
    pub(super) front_tyre: &'a T,
    pub(super) rear_tyre: &'a T,
    pub(super) drive: &'a D,
}

pub(super) fn step<S: Surface, T: TyreModel, D: Drive>(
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
    let feedback = advance(parts, surface, &mut next, &cleaned(input));
    let found = if is_finite(&feedback) { fault_in(&next) } else { Some(Fault::NotFinite) };
    if let Some(fault) = found {
        state.fault = Some(fault);
        return Err(fault);
    }
    *state = next;
    Ok(feedback)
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

fn advance<S: Surface, T: TyreModel, D: Drive>(
    parts: &Parts<T, D>,
    surface: &S,
    state: &mut State,
    input: &ControlInput,
) -> Feedback {
    let ground = ground_below(parts.chassis, surface, state);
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
    Feedback {
        rack_force,
        loads: [contacts[0].load, contacts[1].load, contacts[2].load, contacts[3].load],
        acceleration: before.orientation.inverse().rotate(without_gravity(gained)),
    }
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

/// The tyre model knows nothing of the surface, so the ground's grip scales what comes out of it.
/// Rolling resistance is the tyre's own.
fn tyre_step<T: TyreModel>(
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
    let output = tyre.step(&mut kept, &input);
    state.tyres[wheel] = kept;
    let grip = ground[wheel].grip;
    TyreOutput {
        forward: output.forward * grip,
        left: output.left * grip,
        aligning: output.aligning * grip,
        rolling: output.rolling,
    }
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
        dt: DT,
    }
}

/// A force that pushes the car forward slows the wheel.
fn ground_torque(contact: &WheelContact, tyre: &TyreOutput) -> f64 {
    tyre.rolling - tyre.forward * contact.rolling_radius
}

fn wheel_force(tyres: &[TyreOutput; 4], driven: &PowertrainOutput, wheel: usize) -> WheelForce {
    WheelForce {
        forward: tyres[wheel].forward,
        left: tyres[wheel].left,
        aligning: tyres[wheel].aligning,
        axle_torque: driven.brake_torque[wheel] + driven.drive_torque[wheel],
    }
}
