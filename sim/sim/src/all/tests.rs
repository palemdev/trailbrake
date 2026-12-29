//! Runs with small stand-ins for the tyres and the powertrain, so that what `step` itself adds can be
//! checked against numbers worked out by hand.

use aids::Slips;
use chassis::{AxleParams, ChassisParams};
use math::{clamp, vec3, Lut, Quat, FORWARD, UP, ZERO};
use powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use tb_types::{Aids, Ground, Plane, Ribs, Surface, SurfaceKind, TrackPoint, Under, DT, GRAVITY};
use tyre::{MagicFormula, Rubber, Tread, TyreInput, TyreModel, TyreOutput, TyreState, Water};

use super::compose::{heat_of, step as step_parts, Aiding, Drive, Grip, Parts};
use super::*;

mod together;
mod touching;
mod treads;
mod wet;

const REST: ControlInput = ControlInput::NONE;
const FLAT: Plane = Plane::FLAT;

fn slippery(grip: f64) -> Surface {
    Surface { grip, ..Surface::ASPHALT }
}

/// A patch of rubber bristles that stick, bend and slip. `TyreState` holds how far they are bent in m.
struct Bristles {
    friction: f64,
}

impl TyreModel for Bristles {
    fn step(&self, state: &mut TyreState, input: &TyreInput) -> TyreOutput {
        let forward = bristle(&mut state.slip_ratio, input.forward - input.spin * input.radius, input);
        let left = bristle(&mut state.slip_tangent, input.left, input);
        let most = self.friction * input.load;
        let size = (forward * forward + left * left).sqrt();
        let scale = if size > most { most / size } else { 1.0 };
        state.slip_ratio *= scale;
        state.slip_tangent *= scale;
        TyreOutput { forward: forward * scale, left: left * scale, aligning: -0.03 * left * scale, rolling: 0.0, sliding: 0.0 }
    }
}

impl Grip for Bristles {
    fn on(&self, surface: &Surface, condition: f64) -> Bristles {
        Bristles { friction: self.friction * surface.grip * condition }
    }
}

/// They relax as the tyre rolls, over 0.3 m.
fn bristle(bend: &mut f64, speed: f64, input: &TyreInput) -> f64 {
    *bend += (speed - *bend * input.forward.abs() / 0.3) * input.dt;
    -(*bend * 150_000.0 + speed * 1000.0)
}

/// Pushes with the same force whatever happens.
#[derive(Clone, Copy)]
struct Push {
    output: TyreOutput,
}

impl TyreModel for Push {
    fn step(&self, _state: &mut TyreState, _input: &TyreInput) -> TyreOutput {
        self.output
    }
}

impl Grip for Push {
    fn on(&self, _surface: &Surface, _condition: f64) -> Push {
        *self
    }
}

/// Does nothing, but keeps the camber and the radius that it is given.
struct Recorder;

impl TyreModel for Recorder {
    fn step(&self, state: &mut TyreState, input: &TyreInput) -> TyreOutput {
        *state = TyreState { slip_ratio: input.radius, slip_tangent: input.camber };
        NO_FORCE
    }
}

impl Grip for Recorder {
    fn on(&self, _surface: &Surface, _condition: f64) -> Recorder {
        Recorder
    }
}

const NO_FORCE: TyreOutput = TyreOutput { forward: 0.0, left: 0.0, aligning: 0.0, rolling: 0.0, sliding: 0.0 };

/// 600 N m of throttle on each rear wheel, and brakes that hold up to 1500 N m on each wheel.
struct Wheels;

impl Drive for Wheels {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
        let mut output = PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [0.0; 4], clutch_torque: 0.0, engine_torque: 0.0 };
        for wheel in 0..4 {
            let drive = if wheel >= 2 { 600.0 * input.throttle } else { 0.0 };
            let needed = -state.wheel_spin[wheel] / input.dt - drive - input.ground_torque[wheel];
            let most = 1500.0 * input.brake[wheel];
            let brake = clamp(needed, -most, most);
            state.wheel_spin[wheel] += (drive + brake + input.ground_torque[wheel]) * input.dt;
            output.brake_torque[wheel] = brake;
            output.drive_torque[wheel] = drive;
        }
        output
    }
}

/// Holds every wheel's spin with its axle torque, and keeps the first ground torque in `engine_speed`
/// and the last limit of rolling resistance in `shift_left`.
struct Steady;

impl Drive for Steady {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
        let ground = input.ground_torque;
        state.engine_speed = ground[0];
        state.shift_left = input.rolling_limit[3];
        PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [-ground[0], -ground[1], -ground[2], -ground[3]], clutch_torque: 0.0, engine_torque: 0.0 }
    }
}

fn table(points: &[(f64, f64)]) -> Lut {
    Lut::new(points.to_vec()).unwrap()
}

fn axle(position: f64, spring: f64, anti_roll: f64, unsprung_mass: f64) -> AxleParams {
    AxleParams {
        position,
        track: 1.46,
        spring,
        bump_damping: 1600.0,
        rebound_damping: 2800.0,
        anti_roll,
        bump_travel: 0.07,
        droop_travel: 0.07,
        stop_stiffness: 150_000.0,
        roll_centre: 0.06,
        brake_slope: 0.0,
        drive_slope: 0.0,
        unsprung_mass,
        tyre_radius: 0.31,
        tyre_width: 0.2,
        tyre_stiffness: 200_000.0,
        tyre_damping: 500.0,
        camber: table(&[(-0.07, 0.0), (0.07, -0.04)]),
        toe: table(&[(0.0, 0.0)]),
    }
}

/// 1000 kg with its wheels. It has no drag, so that the closed forms below stay short.
fn chassis() -> ChassisParams {
    ChassisParams {
        sprung_mass: 864.0,
        inertia: vec3(290.0, 1050.0, 1150.0),
        mass_height: 0.46,
        front: axle(1.25, 26_000.0, 9000.0, 32.0),
        rear: axle(-1.15, 30_000.0, 3000.0, 36.0),
        steering_lock: 0.55,
        ackermann: 0.0,
        steering_trail: 0.02,
        steering_arm: 0.13,
        steering_feel: 1.0,
        steering_offset: 0.0,
        drag: 0.0,
        side_drag: 0.0,
        drag_height: 0.46,
        downforce_front: 0.0,
        downforce_rear: 0.0,
    }
}

/// 4 m long, and flat on top.
fn body() -> BodyParams {
    BodyParams { nose: 2.1, tail: -1.9, width: 1.72, floor: 0.12, deck: 0.7, roof: 1.2, roof_position: -0.5, roof_width: 1.1 }
}

fn magic_formula() -> MagicFormula {
    MagicFormula {
        grip_forward: 1.2,
        grip_left: 1.15,
        load_sensitivity: 0.08,
        nominal_load: 2500.0,
        stiffness_forward: 24.0,
        stiffness_left: 20.0,
        shape_forward: 1.55,
        shape_left: 1.4,
        curvature_forward: 0.0,
        curvature_left: -0.2,
        camber_thrust: 1.0,
        trail: 0.03,
        relaxation_forward: 0.25,
        relaxation_left: 0.4,
        rolling_resistance: 0.012,
    }
}

fn car() -> Car {
    let powertrain = PowertrainParams {
        torque: table(&[(0.0, 60.0), (105.0, 120.0), (315.0, 185.0), (525.0, 208.0), (735.0, 202.0), (840.0, 165.0)]),
        engine_braking: table(&[(0.0, 12.0), (105.0, 15.0), (420.0, 28.0), (785.0, 45.0)]),
        engine_inertia: 0.12,
        cylinders: 4,
        idle_speed: 95.0,
        speed_limit: 785.0,
        clutch_capacity: 320.0,
        gear_ratios: vec![3.13, 2.05, 1.48, 1.16, 0.97, 0.81],
        reverse_ratio: 3.1,
        final_ratio: 4.1,
        efficiency: 0.93,
        shift_time: 0.08,
        differential_preload: 60.0,
        differential_ramp: 0.35,
        differential_coast_ramp: 0.2,
        is_front_driven: false,
        free_ratio: 1.0,
        brake_torque: 4200.0,
        brake_bias: 0.68,
        wheel_inertia: 0.9,
    };
    let held = Some([rubber().reference; 4]);
    Car { chassis: chassis(), body: body(), powertrain, front_tyre: magic_formula(), rear_tyre: magic_formula(), rubber: rubber(), water: Water::DRY_TYRE, rain_tyres: None, aids: AIDS, held }
}

/// The same with tyres that warm and wear.
fn live_car() -> Car {
    Car { held: None, ..car() }
}

fn rubber() -> Rubber {
    Rubber {
        reference: Tread { surface: 45.0, core: 55.0, wear: 0.0 },
        start_surface: 45.0,
        start_core: 55.0,
        surface_capacity: 900.0,
        core_capacity: 11_000.0,
        conduction: 70.0,
        heat_share: 0.5,
        air_area: 0.36,
        road_conduction: 640.0,
        grip: table(&[(20.0, 0.9), (35.0, 1.0), (70.0, 1.0), (110.0, 0.87), (180.0, 0.65)]),
        wear_energy: 110e6,
        wear_heat: 70.0,
        wear_span: 20.0,
        worn_grip: table(&[(0.0, 1.0), (1.0, 0.92)]),
    }
}

const AIDS: AidsParams = AidsParams {
    abs: Slips { slip: 0.1, slip_turning: 0.05 },
    traction_control: Slips { slip: 0.14, slip_turning: 0.085 },
    first_apart: aids::FIRST_APART,
};

/// What the car needs for them. They work if the input says so.
fn aiding(car: &Car) -> Aiding<'_> {
    Aiding { params: &car.aids, build: super::compose::build_of(car) }
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

/// Steps with one tyre model at all wheels, and fails on a fault.
fn run<T: Grip, D: Drive>(tyre: &T, drive: &D, surface: &Plane, state: &mut State, input: &ControlInput, steps: usize) -> Feedback {
    let (chassis, body) = (chassis(), body());
    let own = car();
    let parts = Parts { chassis: &chassis, body: &body, front_tyre: tyre, rear_tyre: tyre, drive, aids: aiding(&own), heat: heat_of(&own) };
    let mut last = Feedback::NONE;
    for _ in 0..steps {
        last = step_parts(&parts, surface, state, input, DT).unwrap();
    }
    last
}

fn at_rest() -> State {
    initial(&car())
}

/// At rest on a plane that is the level one turned by `turn`.
fn at_rest_on(turn: Quat) -> (State, Plane) {
    let mut state = at_rest();
    let normal = turn.rotate(FLAT.normal);
    state.chassis.position = normal * 0.46;
    state.chassis.orientation = turn;
    (state, Plane { normal, ..FLAT })
}

fn rolling_at(speed: f64) -> State {
    let mut state = at_rest();
    state.chassis.velocity.x = speed;
    state.powertrain.wheel_spin = [speed / 0.306; 4];
    state
}

const RUBBER: Bristles = Bristles { friction: 1.1 };

#[test]
fn stands_still_for_a_minute() {
    let x = vec3(1.0, 0.0, 0.0);
    let y = vec3(0.0, 1.0, 0.0);
    // Level, on a 10% slope upwards and on one banked to the left.
    for turn in [Quat::about(x, 0.0), Quat::about(y, -0.1f64.atan()), Quat::about(x, -0.1f64.atan())] {
        let (mut state, plane) = at_rest_on(turn);
        let start = state.chassis.position;
        let braked = ControlInput { brake: 1.0, ..REST };
        let after_settling = run(&RUBBER, &Wheels, &plane, &mut state, &braked, 5000);
        let settled = state.chassis.position;
        let end = run(&RUBBER, &Wheels, &plane, &mut state, &braked, 55_000);
        assert!((state.chassis.position - start).length() < 0.01);
        assert!((state.chassis.position - settled).length() < 1e-6);
        assert!(state.chassis.velocity.length() < 1e-9);
        // An accelerometer shows 1 g straight up, whichever way the car leans.
        let up = state.chassis.orientation.rotate(end.acceleration);
        assert!((up - vec3(0.0, 0.0, GRAVITY)).length() < 1e-6);
        let total = end.loads[0] + end.loads[1] + end.loads[2] + end.loads[3];
        assert!(near(total, 9810.0 * plane.normal.z, 0.5));
        assert!(near(after_settling.loads[0], end.loads[0], 0.1));
    }
}

#[test]
fn forces_act_in_the_step_that_makes_them() {
    let push = Push { output: TyreOutput { forward: 500.0, left: 0.0, aligning: 0.0, rolling: 7.0, sliding: 0.0 } };
    let mut state = at_rest();
    let first = run(&push, &Steady, &FLAT, &mut state, &REST, 1);
    assert!(first.acceleration.x > 1.0 && state.chassis.velocity.x > 0.001 && state.tick == 1);
    // The force's lever is the front tyre's effective radius: 0.31 m less a third of what 2344.59 N on
    // 200 kN/m make it sink, but for camber.
    let radius = (0.31 - 2344.59 / 600_000.0) * 0.02f64.cos();
    assert!(near(state.powertrain.engine_speed, -500.0 * radius, 1e-3) && state.powertrain.shift_left == 7.0);
    // The drive's torque reaches the body in the same step. It only turns the wheels otherwise, and
    // the body then gets the ground's push at the hubs instead of at the ground.
    let mut without = at_rest();
    run(&push, &Wheels, &FLAT, &mut without, &REST, 1);
    let gained = without.chassis.angular_velocity.y - state.chassis.angular_velocity.y;
    assert!(gained > 0.5 * 4.0 * 500.0 * radius / 1500.0 * DT);
    // Once pitch has settled, 2000 N move 1000 kg.
    let last = run(&push, &Steady, &FLAT, &mut state, &REST, 4000);
    let ahead = state.chassis.orientation.rotate(last.acceleration);
    assert!(near(ahead.x, 2.0, 1e-3) && near(ahead.z, GRAVITY, 1e-3));
}

#[test]
fn falls_freely_without_weight() {
    let mut state = at_rest();
    state.chassis.position.z = 50.0;
    // The droop stops take the wheels' swing out slowly, since only the dampers do.
    let last = run(&RUBBER, &Wheels, &FLAT, &mut state, &REST, 1500);
    assert!(last.loads == [0.0; 4] && last.acceleration.length() < 0.1);
}

/// Drives at 30 m/s with an orientation, locks the wheels, and gives what speed is lost in 1 s.
fn slides(grip: f64, heading: f64) -> (f64, Feedback) {
    let plane = Plane { surface: slippery(grip), ..FLAT };
    let mut state = rolling_at(30.0);
    state.chassis.orientation = Quat::about(FLAT.normal, heading);
    let braked = ControlInput { brake: 1.0, ..REST };
    run(&RUBBER, &Wheels, &plane, &mut state, &braked, 700);
    let before = state.chassis.velocity.length();
    let last = run(&RUBBER, &Wheels, &plane, &mut state, &braked, 1000);
    assert!(state.powertrain.wheel_spin[0].abs() < 1e-9);
    (before - state.chassis.velocity.length(), last)
}

#[test]
fn locked_wheels_stop_the_car_with_the_grip_of_the_ground() {
    for grip in [1.0, 0.5] {
        for heading in [0.0, std::f64::consts::FRAC_PI_2] {
            // Friction 1.1 on the whole weight, whatever its distribution.
            let (slowed, _) = slides(grip, heading);
            assert!(near(slowed, 1.1 * grip * GRAVITY, 0.15 * grip));
        }
        // The brakes hold the wheels against the body, so all of the force acts on it at the ground.
        let (_, last) = slides(grip, 0.0);
        let moved = last.loads[0] + last.loads[1] - 2.0 * 2344.59;
        // They hold them on the effective radius, 8 mm more than the hubs' height.
        let moment = 1.1 * grip * GRAVITY * (864.0 * 0.46 + 136.0 * 0.298 + 1000.0 * 0.008);
        assert!(near(moved, moment / 2.4, 0.03 * moment / 2.4), "{moved} {}", moment / 2.4);
    }
}

#[test]
fn real_tyres_lose_grip_with_the_ground() {
    let tyre = magic_formula();
    let wet = tyre.on(&slippery(0.5), 1.0);
    assert!(wet.grip_forward == 0.6 && wet.grip_left == 0.575 && wet.stiffness_left == tyre.stiffness_left);
    let deep = tyre.on(&Surface { rolling_resistance: 0.25, ..Surface::ASPHALT }, 1.0);
    assert!(deep.rolling_resistance == 0.262 && deep.grip_left == tyre.grip_left);
    // On asphalt it is the same tyre, bit for bit.
    let dry = tyre.on(&Surface::ASPHALT, 1.0);
    assert!(dry.grip_forward == tyre.grip_forward && dry.rolling_resistance == tyre.rolling_resistance);
    // Heat and wear only take grip, and count together with the ground.
    let worn = tyre.on(&slippery(0.5), 0.5);
    assert!(worn.grip_forward == 0.3 && worn.grip_left == 0.2875 && worn.stiffness_forward == tyre.stiffness_forward);
    assert!(worn.rolling_resistance == tyre.rolling_resistance && worn.relaxation_left == tyre.relaxation_left);
}

#[test]
fn each_tyre_gets_its_own_wheel() {
    let (chassis, body) = (chassis(), body());
    let front = Push { output: TyreOutput { forward: 500.0, ..NO_FORCE } };
    let rear = Push { output: TyreOutput { forward: -200.0, ..NO_FORCE } };
    let mut state = at_rest();
    let own = car();
    let parts = Parts { chassis: &chassis, body: &body, front_tyre: &front, rear_tyre: &rear, drive: &Wheels, aids: aiding(&own), heat: heat_of(&own) };
    step_parts(&parts, &FLAT, &mut state, &REST, DT).unwrap();
    let spin = state.powertrain.wheel_spin;
    assert!(spin[0] < 0.0 && spin[1] == spin[0] && spin[2] > 0.0 && spin[3] == spin[2]);

    let mut state = at_rest();
    run(&Recorder, &Wheels, &FLAT, &mut state, &REST, 1);
    // Both wheels of an axle lean inwards by 0.02 rad, so in opposite directions.
    let [left, right, rear_left, rear_right] = state.tyres;
    assert!(near(left.slip_tangent, -0.02, 1e-9) && near(right.slip_tangent, 0.02, 1e-9));
    assert!(near(rear_left.slip_tangent, -0.02, 1e-9) && near(rear_right.slip_tangent, 0.02, 1e-9));
    assert!(near(left.slip_ratio, (0.31 - 2344.59 / 600_000.0) * 0.02f64.cos(), 1e-6));
}

#[test]
fn turns_left_when_steered_left() {
    let mut state = rolling_at(15.0);
    let left = ControlInput { steering: 0.1, ..REST };
    let last = run(&RUBBER, &Wheels, &FLAT, &mut state, &left, 1500);
    assert!(state.chassis.angular_velocity.z > 0.1 && state.chassis.position.y > 1.0);
    // Sideways acceleration is speed times yaw rate, and the wheels want back to the middle.
    let speed = state.chassis.velocity.length();
    assert!(near(last.acceleration.y, speed * state.chassis.angular_velocity.z, 0.3));
    assert!(last.rack_force < -10.0);
    assert!(last.loads[1] > last.loads[0] && last.loads[3] > last.loads[2]);
}

#[test]
fn a_mirrored_input_gives_the_mirrored_state() {
    let mut one = rolling_at(20.0);
    let mut other = one;
    let left = ControlInput { steering: 0.2, throttle: 0.5, ..REST };
    let right = ControlInput { steering: -0.2, ..left };
    let a = run(&RUBBER, &Wheels, &FLAT, &mut one, &left, 2000);
    let b = run(&RUBBER, &Wheels, &FLAT, &mut other, &right, 2000);
    let (p, q) = (one.chassis, other.chassis);
    assert!(p.position.y > 1.0 && near(p.position.y, -q.position.y, 1e-7) && near(p.position.x, q.position.x, 1e-7));
    assert!(near(p.angular_velocity.z, -q.angular_velocity.z, 1e-8) && near(p.travel[0], q.travel[1], 1e-9));
    assert!(near(a.rack_force, -b.rack_force, 1e-5) && near(a.loads[2], b.loads[3], 1e-5));
    assert!(near(one.tyres[0].slip_tangent, -other.tyres[1].slip_tangent, 1e-10));
}

#[test]
fn input_is_cleaned() {
    let wild = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 7.0, -7.0];
    let steering = [0.0, 0.0, 0.0, 1.0, -1.0];
    let pedal = [0.0, 0.0, 0.0, 1.0, 0.0];
    for case in 0..5 {
        let mut one = rolling_at(5.0);
        let mut other = one;
        let given = ControlInput { steering: wild[case], throttle: wild[case], brake: wild[case], ..REST };
        let clean = ControlInput { steering: steering[case], throttle: pedal[case], brake: pedal[case], ..REST };
        run(&RUBBER, &Wheels, &FLAT, &mut one, &given, 50);
        run(&RUBBER, &Wheels, &FLAT, &mut other, &clean, 50);
        assert!(one == other && hash(&one) == hash(&other));
    }
}

/// Checks that a step on `state` gives the fault, changes nothing else, and stays that way.
fn expect_fault<T: Grip>(tyre: &T, state: State, fault: Fault) {
    let (chassis, body) = (chassis(), body());
    // Live tyres, since T and a fault keep the set as it was before the failed step.
    let own = live_car();
    let parts = Parts { chassis: &chassis, body: &body, front_tyre: tyre, rear_tyre: tyre, drive: &Wheels, aids: aiding(&own), heat: heat_of(&own) };
    let mut faulted = state;
    assert!(step_parts(&parts, &FLAT, &mut faulted, &REST, DT) == Err(fault));
    let expected = State { fault: Some(fault), ..state };
    // Hashes, since a NaN isn't equal to itself.
    assert!(hash(&faulted) == hash(&expected));
    assert!(step_parts(&parts, &FLAT, &mut faulted, &REST, DT) == Err(fault));
    assert!(hash(&faulted) == hash(&expected));
}

/// Of a whole car, with what the snapshot says of it.
#[test]
fn aids_keep_the_wheels_turning() {
    let car = car();
    let stopping = |aids: Aids| {
        let mut state = rolling_at(30.0);
        let mut observer = Observer::new(&car);
        let mut last = observer.begin(&car, &FLAT, &state);
        let input = ControlInput { brake: 1.0, shift_up: 1, aids, ..REST };
        for _ in 0..1000 {
            let feedback = step(&car, &FLAT, &mut state, &input).unwrap();
            last = observer.after(&car, &FLAT, &state, &input, &feedback);
        }
        last
    };
    let (bare, aided) = (stopping(Aids::NONE), stopping(Aids::ALL));
    assert!(bare.wheels[0].spin.abs() < 1.0 && bare.aids.brakes == [1.0; 4] && bare.aids.throttle == 1.0);
    let speed = aided.body.velocity.x;
    assert!(speed < bare.body.velocity.x - 1.0 && aided.control.aids == Aids::ALL);
    for wheel in 0..4 {
        assert!(aided.wheels[wheel].spin * 0.306 > 0.7 * speed && aided.aids.brakes[wheel] < 0.95);
    }
    // Both know how fast the car goes, whether an aid is on or not.
    assert!(near(aided.aids.reference_speed, speed, 0.5));
    assert!(near(bare.aids.reference_speed, bare.body.velocity.x, 0.5));
}

/// Each number of the control unit's state counts, also one that nothing reads while the aids are off.
#[test]
fn no_number_of_the_aids_may_be_a_nan() {
    let good = rolling_at(10.0);
    for case in 0..27 {
        let mut state = good;
        let aids = &mut state.aids;
        match case {
            0..4 => aids.wheel_spin[case] = f64::NAN,
            4..8 => aids.turning[case - 4] = f64::NAN,
            8..12 => aids.caps.brakes[case - 8] = f64::NAN,
            12..14 => aids.freed[case - 12] = f64::NAN,
            14 => aids.caps.throttle = f64::NAN,
            15 => aids.push_forward = f64::NAN,
            16 => aids.push_left = f64::NAN,
            17 => aids.forward = f64::NAN,
            18 => aids.left = f64::NAN,
            19 => aids.slope = f64::NAN,
            20 => aids.drive_torque = f64::NAN,
            21 => aids.stuck = f64::NAN,
            22 => aids.probing = f64::NAN,
            23 => aids.looseness = f64::NAN,
            24 => aids.blind = f64::NAN,
            25 => aids.released = f64::NAN,
            _ => (aids.apart, aids.drive_slip) = (f64::NAN, 0.0),
        }
        expect_fault(&RUBBER, state, Fault::NotFinite);
    }
    let mut state = good;
    state.aids.drive_slip = f64::NAN;
    expect_fault(&RUBBER, state, Fault::NotFinite);
}

/// Traction control waits for a shift to end, so it has to see one.
#[test]
fn the_control_unit_sees_a_shift() {
    let car = car();
    let mut state = rolling_at(10.0);
    let input = ControlInput { shift_up: state.powertrain.seen_up + 1, ..REST };
    assert!(!super::compose::sensors(&state, &input).is_shifting);
    step(&car, &FLAT, &mut state, &input).unwrap();
    assert!(super::compose::sensors(&state, &input).is_shifting);
}

/// Its gyroscope is bolted to the car, so in a banked turn it shows what the car turns about its own axis.
#[test]
fn the_gyroscope_leans_with_the_car() {
    let mut state = rolling_at(10.0);
    state.chassis.orientation = Quat::about(FORWARD, 0.6);
    state.chassis.angular_velocity = state.chassis.orientation.rotate(vec3(0.3, -0.2, 0.7));
    assert!(near(super::compose::sensors(&state, &REST).yaw_rate, 0.7, 1e-12));
}

/// If the wheels turn too slowly for the car, the control unit doesn't know better.
#[test]
fn the_control_unit_only_knows_what_its_sensors_say() {
    let car = car();
    let mut state = rolling_at(20.0);
    state.chassis.velocity = vec3(30.0, 0.0, 0.0);
    step(&car, &FLAT, &mut state, &REST).unwrap();
    assert!(near(state.aids.forward, 20.0, 0.6));
}

#[test]
fn a_cap_works_in_the_tick_that_sets_it() {
    let car = car();
    let (mut bare, mut aided) = (rolling_at(30.0), rolling_at(30.0));
    let brake = ControlInput { brake: 1.0, ..REST };
    for _ in 0..200 {
        step(&car, &FLAT, &mut bare, &brake).unwrap();
        step(&car, &FLAT, &mut aided, &ControlInput { aids: Aids::ALL, ..brake }).unwrap();
        let is_held = aided.aids.caps.brakes[0] < 1.0;
        assert!(is_held == (aided.powertrain.wheel_spin[0] > bare.powertrain.wheel_spin[0]));
        if is_held {
            return;
        }
    }
    panic!("ABS never did anything");
}

/// What the control unit believes of the dive is what the car does. One is soft with links that hold it up, and one is stiff.
#[test]
fn a_car_dives_as_its_control_unit_believes() {
    for (springs, slopes) in [((25_000.0, 30_000.0), (0.05, 0.15)), ((110_000.0, 130_000.0), (0.1, 0.0))] {
        let mut car = car();
        (car.chassis.front.spring, car.chassis.rear.spring) = springs;
        (car.chassis.front.brake_slope, car.chassis.rear.brake_slope) = slopes;
        let nose_down = |state: &State| -state.chassis.orientation.rotate(FORWARD).z;
        let mut state = rolling_at(40.0);
        (state.powertrain.gear, state.powertrain.next_gear) = (0, 0);
        drive(&car, &FLAT, &mut state, &REST, 1500);
        let (level, speed) = (nose_down(&state), state.chassis.velocity.x);
        drive(&car, &FLAT, &mut state, &ControlInput { brake: 0.3, ..REST }, 1500);
        let dives = nose_down(&state) - level;
        let braked = state.chassis.velocity.x;
        drive(&car, &FLAT, &mut state, &ControlInput { brake: 0.3, ..REST }, 100);
        let slowing = (braked - state.chassis.velocity.x) / 0.1;
        assert!(slowing > 2.0 && braked < speed - 3.0, "{slowing}");
        let believed = super::compose::build_of(&car).dive * slowing;
        assert!(near(believed, dives, 0.1 * dives), "{believed} instead of {dives}");
    }
}

/// Of a car whose axles have nothing in common, since many a car has the same wheels at both.
#[test]
fn the_control_unit_knows_its_car() {
    let mut car = car();
    (car.chassis.front.tyre_radius, car.chassis.rear.tyre_radius) = (0.28, 0.33);
    (car.chassis.front.track, car.chassis.rear.track) = (1.4, 1.6);
    (car.chassis.front.unsprung_mass, car.chassis.rear.unsprung_mass) = (20.0, 35.0);
    (car.powertrain.brake_torque, car.powertrain.brake_bias) = (4000.0, 0.75);
    let build = super::compose::build_of(&car);
    // The rolling radius is a third of the tyre's sink less.
    let (front, rear) = (&car.chassis.front, &car.chassis.rear);
    let load = 0.5 * build.mass * GRAVITY / (front.position - rear.position);
    assert!(near(build.radius[0], 0.28 + load * rear.position / (3.0 * front.tyre_stiffness), 1e-12));
    assert!(near(build.radius[1], 0.33 - load * front.position / (3.0 * rear.tyre_stiffness), 1e-12));
    assert!(build.aside == [0.7, 0.8]);
    assert!(build.ahead == [car.chassis.front.position, car.chassis.rear.position] && build.ahead[1] < 0.0);
    assert!(build.brake_torque == [1500.0, 500.0] && build.mass == car.chassis.sprung_mass + 110.0);
    assert!(build.wheel_inertia == car.powertrain.wheel_inertia && build.steering_lock == car.chassis.steering_lock);
    assert!(build.drag == car.chassis.drag);
}

#[test]
fn a_bad_state_faults_and_stops() {
    let good = rolling_at(10.0);
    let mut bad = [good; 20];
    bad[0].chassis.velocity.y = f64::NAN;
    bad[1].chassis.orientation.w = f64::NAN;
    bad[2].chassis.travel[3] = f64::INFINITY;
    bad[3].tyres[1].slip_ratio = f64::NAN;
    bad[4].powertrain.wheel_spin[2] = f64::NEG_INFINITY;
    bad[5].powertrain.shift_left = f64::NAN;
    bad[6].chassis.velocity.x = 1000.0;
    bad[7].chassis.position.y = -1e9;
    bad[8].chassis.travel[0] = -3.0;
    bad[9].powertrain.engine_speed = 1e6;
    bad[10].chassis.angular_velocity.x = -60.0;
    bad[11].aids.forward = f64::NAN;
    bad[12].aids.caps.brakes[3] = f64::NAN;
    bad[13].aids.push_left = f64::INFINITY;
    bad[14].treads[0].surface = f64::NAN;
    bad[15].treads[1].core = f64::INFINITY;
    bad[16].treads[3].wear = f64::NAN;
    bad[17].treads[2].surface = -1.0;
    bad[18].treads[0].core = 1000.0;
    bad[19].treads[1].wear = 1.5;
    for case in 0..20 {
        expect_fault(&RUBBER, bad[case], if case < 6 || (case > 10 && case < 17) { Fault::NotFinite } else { Fault::OutOfRange });
    }
}

#[test]
fn a_bad_surface_faults() {
    let (chassis, body) = (chassis(), body());
    let own = car();
    let parts = Parts { chassis: &chassis, body: &body, front_tyre: &RUBBER, rear_tyre: &RUBBER, drive: &Wheels, aids: aiding(&own), heat: heat_of(&own) };
    let good = rolling_at(10.0);
    let sticky = Surface { rolling_resistance: f64::NAN, ..Surface::ASPHALT };
    for plane in [
        Plane { surface: slippery(f64::NAN), ..FLAT },
        Plane { surface: sticky, ..FLAT },
        Plane { normal: vec3(0.0, 0.0, f64::INFINITY), ..FLAT },
    ] {
        let mut state = good;
        assert!(step_parts(&parts, &plane, &mut state, &REST, DT) == Err(Fault::NotFinite));
        assert!(state == State { fault: Some(Fault::NotFinite), ..good });
    }
}

#[test]
fn a_step_that_goes_wrong_leaves_the_last_good_state() {
    let good = rolling_at(10.0);
    expect_fault(&Push { output: TyreOutput { left: f64::NAN, ..NO_FORCE } }, good, Fault::NotFinite);
    expect_fault(&Push { output: TyreOutput { aligning: f64::INFINITY, ..NO_FORCE } }, good, Fault::NotFinite);
    expect_fault(&Push { output: TyreOutput { forward: 1e9, ..NO_FORCE } }, good, Fault::OutOfRange);
}

/// `state` with one of its fields changed, or `None` if there are no more.
fn changed(state: &State, field: usize) -> Option<State> {
    let mut s = *state;
    match field {
        0 => s.tick += 1,
        1 => s.chassis.position.x += 1e-9,
        2 => s.chassis.position.y += 1e-9,
        3 => s.chassis.position.z += 1e-9,
        4 => s.chassis.velocity.x += 1e-9,
        5 => s.chassis.velocity.y += 1e-9,
        6 => s.chassis.velocity.z += 1e-9,
        7 => s.chassis.orientation.w -= 1e-9,
        8 => s.chassis.orientation.x += 1e-9,
        9 => s.chassis.orientation.y += 1e-9,
        10 => s.chassis.orientation.z += 1e-9,
        11 => s.chassis.angular_velocity.x += 1e-9,
        12 => s.chassis.angular_velocity.y += 1e-9,
        13 => s.chassis.angular_velocity.z += 1e-9,
        14 => s.powertrain.engine_speed += 1e-9,
        15 => s.powertrain.is_stalled = !s.powertrain.is_stalled,
        16 => s.powertrain.gear = -1,
        17 => s.powertrain.next_gear = -1,
        18 => s.powertrain.shift_left += 1e-9,
        19 => s.powertrain.queued_shift = -1,
        20 => s.powertrain.seen_up += 1,
        21 => s.powertrain.seen_down += 1,
        22 => s.fault = Some(Fault::NotFinite),
        23 => s.fault = Some(Fault::OutOfRange),
        // The sign of a zero is one of its bits.
        24 => s.chassis.velocity.y = -0.0,
        25..=28 => s.chassis.travel[field - 25] += 1e-9,
        29..=32 => s.chassis.travel_speed[field - 29] += 1e-9,
        33..=36 => s.powertrain.wheel_spin[field - 33] += 1e-9,
        37..=40 => s.tyres[field - 37].slip_ratio += 1e-9,
        41..=44 => s.tyres[field - 41].slip_tangent += 1e-9,
        45..=48 => s.segments[field - 45] = Segment(7),
        49 => s.last_blow = Some(Blow { tick: 3, speed: 5.0 }),
        50 => s.last_blow = Some(Blow { tick: 4, speed: 5.0 }),
        51 => s.last_blow = Some(Blow { tick: 3, speed: 6.0 }),
        52..=55 => s.treads[field - 52].surface += 1e-9,
        56..=59 => s.treads[field - 56].core += 1e-9,
        60..=63 => s.treads[field - 60].wear += 1e-9,
        _ => return None,
    }
    Some(s)
}

#[test]
fn the_hash_sees_every_field() {
    let state = at_rest();
    let mut seen = vec![hash(&state)];
    let mut field = 0;
    while let Some(other) = changed(&state, field) {
        let value = hash(&other);
        assert!(!seen.contains(&value), "field {field}");
        seen.push(value);
        field += 1;
    }
    assert!(field == 64 && hash(&state) == seen[0]);
}

#[test]
fn the_whole_car_steps() {
    let car = car();
    let mut state = initial(&car);
    let mut again = state;
    for tick in 0..1000 {
        let input = ControlInput { steering: 0.1, throttle: 0.3, ..REST };
        let feedback = step(&car, &FLAT, &mut state, &input).unwrap();
        assert!(step(&car, &FLAT, &mut again, &input).unwrap() == feedback);
        assert!(state.tick == tick + 1);
        let loads = feedback.loads;
        assert!(near(loads[0] + loads[1] + loads[2] + loads[3], 9810.0, 500.0));
    }
    assert!(state == again && hash(&state) == hash(&again) && hash(&state) != hash(&initial(&car)));
    assert!(near(state.chassis.position.z, 0.46, 0.02));
}

/// Two halves of a tick against a whole one, and a second of them, in which the car speeds up and turns.
#[test]
fn a_tick_can_have_another_length() {
    let car = car();
    let input = ControlInput { steering: 0.05, throttle: 0.5, ..REST };
    let (mut whole, mut halves) = (rolling_at(20.0), rolling_at(20.0));
    for ticks in [1, 999] {
        for _ in 0..ticks {
            step(&car, &FLAT, &mut whole, &input).unwrap();
            for _ in 0..2 {
                step_by(&car, &FLAT, &mut halves, &input, 0.5 * DT).unwrap();
            }
        }
        // The error of a tick is of the order of its length: speeds of m/s^2 * DT, and what they add up to.
        let (a, b, slack) = (&whole.chassis, &halves.chassis, if ticks == 1 { 0.001 } else { 0.03 });
        assert!((a.velocity - b.velocity).length() < slack && (a.position - b.position).length() < slack);
        assert!(near(a.angular_velocity.z, b.angular_velocity.z, slack));
    }
    assert!(halves.tick == 2 * whole.tick && whole.chassis.position.y > 0.5);
}

/// Steps the whole car, and fails on a fault.
fn drive(car: &Car, plane: &Plane, state: &mut State, input: &ControlInput, steps: usize) -> Feedback {
    let mut last = Feedback::NONE;
    for _ in 0..steps {
        last = step(car, plane, state, input).unwrap();
    }
    last
}

#[test]
fn the_whole_car_stands_still_for_a_minute() {
    let car = car();
    assert!(car.is_valid());
    let x = vec3(1.0, 0.0, 0.0);
    let y = vec3(0.0, 1.0, 0.0);
    let slope = 0.1f64.atan();
    let turns = [Quat::about(y, slope), Quat::about(y, -slope), Quat::about(x, slope), Quat::about(x, -slope)];
    let braked = ControlInput { brake: 1.0, ..REST };
    for turn in turns {
        let (mut state, plane) = at_rest_on(turn);
        let start = state.chassis.position;
        drive(&car, &plane, &mut state, &braked, 5000);
        let settled = state.chassis.position;
        drive(&car, &plane, &mut state, &braked, 55_000);
        assert!((state.chassis.position - start).length() < 0.01);
        assert!((state.chassis.position - settled).length() < 1e-5);
    }
    // On the level it needs no brakes.
    let mut state = at_rest();
    let start = state.chassis.position;
    drive(&car, &FLAT, &mut state, &REST, 60_000);
    assert!((state.chassis.position - start).length() < 0.001);
}

/// The test car in neutral, with wheels that toe in and lean in as a road car's do.
fn aligned_car(toe: f64) -> Car {
    let mut car = car();
    car.chassis.rear.toe = table(&[(0.0, toe)]);
    car.chassis.front.camber = table(&[(0.0, -0.035)]);
    car.chassis.rear.camber = table(&[(0.0, -0.026)]);
    car
}

fn neutral(state: &mut State) {
    state.powertrain.gear = 0;
    state.powertrain.next_gear = 0;
}

/// Camber thrust acts through the toe angle and pushes the car, which rolling resistance has to hold.
#[test]
fn the_whole_car_does_not_creep_without_brakes() {
    for toe in [0.0017, 0.0051, -0.01] {
        for gear in [0, 1] {
            let car = aligned_car(toe);
            let mut state = at_rest();
            state.powertrain.gear = gear;
            state.powertrain.next_gear = gear;
            drive(&car, &FLAT, &mut state, &REST, 2000);
            let settled = state.chassis.position;
            drive(&car, &FLAT, &mut state, &REST, 60_000);
            let moved = (state.chassis.position - settled).length();
            assert!(moved < 1e-5, "{toe} {gear} {moved}");
        }
    }
}

/// The speed that the wheels' inertia takes away: 4 * 0.9 kg m^2 at a radius of 0.306 m on 1000 kg.
const ROLLING_MASS: f64 = 1.0 + 4.0 * 0.9 / (0.306 * 0.306) / 1000.0;

#[test]
fn the_whole_car_rolls_down_what_its_resistance_cannot_hold() {
    let car = aligned_car(0.0);
    // Rolling resistance is 0.012 of the load, so it holds a slope of 1.1% and no more.
    for (slope, rolls) in [(0.011, false), (0.015, true), (0.1, true), (-0.015, true)] {
        let (mut state, plane) = at_rest_on(Quat::about(vec3(0.0, 1.0, 0.0), f64::atan(slope)));
        neutral(&mut state);
        drive(&car, &plane, &mut state, &REST, 2000);
        let before = state.chassis;
        drive(&car, &plane, &mut state, &REST, 3000);
        let gained = (state.chassis.velocity - before.velocity).length() / 3.0;
        // Gravity along the slope less resistance to the load across it.
        let net = GRAVITY * plane.normal.z * (slope.abs() - 0.012);
        if rolls {
            let expected = net / ROLLING_MASS;
            assert!(near(gained, expected, 0.01 * expected), "{slope}");
            assert!(state.chassis.velocity.x * slope > 0.0);
        } else {
            assert!((state.chassis.position - before.position).length() < 1e-5);
        }
    }
}

#[test]
fn the_whole_car_coasts_to_a_stop_and_stays() {
    let car = aligned_car(0.0);
    let mut state = rolling_at(3.0);
    neutral(&mut state);
    drive(&car, &FLAT, &mut state, &REST, 3000);
    let speed = state.chassis.velocity.x;
    drive(&car, &FLAT, &mut state, &REST, 5000);
    // The whole of the resistance, once.
    let slowed = (speed - state.chassis.velocity.x) / 5.0;
    let expected = 0.012 * GRAVITY / ROLLING_MASS;
    assert!(near(slowed, expected, 0.01 * expected));
    let mut last = state.chassis.velocity.x;
    while last > 0.01 {
        drive(&car, &FLAT, &mut state, &REST, 1);
        assert!(state.chassis.velocity.x < last + 1e-6);
        last = state.chassis.velocity.x;
    }
    // It rocks on its tyres and suspension for a moment.
    drive(&car, &FLAT, &mut state, &REST, 3000);
    let stopped = state.chassis.position;
    drive(&car, &FLAT, &mut state, &REST, 10_000);
    assert!((state.chassis.position - stopped).length() < 1e-5);
}

#[test]
fn the_whole_car_settles_after_a_drop_and_a_stop() {
    let car = car();
    let mut dropped = at_rest();
    dropped.chassis.position.z += 0.2;
    drive(&car, &FLAT, &mut dropped, &REST, 4000);
    assert!(near(dropped.chassis.position.z, 0.46, 0.005));

    let mut state = rolling_at(30.0);
    state.powertrain.gear = 0;
    state.powertrain.next_gear = 0;
    let braked = ControlInput { brake: 1.0, ..REST };
    let hard = drive(&car, &FLAT, &mut state, &braked, 1000);
    assert!(hard.acceleration.x < -8.0 && hard.loads[0] > hard.loads[2]);
    drive(&car, &FLAT, &mut state, &braked, 5000);
    let stopped = state.chassis.position;
    drive(&car, &FLAT, &mut state, &braked, 5000);
    assert!((state.chassis.position - stopped).length() < 1e-5 && stopped.y.abs() < 1e-6);
}

/// The steering in rad that the car needs beyond the wheelbase over the radius, and its sideways
/// acceleration as speed times yaw rate. It rolls in neutral at 20 m/s and steers by 0.011 rad.
fn excess_steering(car: &Car) -> (f64, f64) {
    let mut state = rolling_at(20.0);
    state.powertrain.gear = 0;
    state.powertrain.next_gear = 0;
    drive(car, &FLAT, &mut state, &ControlInput { steering: 0.02, ..REST }, 3000);
    let speed = state.chassis.velocity.length();
    let yaw_rate = state.chassis.angular_velocity.z;
    (0.02 * 0.55 - 2.4 * yaw_rate / speed, speed * yaw_rate)
}

#[test]
fn turns_like_a_bicycle_model_at_low_acceleration() {
    // Without what the linear model leaves out: trail, camber, rolling resistance and a locking
    // differential.
    let mut car = car();
    car.powertrain.differential_preload = 0.0;
    car.powertrain.differential_ramp = 0.0;
    car.powertrain.differential_coast_ramp = 0.0;
    car.front_tyre.trail = 0.0;
    car.front_tyre.rolling_resistance = 0.0;
    // Roll leans the wheels too, so it isn't enough to straighten them.
    car.front_tyre.camber_thrust = 0.0;
    car.chassis.front.camber = table(&[(0.0, 0.0)]);
    car.chassis.rear.camber = table(&[(0.0, 0.0)]);
    car.rear_tyre = car.front_tyre;
    // Stiffness goes with load, so equal tyres neither understeer nor oversteer.
    let (neutral, _) = excess_steering(&car);
    assert!(near(neutral, 0.0, 5e-5));
    // Each axle's slip is a / (g * stiffness).
    car.front_tyre.stiffness_left = 16.0;
    let (soft_front, acceleration) = excess_steering(&car);
    let expected = acceleration / GRAVITY * (1.0 / 16.0 - 1.0 / 20.0);
    assert!(acceleration > 1.0 && near(soft_front, expected, 0.05 * expected));
}

/// A staircase: 100 m, then 0.1 m up, and so on. Each step is a segment.
struct Stairs;

impl Road for Stairs {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let step = (point.x / 100.0).floor();
        *near = Segment(step.max(0.0) as u32);
        let surface = Surface { kind: SurfaceKind::Kerb, ..Surface::ASPHALT };
        Ground::even(vec3(point.x, point.y, 0.1 * step), UP, surface)
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        Some(TrackPoint { distance: point.x, offset: near.0 as f64 })
    }
}

#[test]
fn each_wheel_remembers_its_segment() {
    let car = car();
    let mut state = standing(&car, &Stairs, vec3(250.0, 3.0, 9.0), FORWARD);
    // The third step, 0.2 m up.
    assert!(state.segments == [Segment(2); 4] && state.chassis.position == vec3(250.0, 3.0, 0.2 + 0.46));
    // Its rear wheels come from the step below.
    state.chassis.position.x = 299.5;
    let first = step(&car, &Stairs, &mut state, &REST).unwrap();
    assert!(state.segments == [Segment(3), Segment(3), Segment(2), Segment(2)] && first.loads[0] > 2.0 * first.loads[2]);
    // The initial state knows none, and the first step finds them.
    let mut lost = initial(&car);
    assert!(lost.segments == [Segment::UNKNOWN; 4]);
    step(&car, &Stairs, &mut lost, &REST).unwrap();
    assert!(lost.segments == [Segment(0); 4]);
}

#[test]
fn a_car_stands_square_on_a_slope() {
    // It falls by 3 in 4 along y.
    let slope = Plane { normal: vec3(0.0, 0.6, 0.8), ..FLAT };
    let facing = Quat::about(UP, 0.5).times(Quat::about(FORWARD, 0.5)).rotate(FORWARD);
    let level = standing(&car(), &FLAT, vec3(30.0, -7.0, 0.6), facing).chassis;
    assert!((level.position - vec3(30.0, -7.0, 0.46)).length() < 1e-12);
    assert!((level.orientation.rotate(FORWARD) - vec3(0.5f64.cos(), 0.5f64.sin(), 0.0)).length() < 1e-12);

    let tilted = standing(&car(), &slope, vec3(5.0, 4.0, -2.5), FORWARD).chassis;
    // The point is 0.4 above the plane: 4 * 0.6 - 2.5 * 0.8. The foot is (5, 3.76, -2.82).
    let expected = vec3(5.0, 3.76, -2.82) + slope.normal * 0.46;
    assert!((tilted.position - expected).length() < 1e-9);
    assert!((tilted.orientation.rotate(UP) - slope.normal).length() < 1e-9);
    assert!((tilted.orientation.rotate(FORWARD) - FORWARD).length() < 1e-9);
    assert!(tilted.velocity == ZERO);
}

#[test]
fn a_snapshot_shows_the_car() {
    let car = car();
    let mut observer = Observer::new(&car);
    let mut state = standing(&car, &Stairs, vec3(250.0, 3.0, 0.0), FORWARD);
    let first = observer.begin(&car, &Stairs, &state);
    assert!(first.epoch == 0 && first.tick == 0 && first.control == REST && first.gear == 1 && first.fault.is_none());
    // The tyre at rest sinks by 2344.59 N on 200 kN/m, and the hub is that much lower.
    assert!((first.wheels[0].centre - vec3(1.25, 0.73, 0.31 - 0.46 - 2344.59 / 200_000.0)).length() < 1e-7);
    assert!(near(first.wheels[1].load, 2344.59, 0.01) && first.wheels[1].is_touching());
    // The camber thrust of the four wheels lifts the body a little in the first step.
    assert!(near(first.acceleration.z, GRAVITY, 0.05) && first.wheels[3].surface == SurfaceKind::Kerb);
    assert!(first.place == Some(TrackPoint { distance: 250.0, offset: 2.0 }) && state.segments == [Segment(2); 4]);

    // An input beyond its range counts as full lock, which is 0.55 rad.
    let input = ControlInput { steering: 3.0, ..REST };
    // Rolling: 10 rad in the 100 ms to come.
    state.chassis.velocity.x = 31.0;
    state.powertrain.wheel_spin = [100.0; 4];
    let mut angles = 0.0;
    let mut last = first;
    for _ in 0..100 {
        let feedback = step(&car, &Stairs, &mut state, &input).unwrap();
        last = observer.after(&car, &Stairs, &state, &input, &feedback);
        angles += state.powertrain.wheel_spin[1] * DT;
        assert!(last.wheels[1].load == feedback.loads[1] && last.rack_force == feedback.rack_force);
        assert!(last.wheels[1].angle >= 0.0 && last.wheels[1].angle < 6.283185307179587);
    }
    assert!(angles > 7.0 && near(math::wrap_half(last.wheels[1].angle - angles), 0.0, 1e-12));
    assert!(last.tick == 100 && last.epoch == 0 && last.control.steering == 1.0);
    assert!(last.wheels[0].steer == 0.55 && last.wheels[2].steer == 0.0);
    assert!(last.body.position == state.chassis.position && last.wheels[1].spin == state.powertrain.wheel_spin[1]);
    let again = observer.begin(&car, &Stairs, &state);
    assert!(again.epoch == 1 && again.wheels[1].angle == 0.0 && again.tick == 100);
}

/// Level ground whose planes are tilted as somebody likes, with ribs that every wheel is on.
struct Ribbed {
    normal: Vec3,
    base: Vec3,
    ribs: Vec3,
}

impl Road for Ribbed {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        Ground { normal: self.normal, base: self.base, ..Ground::even(vec3(point.x, point.y, 0.0), UP, Surface::ASPHALT) }
    }

    fn under(&self, _point: Vec3, _near: &mut Segment) -> Under {
        Under { surface: Surface::ASPHALT, rib_height: 0.008, ribs: self.ribs, bumps: 0.0 }
    }
}

/// A car on its roof, whose wheels touch nothing, slides over ribs as if there were none.
#[test]
fn the_body_goes_by_the_ground_without_ribs() {
    let car = car();
    let slope = vec3(0.1, 0.0, 1.0).normalized_or(UP);
    let slide = |normal: Vec3, base: Vec3| {
        let mut state = at_rest();
        state.chassis.velocity.x = 12.0;
        state.chassis.orientation = Quat::about(FORWARD, 3.0);
        state.chassis.position.z = 0.8;
        for _ in 0..1500 {
            step(&car, &Ribbed { normal, base, ribs: ZERO }, &mut state, &REST).unwrap();
        }
        state.chassis
    };
    let even = slide(UP, UP);
    assert!(even.velocity.x < 8.0 && even.position.z < 0.8);
    assert!(slide(slope, UP) == even && slide(UP, slope) != even);
    // The wheels do feel them.
    let stand = |normal: Vec3, base: Vec3| {
        let mut state = at_rest();
        step(&car, &Ribbed { normal, base, ribs: ZERO }, &mut state, &REST).unwrap();
        state.chassis
    };
    assert!(stand(slope, UP) != stand(UP, UP) && stand(UP, slope) == stand(UP, UP));
}

/// Whoever puts a car on ribs gets it square on the kerb, and not on the slope of one rib.
#[test]
fn a_car_is_put_on_the_ground_without_ribs() {
    let slope = vec3(-0.05, 0.0, 1.0).normalized_or(UP);
    let put = |normal: Vec3, base: Vec3| {
        let chassis = standing(&car(), &Ribbed { normal, base, ribs: ZERO }, ZERO, FORWARD).chassis;
        (chassis.position, chassis.orientation)
    };
    assert!(put(slope, UP) == put(UP, UP) && put(UP, slope) == put(slope, slope) && put(UP, slope) != put(UP, UP));
}

/// Ribs that only the wheels may look at. Elsewhere it gives nothing that can be used.
struct UnderWheels {
    ribbed: Ribbed,
    hubs: [Vec3; 4],
}

impl Road for UnderWheels {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let ground = self.ribbed.ground(point, near);
        let is_wheel = self.hubs.iter().any(|hub| (point.x - hub.x).abs() + (point.y - hub.y).abs() < 0.01);
        if is_wheel { ground } else { Ground { base: vec3(f64::NAN, 0.0, 1.0), ..ground } }
    }
}

/// However steep a rib is under a wheel, the body is as far from the ground as without it. So it doesn't look for the
/// ground itself, which would give the same and take its time.
#[test]
fn ribs_do_not_bring_the_body_near_the_ground() {
    let car = car();
    let slope = vec3(0.3, 0.0, 1.0).normalized_or(UP);
    let once = |normal: Vec3, base: Vec3| {
        let mut state = at_rest();
        let hubs = chassis::wheel_centres(&car.chassis, &state.chassis);
        step(&car, &UnderWheels { ribbed: Ribbed { normal, base, ribs: ZERO }, hubs }, &mut state, &REST).is_ok()
    };
    assert!(once(UP, UP) && once(slope, UP) && !once(UP, slope));
}

#[test]
fn bad_ground_below_the_ribs_faults() {
    for base in [vec3(f64::NAN, 0.0, 1.0), vec3(0.0, 0.0, f64::INFINITY)] {
        let bad = Ribbed { normal: UP, base, ribs: ZERO };
        assert!(step(&car(), &bad, &mut at_rest(), &REST) == Err(Fault::NotFinite));
    }
}

#[test]
fn a_snapshot_counts_the_ribs_that_a_wheel_crosses() {
    let car = car();
    // 2 in a metre, across the way that a car goes which faces along x.
    let road = Ribbed { normal: UP, base: UP, ribs: vec3(2.0, 0.0, 0.0) };
    let rates = |velocity: Vec3, turning: f64| {
        let mut state = at_rest();
        state.chassis.velocity = velocity;
        state.chassis.angular_velocity = vec3(0.0, 0.0, turning);
        let seen = Observer::new(&car).begin(&car, &road, &state);
        assert!(seen.wheels.iter().all(|wheel| wheel.ribs.height == 0.008));
        seen.wheels.map(|wheel| wheel.ribs.rate)
    };
    assert!(rates(vec3(10.0, 3.0, -1.0), 0.0) == [20.0; 4] && rates(vec3(-10.0, 0.0, 0.0), 0.0) == [20.0; 4]);
    assert!(rates(vec3(0.0, 10.0, 0.0), 0.0) == [0.0; 4] && rates(ZERO, 0.0) == [0.0; 4]);
    // In a left turn the left wheels are slower, by half the track width for each rad/s.
    let turning = rates(vec3(10.0, 0.0, 0.0), 1.0);
    assert!(near(turning[0], 2.0 * (10.0 - 0.73), 1e-9) && near(turning[1], 2.0 * (10.0 + 0.73), 1e-9));
    // On ground without ribs there is nothing to hear.
    let mut state = at_rest();
    state.chassis.velocity.x = 10.0;
    let plain = Observer::new(&car).begin(&car, &FLAT, &state);
    assert!(plain.wheels.iter().all(|wheel| wheel.ribs == Ribs::NONE));
}

/// The snapshot's angles against what the contacts make of the same wheels.
#[test]
fn wheels_look_as_they_roll() {
    let mut car = car();
    car.chassis.front.toe = table(&[(-0.07, -0.01), (0.07, 0.02)]);
    let mut state = at_rest();
    state.chassis.travel = [0.03, -0.02, 0.05, -0.06];
    state.chassis.orientation = Quat::about(UP, 0.7).times(Quat::about(FORWARD, 0.05));
    let level = Ground::even(ZERO, UP, Surface::ASPHALT);
    for steering in [-1.0, -0.3, 0.0, 0.6, 1.0] {
        let input = ControlInput { steering, ..REST };
        let seen = Observer::new(&car).after(&car, &FLAT, &state, &input, &Feedback::NONE);
        let contacts = chassis::contacts(&car.chassis, &state.chassis, steering, &[level; 4]);
        let centres = chassis::wheel_centres(&car.chassis, &state.chassis);
        for i in 0..4 {
            let wheel = &seen.wheels[i];
            let axle = seen.body.orientation.times(wheel.direction()).rotate(math::LEFT);
            assert!((axle.cross(UP).normalized_or(ZERO) - contacts[i].forward).length() < 1e-12);
            assert!(near((-axle.z).asin(), contacts[i].camber, 1e-12));
            let centre = seen.body.position + seen.body.orientation.rotate(wheel.centre);
            assert!((centre - centres[i]).length() < 1e-12);
        }
    }
}

#[test]
fn a_car_is_described() {
    let car = car();
    let info = info(&car);
    assert!(near(info.front.load_at_rest, 2344.59, 0.01) && near(info.rear.load_at_rest, 2560.41, 0.01));
    assert!(info.gear_count() == 6 && info.wheelbase() == 2.4 && info.axle_of(1).position == 1.25);
    assert!(info.axle_of(2).position == -1.15 && info.front.wheel_radius == 0.31);
    // The most that the tyre gives sideways at its load at rest is at the peak, and grip_used says so on any ground.
    let peak = car.front_tyre.peak();
    for grip in [1.0, 0.4] {
        let tyre = car.front_tyre.on(&slippery(grip), 1.0);
        let (ratio, tangent) = tyre.peak_slips(&peak, 2344.59);
        let state = TyreState { slip_ratio: ratio, slip_tangent: 0.0 };
        assert!(near(tyre.grip_used(&peak, &state, 2344.59), 1.0, 1e-9));
        let state = TyreState { slip_ratio: 0.0, slip_tangent: -tangent };
        assert!(near(tyre.grip_used(&peak, &state, 2344.59), 1.0, 1e-9));
    }
    assert!(near(info.front.peak_slip_ratio, car.front_tyre.peak_slips(&peak, 2344.59).0, 1e-6));
}

/// Against a calculation by hand, for a car with slicks and a wing.
#[test]
fn what_a_car_holds_in_a_turn_is_its_own() {
    let mut car = car();
    let slick = MagicFormula { grip_left: 1.6, load_sensitivity: 0.0, ..magic_formula() };
    (car.front_tyre, car.rear_tyre) = (slick.clone(), slick);
    (car.chassis.downforce_front, car.chassis.downforce_rear) = (1.5, 2.5);
    (car.body.nose, car.body.tail, car.body.width) = (2.5, -2.2, 2.03);
    let info = info(&car);
    assert!(near(info.length, 4.7, 1e-9) && info.width == 2.03);
    assert!(near(info.turning_grip, 0.87 * 1.6 * GRAVITY, 1e-9));
    // The front axle carries 4689 N, and its share of the downforce is the smaller one.
    let expected = 0.87 * 1.6 * GRAVITY * 1.5 / 4689.18;
    assert!(near(info.turning_grip_by_square, expected, 1e-7) && near(info.turning_grip_at(60.0), info.turning_grip + 3600.0 * expected, 1e-3));
}

/// Against a calculation by hand: the front tyres hold 1.6 times their load, which braking raises by the pedal times what
/// all brakes push with, times the height of the centre of mass by the wheelbase.
#[test]
fn where_the_brakes_lock_the_wheels_is_the_cars_own() {
    let mut car = car();
    let slick = MagicFormula { grip_forward: 1.6, load_sensitivity: 0.0, ..magic_formula() };
    (car.front_tyre, car.rear_tyre) = (slick.clone(), slick);
    (car.chassis.downforce_front, car.chassis.downforce_rear) = (1.5, 2.5);
    (car.chassis.front.tyre_radius, car.chassis.rear.tyre_radius) = (0.34, 0.34);
    car.chassis.mass_height = 0.43;
    (car.powertrain.brake_torque, car.powertrain.brake_bias) = (9000.0, 0.8);
    let info = info(&car);
    let pushes = 9000.0 / 0.34;
    let share = 1.6 / (0.8 * pushes - 1.6 * pushes * 0.43 / 2.4);
    assert!(near(info.locking_pedal, 4689.18 * share, 1e-5));
    assert!(near(info.locking_pedal_by_square, 1.5 * share, 1e-8));
    // With most of the brakes at the back, the rear wheels lock first, and braking takes weight off them.
    car.powertrain.brake_bias = 0.3;
    let share = 1.6 / (0.7 * pushes + 1.6 * pushes * 0.43 / 2.4);
    assert!(near(super::info(&car).locking_pedal, 5120.82 * share, 1e-5));
}

/// The tyres of a car that braked to a halt stay wound up against each other while the brakes hold the wheels.
#[test]
fn reverse_goes_in_with_the_brakes_on_but_not_in_a_slide() {
    let car = car();
    for brake in [0.3, 0.6, 1.0] {
        let mut state = initial(&car);
        let drive = |state: &mut State, input: &ControlInput, ticks: u32| {
            for _ in 0..ticks {
                step(&car, &FLAT, state, input).unwrap();
            }
        };
        drive(&mut state, &ControlInput { throttle: 1.0, ..REST }, 3000);
        assert!(state.chassis.velocity.x > 10.0);
        // Two downshifts while it still slides or rolls leave it in first gear.
        let mut input = ControlInput { brake, shift_down: 2, ..REST };
        drive(&mut state, &input, 200);
        assert!(state.powertrain.gear == 1 && state.chassis.velocity.x > 3.0);
        drive(&mut state, &input, 8000);
        assert!(state.chassis.velocity.length() < 0.01);
        input.shift_down = 4;
        drive(&mut state, &input, 500);
        assert!(state.powertrain.gear == -1);
    }
}

#[test]
fn reverse_goes_in_while_the_car_rolls_backwards_but_not_sideways() {
    let car = car();
    for (velocity, spin, gear) in [
        (vec3(-8.0, 0.0, 0.0), -26.0, -1),
        (vec3(-8.0, 3.0, 0.0), 0.0, -1),
        (vec3(-2.0, 12.0, 0.0), 0.0, 1),
        // The engine would turn at 1.5 times its limit.
        (vec3(-28.0, 0.0, 0.0), -90.0, 1),
    ] {
        let mut state = at_rest();
        state.chassis.velocity = velocity;
        state.powertrain.wheel_spin = [spin; 4];
        for _ in 0..200 {
            step(&car, &FLAT, &mut state, &ControlInput { shift_down: 2, ..REST }).unwrap();
        }
        assert!(state.powertrain.gear == gear, "{velocity:?}: {}", state.powertrain.gear);
    }
}

/// The car points backwards for a moment in each spin. A driver who shifts down too often must not end up in reverse.
#[test]
fn reverse_stays_out_in_a_spin() {
    let car = car();
    for speed in [12.0, 18.0, 25.0] {
        for yaw_rate in [2.0, 4.0, 6.0] {
            for brake in [0.0, 0.5, 1.0] {
                let mut state = rolling_at(speed);
                state.powertrain.gear = 2;
                state.powertrain.next_gear = 2;
                state.chassis.angular_velocity.z = yaw_rate;
                for tick in 0..5000 {
                    let input = ControlInput { brake, shift_down: 1 + tick / 250, ..REST };
                    step(&car, &FLAT, &mut state, &input).unwrap();
                    let ahead = state.chassis.orientation.rotate(FORWARD).dot(state.chassis.velocity);
                    let is_wrong = state.powertrain.gear < 0 && ahead > 3.0;
                    assert!(!is_wrong, "{speed} m/s, {yaw_rate} rad/s, brake {brake}: reverse at {ahead} m/s in tick {tick}");
                }
            }
        }
    }
}

/// A tyre is a spring of a few cm. What a slide leaves in it mustn't throw the car back when the slide ends.
#[test]
fn a_slide_that_ends_does_not_throw_the_car_back() {
    let car = car();
    for brake in [0.0, 1.0] {
        for forward in [0.0, 1.0, 2.0, 5.0] {
            for left in [3.0, 6.0, 12.0] {
                let mut state = at_rest();
                state.chassis.velocity = vec3(forward, left, 0.0);
                state.powertrain.wheel_spin = [forward / 0.31; 4];
                let mut back = 0.0_f64;
                for _ in 0..4000 {
                    step(&car, &FLAT, &mut state, &ControlInput { brake, ..REST }).unwrap();
                    back = back.max(-state.chassis.velocity.y);
                }
                assert!(back < 0.8, "{forward} m/s ahead and {left} m/s aside, brake {brake}: back at {back} m/s");
            }
        }
    }
}

/// Its wheels aren't equal, so a radius of the wrong axle would show.
#[test]
fn a_car_can_be_driven_by_its_front_wheels() {
    let rear = car();
    let mut car = rear.clone();
    (car.chassis.front.tyre_radius, car.chassis.rear.tyre_radius) = (0.29, 0.34);
    (car.powertrain.is_front_driven, car.powertrain.free_ratio) = (true, 0.34 / 0.29);
    assert!(info(&car).is_front_driven && !info(&rear).is_front_driven);
    let mut state = initial(&car);
    let full = ControlInput { throttle: 1.0, ..REST };
    drive(&car, &FLAT, &mut state, &full, 1500);
    let [a, b, c, d] = state.powertrain.wheel_spin;
    let speed = state.chassis.velocity.x;
    // The front wheels pull, and the rear ones only roll along.
    assert!(speed > 4.0 && near(c * 0.34, speed, 0.03 * speed) && near(d * 0.34, speed, 0.03 * speed));
    assert!(a * 0.29 > 1.02 * speed && b * 0.29 > 1.02 * speed);
    assert!(state.aids.drive_torque > 500.0);
    // At this speed, the driven wheels turn the engine too fast for the gear below only by their own radius.
    let ratio = car.powertrain.gear_ratios[0] * car.powertrain.final_ratio;
    let mut fast = rolling_at(785.0 / ratio * 0.32);
    fast.powertrain.wheel_spin = [0.0; 4];
    (fast.powertrain.gear, fast.powertrain.next_gear) = (2, 2);
    let mut other = fast;
    step(&car, &FLAT, &mut fast, &ControlInput { shift_down: 1, ..REST }).unwrap();
    assert!(fast.powertrain.next_gear == 2);
    (car.powertrain.is_front_driven, car.powertrain.free_ratio) = (false, 1.0);
    step(&car, &FLAT, &mut other, &ControlInput { shift_down: 1, ..REST }).unwrap();
    assert!(other.powertrain.next_gear == 1);
}
