//! Runs with small stand-ins for the tyres and the powertrain, so that what `step` itself adds can be
//! checked against numbers worked out by hand.

use s2_chassis::{AxleParams, ChassisParams, Ground, GRAVITY};
use s2_math::{clamp, vec3, Lut, Quat, Vec3, ZERO};
use s2_powertrain::{PowertrainInput, PowertrainOutput, PowertrainParams, PowertrainState};
use s2_tyre::{MagicFormula, TyreInput, TyreModel, TyreOutput, TyreState};

use super::compose::{step as step_parts, Drive, Grip, Parts};
use super::*;

const REST: ControlInput = ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 };
const FLAT: Plane = Plane { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, grip: 1.0 };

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
        TyreOutput { forward: forward * scale, left: left * scale, aligning: -0.03 * left * scale, rolling: 0.0 }
    }
}

impl Grip for Bristles {
    fn on(&self, grip: f64) -> Bristles {
        Bristles { friction: self.friction * grip }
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
    fn on(&self, _grip: f64) -> Push {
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
    fn on(&self, _grip: f64) -> Recorder {
        Recorder
    }
}

const NO_FORCE: TyreOutput = TyreOutput { forward: 0.0, left: 0.0, aligning: 0.0, rolling: 0.0 };

/// 600 N m of throttle on each rear wheel, and brakes that hold up to 1500 N m on each wheel.
struct Wheels;

impl Drive for Wheels {
    fn step(&self, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
        let mut output = PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [0.0; 4], clutch_torque: 0.0 };
        for wheel in 0..4 {
            let drive = if wheel >= 2 { 600.0 * input.throttle } else { 0.0 };
            let needed = -state.wheel_spin[wheel] / input.dt - drive - input.ground_torque[wheel];
            let most = 1500.0 * input.brake;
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
        PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [-ground[0], -ground[1], -ground[2], -ground[3]], clutch_torque: 0.0 }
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
        unsprung_mass,
        tyre_radius: 0.31,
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
        steering_trail: 0.02,
        steering_arm: 0.13,
        drag: 0.0,
        downforce_front: 0.0,
        downforce_rear: 0.0,
    }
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
        brake_torque: 4200.0,
        brake_bias: 0.68,
        wheel_inertia: 0.9,
    };
    Car { chassis: chassis(), powertrain, front_tyre: magic_formula(), rear_tyre: magic_formula() }
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

/// Steps with one tyre model at all wheels, and fails on a fault.
fn run<T: Grip, D: Drive>(tyre: &T, drive: &D, surface: &Plane, state: &mut State, input: &ControlInput, steps: usize) -> Feedback {
    let chassis = chassis();
    let parts = Parts { chassis: &chassis, front_tyre: tyre, rear_tyre: tyre, drive };
    let mut last = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO };
    for _ in 0..steps {
        last = step_parts(&parts, surface, state, input).unwrap();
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
    (state, Plane { normal, grip: 1.0 })
}

fn rolling_at(speed: f64) -> State {
    let mut state = at_rest();
    state.chassis.velocity.x = speed;
    state.powertrain.wheel_spin = [speed / 0.306; 4];
    state
}

const RUBBER: Bristles = Bristles { friction: 1.1 };

#[test]
fn a_plane_projects_points_onto_itself() {
    let plane = Plane { normal: vec3(0.0, -3.0, 4.0), grip: 0.7 };
    let ground: Ground = plane.below(vec3(5.0, 1.0, 2.0));
    // The point is (-3 + 8) / 5 = 1 m above the plane, along (0, -0.6, 0.8).
    assert!((ground.point - vec3(5.0, 1.6, 1.2)).length() < 1e-12);
    assert!((ground.normal - vec3(0.0, -0.6, 0.8)).length() < 1e-12 && ground.grip == 0.7);
    assert!((Plane { normal: ZERO, grip: 1.0 }.below(vec3(1.0, 2.0, 3.0)).point - vec3(1.0, 2.0, 0.0)).length() < 1e-12);
}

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
    let push = Push { output: TyreOutput { forward: 500.0, left: 0.0, aligning: 0.0, rolling: 7.0 } };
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
    let plane = Plane { grip, ..FLAT };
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
    let wet = tyre.on(0.5);
    assert!(wet.grip_forward == 0.6 && wet.grip_left == 0.575 && wet.stiffness_left == tyre.stiffness_left);
}

#[test]
fn each_tyre_gets_its_own_wheel() {
    let chassis = chassis();
    let front = Push { output: TyreOutput { forward: 500.0, ..NO_FORCE } };
    let rear = Push { output: TyreOutput { forward: -200.0, ..NO_FORCE } };
    let mut state = at_rest();
    let parts = Parts { chassis: &chassis, front_tyre: &front, rear_tyre: &rear, drive: &Wheels };
    step_parts(&parts, &FLAT, &mut state, &REST).unwrap();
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
    let chassis = chassis();
    let parts = Parts { chassis: &chassis, front_tyre: tyre, rear_tyre: tyre, drive: &Wheels };
    let mut faulted = state;
    assert!(step_parts(&parts, &FLAT, &mut faulted, &REST) == Err(fault));
    let expected = State { fault: Some(fault), ..state };
    // Hashes, since a NaN isn't equal to itself.
    assert!(hash(&faulted) == hash(&expected));
    assert!(step_parts(&parts, &FLAT, &mut faulted, &REST) == Err(fault));
    assert!(hash(&faulted) == hash(&expected));
}

#[test]
fn a_bad_state_faults_and_stops() {
    let good = rolling_at(10.0);
    let mut bad = [good; 11];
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
    bad[10].chassis.orientation = Quat::about(vec3(1.0, 0.0, 0.0), 2.0);
    for case in 0..11 {
        expect_fault(&RUBBER, bad[case], if case < 6 { Fault::NotFinite } else { Fault::OutOfRange });
    }
}

#[test]
fn a_bad_surface_faults() {
    let chassis = chassis();
    let parts = Parts { chassis: &chassis, front_tyre: &RUBBER, rear_tyre: &RUBBER, drive: &Wheels };
    let good = rolling_at(10.0);
    for plane in [Plane { grip: f64::NAN, ..FLAT }, Plane { normal: vec3(0.0, 0.0, f64::INFINITY), ..FLAT }] {
        let mut state = good;
        assert!(step_parts(&parts, &plane, &mut state, &REST) == Err(Fault::NotFinite));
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
    assert!(field == 45 && hash(&state) == seen[0]);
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

/// Steps the whole car, and fails on a fault.
fn drive(car: &Car, plane: &Plane, state: &mut State, input: &ControlInput, steps: usize) -> Feedback {
    let mut last = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO };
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
