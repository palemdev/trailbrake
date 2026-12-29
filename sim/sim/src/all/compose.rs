//! One step, from the ground up.
//!
//! Every force is worked out from the state at the start of the step, in the order in which one part
//! needs another: contacts, tyres, powertrain, body. So brakes and driveshafts act on the body in the
//! same step as on the wheels. If they came a step late, a car held by its brakes would creep.

use aids::{AidsParams, Build, Caps, Sensors};
use chassis::{AxleParams, ChassisParams, ChassisState, WheelContact, WheelForce};
use math::{clamp, clamp_finite, vec3, Vec3};
use powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use tb_types::{ControlInput, Fault, Ground, Road, Surface, Weather, GRAVITY};
use tyre::{MagicFormula, Rubber, TyreInput, TyreModel, TyreOutput, TyreState, Water, Work};

use super::fault::fault_in;
use super::shell::BodyParams;
use super::touch::{near, touch, Near};
use super::{Feedback, State};

/// Whatever turns the wheels. The tests replace it.
pub(super) trait Drive {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput;

    /// Of one wheel about its axle.
    fn wheel_inertia(&self) -> f64 {
        0.0
    }
}

impl Drive for PowertrainParams {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
        powertrain::step(self, state, input)
    }

    fn wheel_inertia(&self) -> f64 {
        self.wheel_inertia
    }
}

/// A tyre model that can be put on another ground, and has more or less grip by its condition.
pub(super) trait Grip: TyreModel {
    /// `condition` is the share of its grip that the tyre has, as `Rubber::grip_of` gives it.
    fn on(&self, surface: &Surface, condition: f64) -> Self;
}

impl Grip for MagicFormula {
    fn on(&self, surface: &Surface, condition: f64) -> MagicFormula {
        self.with_grip(surface.grip * condition, surface.rolling_resistance)
    }
}

/// A car, with any models of its tyres and its powertrain.
pub(super) struct Parts<'a, T, D> {
    pub(super) chassis: &'a ChassisParams,
    pub(super) body: &'a BodyParams,
    pub(super) front_tyre: &'a T,
    pub(super) rear_tyre: &'a T,
    pub(super) drive: &'a D,
    pub(super) aids: Aiding<'a>,
    pub(super) heat: Heat<'a>,
}

/// What warms and wears the tyres, and what water does to them.
pub(super) struct Heat<'a> {
    pub(super) rubber: &'a Rubber,
    pub(super) water: &'a Water,
    /// Whether the tyres stay as they are, for tests.
    pub(super) is_held: bool,
    /// Of the tyres in front and behind: the width in m, and the rolling resistance on hard ground by load.
    pub(super) widths: [f64; 2],
    pub(super) resistances: [f64; 2],
}

/// What keeps the wheels from locking and spinning.
pub(super) struct Aiding<'a> {
    pub(super) params: &'a AidsParams,
    pub(super) build: Build,
}

pub(super) fn build_of(car: &super::Car) -> Build {
    let (front, rear) = (&car.chassis.front, &car.chassis.rear);
    let drive = &car.powertrain;
    let mass = car.chassis.sprung_mass + 2.0 * (front.unsprung_mass + rear.unsprung_mass);
    // The tread keeps most of its length, so the rolling radius follows a third of what the car's weight presses in.
    let rolls = |axle: &AxleParams, other: &AxleParams| {
        let share = math::divide_or(other.position, other.position - axle.position, 0.5);
        axle.tyre_radius - math::divide_or(mass * GRAVITY * share, 6.0 * axle.tyre_stiffness, 0.0)
    };
    Build {
        ahead: [front.position, rear.position],
        aside: [0.5 * front.track, 0.5 * rear.track],
        radius: [rolls(front, rear), rolls(rear, front)],
        steering_lock: car.chassis.steering_lock,
        wheel_inertia: drive.wheel_inertia,
        mass,
        dive: dive(car, mass),
        drag: car.chassis.drag,
        is_front_driven: drive.is_front_driven,
        turning_grip: super::info::turning_grip(car),
        brake_torque: [
            0.5 * drive.brake_torque * drive.brake_bias,
            0.5 * drive.brake_torque * (1.0 - drive.brake_bias),
        ],
    }
}

/// How far the nose goes down when the car brakes, in rad for each m/s^2. The weight that moves forward presses on springs
/// and tyres, and the links take a part of it off the springs.
fn dive(car: &super::Car, mass: f64) -> f64 {
    let (front, rear) = (&car.chassis.front, &car.chassis.rear);
    let wheelbase = front.position - rear.position;
    let moved = math::divide_or(mass * car.chassis.mass_height, wheelbase, 0.0);
    // Of one axle in m. `share` is of the brakes.
    let gives = |axle: &AxleParams, share: f64| {
        let on_springs = moved - mass * share * axle.brake_slope;
        math::divide_or(0.5 * on_springs, axle.spring, 0.0) + math::divide_or(0.5 * moved, axle.tyre_stiffness, 0.0)
    };
    let bias = car.powertrain.brake_bias;
    math::divide_or(gives(front, bias) + gives(rear, 1.0 - bias), wheelbase, 0.0)
}

pub(super) fn sensors(state: &State, input: &ControlInput) -> Sensors {
    let drive = &state.powertrain;
    Sensors {
        wheel_spin: drive.wheel_spin,
        yaw_rate: state.chassis.orientation.inverse().rotate(state.chassis.angular_velocity).z,
        steering: input.steering,
        throttle: input.throttle,
        brake: input.brake,
        gear: drive.gear,
        is_shifting: drive.next_gear != drive.gear,
    }
}

pub(super) fn step<R: Road, T: Grip, D: Drive>(
    parts: &Parts<T, D>,
    road: &R,
    state: &mut State,
    input: &ControlInput,
    dt: f64,
) -> Result<Feedback, Fault> {
    is_usable(state)?;
    let mut next = *state;
    let result = match advance(parts, road, &mut next, &cleaned(input), dt) {
        Some(feedback) => checked(feedback, &next),
        None => Err(Fault::NotFinite),
    };
    keep(state, &next, &result);
    result
}

/// The state is checked before a step too, since its fields are public.
pub(super) fn is_usable(state: &mut State) -> Result<(), Fault> {
    if let Some(fault) = state.fault {
        return Err(fault);
    }
    if let Some(fault) = fault_in(state) {
        state.fault = Some(fault);
        return Err(fault);
    }
    Ok(())
}

/// The step's outcome, or the last good state with the fault.
pub(super) fn keep(state: &mut State, next: &State, result: &Result<Feedback, Fault>) {
    match result {
        Ok(_) => *state = *next,
        Err(fault) => state.fault = Some(*fault),
    }
}

pub(super) fn checked(feedback: Feedback, state: &State) -> Result<Feedback, Fault> {
    if !is_finite(&feedback) {
        return Err(Fault::NotFinite);
    }
    match fault_in(state) {
        Some(fault) => Err(fault),
        None => Ok(feedback),
    }
}

/// Within its ranges, and finite.
pub(super) fn cleaned(input: &ControlInput) -> ControlInput {
    ControlInput {
        steering: clamp_finite(input.steering, -1.0, 1.0),
        throttle: clamp_finite(input.throttle, 0.0, 1.0),
        brake: clamp_finite(input.brake, 0.0, 1.0),
        shift_up: input.shift_up,
        shift_down: input.shift_down,
        aids: input.aids,
    }
}

fn is_finite(feedback: &Feedback) -> bool {
    let [a, b, c, d] = feedback.loads;
    feedback.rack_force.is_finite()
        && feedback.acceleration.is_finite()
        && feedback.engine_torque.is_finite()
        && feedback.wall_speed.is_finite()
        && a.is_finite()
        && b.is_finite()
        && c.is_finite()
        && d.is_finite()
}

/// `None` if the road gives numbers that aren't finite. The parts might hide those.
fn advance<R: Road, T: Grip, D: Drive>(
    parts: &Parts<T, D>,
    road: &R,
    state: &mut State,
    input: &ControlInput,
    dt: f64,
) -> Option<Feedback> {
    let free = free(parts, road, state, input, 1.0, dt)?;
    let wall = if free.near.is_any() {
        touch(parts.chassis, parts.body, road, free.near, &free.before, state, dt)?
    } else {
        0.0
    };
    Some(finish(&free, wall, state, dt))
}

/// What a step knows once all forces have acted, but before the body has touched anything.
#[derive(Clone, Copy)]
pub(super) struct Free {
    /// The chassis at the start of the tick.
    pub(super) before: ChassisState,
    pub(super) near: Near,
    rack_force: f64,
    loads: [f64; 4],
    engine_torque: f64,
    drive_torque: f64,
}

/// The first part of a step: the state as it would be if nothing were in the way. `air` is the share of the drag.
#[inline(always)]
pub(super) fn free<R: Road, T: Grip, D: Drive>(
    parts: &Parts<T, D>,
    road: &R,
    state: &mut State,
    input: &ControlInput,
    air: f64,
    dt: f64,
) -> Option<Free> {
    let mut ground = ground_below(parts.chassis, road, state);
    if !are_finite(&ground) {
        return None;
    }
    let to_body = state.chassis.orientation.inverse();
    let normals = [
        to_body.rotate(ground[0].normal),
        to_body.rotate(ground[1].normal),
        to_body.rotate(ground[2].normal),
        to_body.rotate(ground[3].normal),
    ];
    let bases = [
        to_body.rotate(ground[0].base),
        to_body.rotate(ground[1].base),
        to_body.rotate(ground[2].base),
        to_body.rotate(ground[3].base),
    ];
    let near = near(parts.chassis, parts.body, road, state, &ground, &bases, dt)?;
    let upright = [
        stand(parts.chassis, &mut ground, &normals, 0),
        stand(parts.chassis, &mut ground, &normals, 1),
        stand(parts.chassis, &mut ground, &normals, 2),
        stand(parts.chassis, &mut ground, &normals, 3),
    ];
    let contacts = chassis::contacts(parts.chassis, &state.chassis, input.steering, &ground);
    let weather = road.weather();
    let tyres = [
        tyre_step(parts.front_tyre, &parts.heat, state, &contacts, &ground, upright[0], weather, dt, 0),
        tyre_step(parts.front_tyre, &parts.heat, state, &contacts, &ground, upright[1], weather, dt, 1),
        tyre_step(parts.rear_tyre, &parts.heat, state, &contacts, &ground, upright[2], weather, dt, 2),
        tyre_step(parts.rear_tyre, &parts.heat, state, &contacts, &ground, upright[3], weather, dt, 3),
    ];
    let road_spin = road_spin(parts.chassis, &state.chassis, parts.aids.build.is_front_driven);
    let sensed = sensors(state, input);
    let build = aiding_in(&parts.aids.build, parts.heat.water, weather, state);
    let caps = aids::step(parts.aids.params, &build, &mut state.aids, input.aids, &sensed, dt);
    let driven = parts.drive.step(&mut state.powertrain, &drive_input(input, &caps, &contacts, &tyres, road_spin, dt));
    let momentum = state.powertrain.wheel_spin.map(|spin| spin * parts.drive.wheel_inertia());
    let forces = [
        wheel_force(&tyres, &driven, momentum[0], 0),
        wheel_force(&tyres, &driven, momentum[1], 1),
        wheel_force(&tyres, &driven, momentum[2], 2),
        wheel_force(&tyres, &driven, momentum[3], 3),
    ];
    let before = state.chassis;
    let rack_force = chassis::advance(parts.chassis, &mut state.chassis, &contacts, &forces, air, dt);
    state.tick = state.tick.wrapping_add(1);
    Some(Free {
        before,
        near,
        rack_force,
        loads: [contacts[0].load, contacts[1].load, contacts[2].load, contacts[3].load],
        engine_torque: driven.engine_torque,
        drive_torque: if parts.aids.build.is_front_driven {
            driven.drive_torque[0] + driven.drive_torque[1]
        } else {
            driven.drive_torque[2] + driven.drive_torque[3]
        },
    })
}

/// The last part, once the body has stopped at whatever it touches. `wall` is how fast it closed on a wall.
#[inline(always)]
pub(super) fn finish(free: &Free, wall: f64, state: &mut State, dt: f64) -> Feedback {
    let gained = (state.chassis.velocity - free.before.velocity) * (1.0 / dt);
    let acceleration = free.before.orientation.inverse().rotate(without_gravity(gained));
    state.aids.push_forward = acceleration.x;
    state.aids.push_left = acceleration.y;
    state.aids.drive_torque = free.drive_torque;
    Feedback {
        rack_force: free.rack_force,
        loads: free.loads,
        acceleration,
        engine_torque: free.engine_torque,
        wall_speed: wall,
    }
}

fn are_finite(ground: &[Ground; 4]) -> bool {
    for wheel in 0..4 {
        let Ground { point, normal, base, surface: Surface { grip, rolling_resistance, water, .. } } = ground[wheel];
        let is_even = normal.is_finite() && base.is_finite();
        if !point.is_finite() || !is_even || !grip.is_finite() || !rolling_resistance.is_finite() || !water.is_finite() {
            return false;
        }
    }
    true
}

/// What an accelerometer shows: 1 g upwards at rest, and nothing in free fall.
fn without_gravity(acceleration: Vec3) -> Vec3 {
    acceleration + vec3(0.0, 0.0, GRAVITY)
}

fn ground_below<R: Road>(params: &ChassisParams, road: &R, state: &mut State) -> [Ground; 4] {
    let centres = chassis::wheel_centres(params, &state.chassis);
    let [a, b, c, d] = &mut state.segments;
    [road.ground(centres[0], a), road.ground(centres[1], b), road.ground(centres[2], c), road.ground(centres[3], d)]
}

/// The sine of the angle between axle and ground beyond which a wheel counts as lying down.
const LYING: f64 = 0.7;

/// `chassis` takes a wheel for a ball. That does for one that leans by a few degrees, but one that lies flat reaches
/// only half the tyre's width below its centre. So its ground is lowered by the difference. Returns 1 for a wheel that
/// stands and 0 for one that lies.
fn stand(params: &ChassisParams, ground: &mut [Ground; 4], normals: &[Vec3; 4], wheel: usize) -> f64 {
    let leaning = normals[wheel].y.abs();
    if !(leaning > LYING) {
        return 1.0;
    }
    let lying = clamp((leaning - LYING) / (1.0 - LYING), 0.0, 1.0);
    let axle = if wheel < 2 { &params.front } else { &params.rear };
    let Ground { point, normal, .. } = ground[wheel];
    ground[wheel].point = point - normal * (lying * (axle.tyre_radius - 0.5 * axle.tyre_width).max(0.0));
    1.0 - lying
}

/// `upright` is how much of its camber thrust the tyre has. One that lies on its side would push the car along.
fn tyre_step<T: Grip>(
    tyre: &T,
    heat: &Heat,
    state: &mut State,
    contacts: &[WheelContact; 4],
    ground: &[Ground; 4],
    upright: f64,
    weather: Weather,
    dt: f64,
    wheel: usize,
) -> TyreOutput {
    let contact = contacts[wheel];
    let input = TyreInput {
        load: contact.load,
        forward: contact.speed_forward,
        left: contact.speed_left,
        spin: state.powertrain.wheel_spin[wheel],
        radius: contact.rolling_radius,
        camber: contact.camber * upright,
        dt,
    };
    let mut kept: TyreState = state.tyres[wheel];
    let speed = speed_of(&input);
    let water = ground[wheel].surface.water;
    let condition = heat.rubber.grip_of(&state.treads[wheel]) * heat.water.share(water, speed);
    let output = tyre.on(&ground[wheel].surface, condition).step(&mut kept, &input);
    state.tyres[wheel] = kept;
    if !heat.is_held {
        heat.rubber.step(&mut state.treads[wheel], &heat.work(&input, &output, weather, water, wheel / 2));
    }
    output
}

/// Of the wheel over the ground in m/s, whatever the direction.
fn speed_of(input: &TyreInput) -> f64 {
    (input.forward * input.forward + input.left * input.left).sqrt()
}

/// The control unit knows what the car can do on a wet road, away from pools.
fn aiding_in(build: &Build, water: &Water, weather: Weather, state: &State) -> Build {
    if !weather.is_wet() {
        return *build;
    }
    let share = water.share(weather.water(), state.aids.forward.abs());
    let (slow, by_square) = build.turning_grip;
    Build { turning_grip: (slow * share, by_square * share), ..*build }
}

pub(super) fn heat_of(car: &super::Car) -> Heat<'_> {
    Heat {
        rubber: &car.rubber,
        water: &car.water,
        is_held: car.held.is_some(),
        widths: [car.chassis.front.tyre_width, car.chassis.rear.tyre_width],
        resistances: [car.front_tyre.rolling_resistance, car.rear_tyre.rolling_resistance],
    }
}

impl Heat<'_> {
    /// `axle` is 0 in front and 1 behind.
    pub(super) fn work(&self, input: &TyreInput, output: &TyreOutput, weather: Weather, water: f64, axle: usize) -> Work {
        Work {
            sliding: output.sliding,
            // Loose ground resists by far more, but then the ground bends and not the tyre.
            rolling: self.resistances[axle] * input.load * (input.spin * input.radius).abs(),
            load: input.load,
            speed: speed_of(input),
            width: self.widths[axle],
            air: weather.air(),
            road: weather.road(),
            water,
            dt: input.dt,
        }
    }
}

fn drive_input(
    input: &ControlInput,
    caps: &Caps,
    contacts: &[WheelContact; 4],
    tyres: &[TyreOutput; 4],
    road_spin: f64,
    dt: f64,
) -> PowertrainInput {
    PowertrainInput {
        throttle: input.throttle,
        throttle_cap: caps.throttle,
        brake: caps.brakes.map(|cap| input.brake.min(cap)),
        shift_up: input.shift_up,
        shift_down: input.shift_down,
        ground_torque: [
            ground_torque(&contacts[0], &tyres[0]),
            ground_torque(&contacts[1], &tyres[1]),
            ground_torque(&contacts[2], &tyres[2]),
            ground_torque(&contacts[3], &tyres[3]),
        ],
        rolling_limit: [tyres[0].rolling, tyres[1].rolling, tyres[2].rolling, tyres[3].rolling],
        road_spin,
        dt,
    }
}

/// A car that turns faster than this in rad/s is in a spin. Backwards on full lock, one gets there at about 4 m/s.
const TURNING_ROUND: f64 = 1.0;

/// How fast the driven wheels would turn if they rolled along with the car. All of its speed counts, since one that slides
/// sideways may roll on at any time. It is below 0 only for one that goes backwards rather than sideways, and that
/// doesn't just point there in the middle of a spin.
fn road_spin(params: &ChassisParams, chassis: &chassis::ChassisState, is_front_driven: bool) -> f64 {
    let axle = if is_front_driven { &params.front } else { &params.rear };
    let speed = chassis.velocity.length();
    let ahead = chassis.orientation.rotate(math::FORWARD).dot(chassis.velocity);
    let spin = math::divide_or(speed, axle.tyre_radius, 0.0);
    let is_turning_round = chassis.angular_velocity.length() > TURNING_ROUND;
    if ahead < -0.7 * speed && !is_turning_round { -spin } else { spin }
}

/// A force that pushes the car forward slows the wheel.
fn ground_torque(contact: &WheelContact, tyre: &TyreOutput) -> f64 {
    -tyre.forward * contact.rolling_radius
}

fn wheel_force(tyres: &[TyreOutput; 4], driven: &PowertrainOutput, momentum: f64, wheel: usize) -> WheelForce {
    WheelForce {
        forward: tyres[wheel].forward,
        left: tyres[wheel].left,
        aligning: tyres[wheel].aligning,
        axle_torque: driven.brake_torque[wheel] + driven.drive_torque[wheel],
        upright_torque: driven.brake_torque[wheel],
        angular_momentum: momentum,
    }
}
