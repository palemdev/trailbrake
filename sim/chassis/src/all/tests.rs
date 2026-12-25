//! Checks against hand calculations and conservation laws. The forces at the wheels are given here,
//! so that no tyre model is needed.

use super::geometry::{hub, scrub_of, upright_turn_of};
use super::suspension::strut_forces;
use super::*;
use tb_types::{Ground, Surface, DT, GRAVITY};

mod air;
mod ground;
mod links;
mod steering;
mod transient;

const FREE: WheelForce = WheelForce { forward: 0.0, left: 0.0, aligning: 0.0, axle_torque: 0.0, upright_torque: 0.0, angular_momentum: 0.0 };

fn table(points: &[(f64, f64)]) -> Lut {
    Lut::new(points.to_vec()).unwrap()
}

/// 1000 kg with the wheels, 48% of it on the front axle.
fn sports_car() -> ChassisParams {
    ChassisParams {
        sprung_mass: 864.0,
        inertia: vec3(290.0, 1050.0, 1150.0),
        mass_height: 0.46,
        front: AxleParams {
            position: 1.25,
            track: 1.46,
            spring: 26_000.0,
            bump_damping: 1600.0,
            rebound_damping: 2800.0,
            anti_roll: 9000.0,
            bump_travel: 0.07,
            droop_travel: 0.07,
            stop_stiffness: 150_000.0,
            roll_centre: 0.05,
            brake_slope: 0.0,
            drive_slope: 0.0,
            unsprung_mass: 32.0,
            tyre_radius: 0.31,
            tyre_width: 0.2,
            tyre_stiffness: 200_000.0,
            tyre_damping: 500.0,
            camber: table(&[(-0.07, 0.002), (0.0, -0.0175), (0.07, -0.042)]),
            toe: table(&[(-0.07, 0.001), (0.0, 0.0), (0.07, -0.002)]),
        },
        rear: AxleParams {
            position: -1.15,
            track: 1.47,
            spring: 30_000.0,
            bump_damping: 1700.0,
            rebound_damping: 3000.0,
            anti_roll: 3000.0,
            bump_travel: 0.07,
            droop_travel: 0.07,
            stop_stiffness: 150_000.0,
            roll_centre: 0.09,
            brake_slope: 0.0,
            drive_slope: 0.0,
            unsprung_mass: 36.0,
            tyre_radius: 0.31,
            tyre_width: 0.2,
            tyre_stiffness: 210_000.0,
            tyre_damping: 500.0,
            camber: table(&[(-0.07, 0.0), (0.0, -0.022), (0.07, -0.048)]),
            toe: table(&[(-0.07, 0.001), (0.0, 0.003), (0.07, 0.005)]),
        },
        steering_lock: 0.55,
        ackermann: 0.0,
        steering_trail: 0.02,
        steering_arm: 0.13,
        drag: 0.38,
        side_drag: 1.8,
        drag_height: 0.5,
        downforce_front: 0.08,
        downforce_rear: 0.15,
    }
}

fn without_air() -> ChassisParams {
    let mut params = sports_car();
    params.drag = 0.0;
    params.side_drag = 0.0;
    params.downforce_front = 0.0;
    params.downforce_rear = 0.0;
    params
}

fn without_losses() -> ChassisParams {
    let mut params = without_air();
    params.front.bump_damping = 0.0;
    params.front.rebound_damping = 0.0;
    params.front.tyre_damping = 0.0;
    params.rear.bump_damping = 0.0;
    params.rear.rebound_damping = 0.0;
    params.rear.tyre_damping = 0.0;
    params
}

fn plane(normal: Vec3) -> [Ground; 4] {
    [Ground::even(ZERO, normal, Surface::ASPHALT); 4]
}

fn flat() -> [Ground; 4] {
    plane(vec3(0.0, 0.0, 1.0))
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn near_vector(a: Vec3, b: Vec3, tolerance: f64) -> bool {
    near(a.x, b.x, tolerance) && near(a.y, b.y, tolerance) && near(a.z, b.z, tolerance)
}

/// Gives each wheel the axle torque that keeps its spin steady.
fn rolling(contacts: &[WheelContact; 4], forces: [WheelForce; 4]) -> [WheelForce; 4] {
    let mut result = forces;
    for wheel in 0..4 {
        result[wheel].axle_torque = forces[wheel].forward * contacts[wheel].rolling_radius;
    }
    result
}

/// Runs with constant forces on wheels of steady spin, and returns the last contacts.
fn run(params: &ChassisParams, state: &mut ChassisState, ground: &[Ground; 4], forces: [WheelForce; 4], steps: usize) -> [WheelContact; 4] {
    for _ in 0..steps {
        let now = contacts(params, state, 0.0, ground);
        advance(params, state, &now, &rolling(&now, forces), 1.0, DT);
    }
    contacts(params, state, 0.0, ground)
}

fn total_load(contacts: &[WheelContact; 4]) -> f64 {
    contacts[0].load + contacts[1].load + contacts[2].load + contacts[3].load
}

fn total_mass(params: &ChassisParams) -> f64 {
    params.sprung_mass + 2.0 * (params.front.unsprung_mass + params.rear.unsprung_mass)
}

#[test]
fn starts_in_equilibrium() {
    let params = sports_car();
    let mut state = initial(&params);
    let start = contacts(&params, &state, 0.0, &flat());
    // By hand: 864 kg * 9.81 = 8475.84 N of body, of which 1.15 / 2.4 is in front, and the wheels.
    let front = 0.5 * 8475.84 * 1.15 / 2.4 + 32.0 * 9.81;
    let rear = 0.5 * 8475.84 * 1.25 / 2.4 + 36.0 * 9.81;
    assert!(near(front, 2344.59, 0.01) && near(rear, 2560.41, 0.01));
    assert!(near(start[0].load, front, 1e-6) && near(start[1].load, front, 1e-6));
    assert!(near(start[2].load, rear, 1e-6) && near(start[3].load, rear, 1e-6));
    let end = run(&params, &mut state, &flat(), [FREE; 4], 5000);
    assert!(near_vector(state.position, vec3(0.0, 0.0, 0.46), 1e-9));
    assert!(near(total_load(&end), 1000.0 * GRAVITY, 1e-6));
    assert!(near(end[0].point.z, 0.0, 1e-12) && near(end[0].point.x, 1.25, 1e-9) && near(end[0].point.y, 0.73, 1e-9));
}

#[test]
fn settles_after_a_drop() {
    let params = sports_car();
    let mut state = initial(&params);
    state.position.z += 0.2 + 0.07;
    state.travel = [-0.07; 4];
    let mut highest: f64 = 0.0;
    for _ in 0..4000 {
        let now = contacts(&params, &state, 0.0, &flat());
        for wheel in 0..4 {
            assert!(now[wheel].load >= 0.0);
            highest = highest.max(now[wheel].load);
        }
        advance(&params, &mut state, &now, &[FREE; 4], 1.0, DT);
        assert!(state.position.z > 0.3 && state.position.z < 0.74);
    }
    assert!(highest > 5000.0 && highest < 40_000.0);
    assert!(near(state.position.z, 0.46, 1e-5) && near(state.travel[0], 0.0, 1e-5) && near(state.travel[3], 0.0, 1e-5));
}

#[test]
fn lifted_wheels_carry_nothing_and_the_whole_falls_with_gravity() {
    let params = sports_car();
    let mut state = initial(&params);
    state.position.z = 100.0;
    let start = centre_of_mass(&params, &state);
    // The ground doesn't hold a tyre that is pressed in but leaves fast.
    let mut leaving = initial(&params);
    leaving.velocity.z = 8.0;
    assert!(contacts(&params, &leaving, 0.0, &flat())[0].load == 0.0);
    let end = run(&params, &mut state, &flat(), [FREE; 4], 500);
    assert!(total_load(&end) == 0.0);
    let fallen = start.0 - centre_of_mass(&params, &state).0;
    // Drag at the end is 9 N against a weight of 9810 N.
    assert!(near(fallen.z, 0.5 * GRAVITY * 0.5 * 0.5, 0.004));
    // The springs have pushed the wheels down, onto the droop stops.
    assert!(state.travel[0] < -0.06 && state.travel[2] < -0.06);
}

#[test]
fn braking_moves_load_forward_by_the_closed_form() {
    let params = without_air();
    let mut state = initial(&params);
    state.velocity.x = 40.0;
    let force = WheelForce { forward: -2000.0, ..FREE };
    let end = run(&params, &mut state, &flat(), [force; 4], 3000);
    // 8 m/s^2, the body's centre at its height now and the wheels' at their hubs.
    let hubs = wheel_centres(&params, &state);
    let mut moment = 8.0 * (864.0 * state.position.z + 64.0 * hubs[0].z + 72.0 * hubs[2].z);
    // The torques that keep the wheels' spin act on a longer lever, by two thirds of the tyres' sink.
    for wheel in 0..4 {
        moment += 2000.0 * (end[wheel].rolling_radius - hubs[wheel].z);
    }
    // Pitching about its own centre, the body carries the hubs back a little.
    let behind = centre_of_mass(&params, &state).0.x - hubs[2].x;
    let front = (9810.0 * behind + moment) / (hubs[0].x - hubs[2].x);
    assert!(near(end[0].load + end[1].load, front, 0.0005 * front), "{} {front}", end[0].load + end[1].load);
    assert!(near(total_load(&end), 9810.0, 5.0));
    assert!(near(state.velocity.x, 40.0 - 24.0, 0.02));
    // Nose down: the front struts are in bump and body x points below the horizon.
    assert!(state.travel[0] > 0.01 && state.travel[2] < -0.01);
    assert!(state.orientation.rotate(vec3(1.0, 0.0, 0.0)).z < -0.01);
}

#[test]
fn axle_torque_pitches_the_body_the_other_way() {
    let params = without_air();
    let mut state = initial(&params);
    let now = contacts(&params, &state, 0.0, &flat());
    let drive = WheelForce { axle_torque: 300.0, ..FREE };
    advance(&params, &mut state, &now, &[FREE, FREE, drive, drive], 1.0, DT);
    // Drive turns the wheels about +y, so the nose goes up, and there is no net force.
    assert!(state.angular_velocity.y < 0.0);
    // The total momentum doesn't change, so the body moves only against its own wheels.
    assert!(near_vector(centre_of_mass(&params, &state).1, ZERO, 1e-6));
    // Without wheel spin to take it, the ground's force would lift the front less.
    let mut spun = initial(&params);
    let mut steady = initial(&params);
    let push = WheelForce { forward: 1000.0, ..FREE };
    advance(&params, &mut spun, &now, &[FREE, FREE, push, push], 1.0, DT);
    advance(&params, &mut steady, &now, &rolling(&now, [FREE, FREE, push, push]), 1.0, DT);
    assert!(steady.angular_velocity.y < spun.angular_velocity.y && spun.angular_velocity.y < 0.0);
}

/// Load that moves from one side to the other at each axle, for a steady sideways acceleration with
/// body roll `roll`. Each axle's share goes through the links as its roll centre says, and through
/// springs and bars as the roll and the tyres' squash say.
fn transfer(axle: &AxleParams, side_force: f64, roll: f64) -> f64 {
    let rate = axle.spring + 2.0 * axle.anti_roll;
    let through_links = side_force * axle.roll_centre / axle.track;
    (through_links + 0.5 * rate * axle.track * roll) / (1.0 + rate / axle.tyre_stiffness)
}

/// Runs at 6 m/s^2 to the left and gives the load transfer of both axles.
fn corner_at_6(params: &ChassisParams) -> (f64, f64) {
    let mut state = initial(params);
    let front = WheelForce { left: 2344.59 * 6.0 / GRAVITY, ..FREE };
    let rear = WheelForce { left: 2560.41 * 6.0 / GRAVITY, ..FREE };
    let end = run(params, &mut state, &flat(), [front, front, rear, rear], 3000);
    // The body leans out of the turn, to its right.
    let left = state.orientation.rotate(vec3(0.0, 1.0, 0.0));
    let roll = left.z.asin();
    assert!(roll > 0.01);

    let transfers = (0.5 * (end[1].load - end[0].load), 0.5 * (end[3].load - end[2].load));
    assert!(near(transfers.0, transfer(&params.front, 2.0 * front.left, roll), 0.01 * transfers.0));
    assert!(near(transfers.1, transfer(&params.rear, 2.0 * rear.left, roll), 0.01 * transfers.1));
    // The moment about the ground, with the body's centre moved out over its wheels by the roll.
    let inertia = 6.0 * (864.0 * state.position.z + 136.0 * 0.297);
    let lean = 864.0 * GRAVITY * roll * (0.46 - 0.297);
    let total = transfers.0 * params.front.track + transfers.1 * params.rear.track;
    assert!(near(total, inertia + lean, 0.01 * total));
    transfers
}

#[test]
fn cornering_moves_load_outwards_by_the_closed_form() {
    let base = without_air();
    let (front, rear) = corner_at_6(&base);

    let mut stiff = base.clone();
    stiff.front.anti_roll *= 2.0;
    let (stiff_front, stiff_rear) = corner_at_6(&stiff);
    assert!(stiff_front > front + 50.0 && stiff_rear < rear - 50.0);

    // The share that setups go by.
    for (params, front, rear) in [(&base, front, rear), (&stiff, stiff_front, stiff_rear)] {
        assert!(near(front_transfer_share(params), front / (front + rear), 0.003));
    }

    let mut raised = base.clone();
    raised.rear.roll_centre = 0.25;
    let (raised_front, raised_rear) = corner_at_6(&raised);
    assert!(raised_front < front - 50.0 && raised_rear > rear + 50.0);
    assert!(near(front_transfer_share(&raised), raised_front / (raised_front + raised_rear), 0.003));
}

#[test]
fn a_roll_centre_at_the_mass_leaves_little_to_the_springs() {
    let mut params = without_air();
    let front = WheelForce { left: 1000.0, ..FREE };
    let rear = WheelForce { left: 1000.0 * 2560.41 / 2344.59, ..FREE };
    let forces = [front, front, rear, rear];
    let mut usual = initial(&params);
    run(&params, &mut usual, &flat(), forces, 3000);
    params.front.roll_centre = 0.46;
    params.rear.roll_centre = 0.46;
    let mut raised = initial(&params);
    let end = run(&params, &mut raised, &flat(), forces, 3000);
    // The body then rolls as far as the tyres give. The links also lift against the wheels' own
    // 136 kg at 4.19 m/s^2, which are 0.163 m lower, and that rolls it back on the springs and bars.
    let squash = (end[1].load - end[0].load) / params.front.tyre_stiffness;
    let stiffness = 0.5 * (44_000.0 * 1.46 * 1.46 + 36_000.0 * 1.47 * 1.47);
    let roll = raised.orientation.rotate(vec3(0.0, 1.0, 0.0)).z;
    assert!(near(roll, squash / params.front.track - 4.19 * 136.0 * 0.163 / stiffness, 0.0002));
    assert!(roll < 0.4 * usual.orientation.rotate(vec3(0.0, 1.0, 0.0)).z);
}

#[test]
fn struts_split_pure_roll_by_their_stiffness() {
    let params = sports_car();
    let mut state = initial(&params);
    let rest = strut_forces(&params, &state);
    state.travel = [-0.01, 0.01, -0.01, 0.01];
    let rolled = strut_forces(&params, &state);
    // Springs by 1 cm, bars by the 2 cm between the sides.
    assert!(near(rolled[1] - rest[1], 260.0 + 180.0, 1e-9) && near(rolled[0] - rest[0], -440.0, 1e-9));
    assert!(near(rolled[3] - rest[3], 300.0 + 60.0, 1e-9) && near(rolled[2] - rest[2], -360.0, 1e-9));
    state.travel = [0.08, 0.08, -0.08, -0.08];
    let stopped = strut_forces(&params, &state);
    assert!(near(stopped[0] - rest[0], 2080.0 + 1500.0, 1e-9) && near(stopped[2] - rest[2], -2400.0 - 1500.0, 1e-9));
    state.travel = [0.0; 4];
    state.travel_speed = [0.1, -0.1, 0.1, -0.1];
    let moving = strut_forces(&params, &state);
    assert!(near(moving[0] - rest[0], 160.0, 1e-9) && near(moving[1] - rest[1], -280.0, 1e-9));
}

#[test]
fn slides_down_a_smooth_bank() {
    let params = without_air();
    let angle: f64 = 0.2;
    // Banked down to the car's right.
    let normal = vec3(0.0, -angle.sin(), angle.cos());
    let mut state = initial(&params);
    state.orientation = Quat::about(vec3(1.0, 0.0, 0.0), angle);
    state.position = normal * params.mass_height;
    let end = run(&params, &mut state, &plane(normal), [FREE; 4], 3000);
    assert!(near(total_load(&end), 9810.0 * angle.cos(), 1.0));
    // Nothing holds it, so no moment turns it and both sides carry the same.
    assert!(near(end[0].load, end[1].load, 0.5) && near(end[2].load, end[3].load, 0.5));
    let downhill = vec3(0.0, -angle.cos(), -angle.sin());
    assert!(near(state.velocity.dot(downhill), GRAVITY * angle.sin() * 3.0, 1e-3));
    assert!(near(state.velocity.dot(normal), 0.0, 1e-3) && near(state.velocity.x, 0.0, 1e-3));
}

#[test]
fn stands_on_a_bank_that_holds_it() {
    let params = without_air();
    let angle: f64 = 0.2;
    let normal = vec3(0.0, -angle.sin(), angle.cos());
    let mut state = initial(&params);
    state.orientation = Quat::about(vec3(1.0, 0.0, 0.0), angle);
    state.position = normal * params.mass_height;
    let front = WheelForce { left: 2344.59 * angle.sin(), ..FREE };
    let rear = WheelForce { left: 2560.41 * angle.sin(), ..FREE };
    let end = run(&params, &mut state, &plane(normal), [front, front, rear, rear], 3000);
    assert!(state.velocity.length() < 0.02);
    let down_the_slope = (end[1].load - end[0].load) * 1.46 + (end[3].load - end[2].load) * 1.47;
    let moment = 2.0 * GRAVITY * angle.sin() * (864.0 * 0.46 + 136.0 * 0.297);
    // The body also leans downhill by about a degree, which adds a few percent.
    assert!(down_the_slope > moment && down_the_slope < 1.05 * moment);
}

/// The same state seen in a mirror that swaps left and right.
fn mirrored(state: &ChassisState) -> ChassisState {
    let flip = |v: Vec3| vec3(v.x, -v.y, v.z);
    let swap = |v: [f64; 4]| [v[1], v[0], v[3], v[2]];
    let q = state.orientation;
    ChassisState {
        position: flip(state.position),
        velocity: flip(state.velocity),
        orientation: Quat { w: q.w, x: -q.x, y: q.y, z: -q.z },
        angular_velocity: -flip(state.angular_velocity),
        travel: swap(state.travel),
        travel_speed: swap(state.travel_speed),
    }
}

fn mirrored_force(force: WheelForce) -> WheelForce {
    WheelForce { left: -force.left, aligning: -force.aligning, ..force }
}

#[test]
fn a_mirrored_input_gives_the_mirrored_state() {
    let params = sports_car();
    let mut one = initial(&params);
    one.velocity = vec3(20.0, 1.0, 0.0);
    one.angular_velocity = vec3(0.1, 0.2, 0.3);
    one.travel = [0.01, -0.02, 0.03, 0.0];
    let mut other = mirrored(&one);
    let forces = [
        WheelForce { forward: 100.0, left: 900.0, aligning: -20.0, axle_torque: 40.0, ..FREE },
        WheelForce { forward: -200.0, left: 1500.0, aligning: 10.0, axle_torque: -90.0, ..FREE },
        WheelForce { forward: 700.0, left: 800.0, aligning: 5.0, axle_torque: 300.0, ..FREE },
        WheelForce { forward: 400.0, left: -300.0, aligning: 0.0, axle_torque: 10.0, ..FREE },
    ];
    let mut swapped = [FREE; 4];
    for wheel in 0..4 {
        swapped[wheel] = mirrored_force(forces[wheel ^ 1]);
    }
    for _ in 0..1000 {
        let a = contacts(&params, &one, 0.4, &flat());
        let b = contacts(&params, &other, -0.4, &flat());
        assert!((a[0].camber + b[1].camber).abs() < 1e-9 && (a[2].speed_left + b[3].speed_left).abs() < 1e-9);
        let rack = advance(&params, &mut one, &a, &forces, 1.0, DT);
        let other_rack = advance(&params, &mut other, &b, &swapped, 1.0, DT);
        assert!((rack + other_rack).abs() < 1e-9);
    }
    let back = mirrored(&other);
    assert!(near_vector(one.position, back.position, 1e-8) && near_vector(one.velocity, back.velocity, 1e-8));
    assert!(near_vector(one.angular_velocity, back.angular_velocity, 1e-8));
    assert!((one.position.y).abs() > 0.1);
}

#[test]
fn wheels_point_where_steering_toe_and_camber_say() {
    let mut params = sports_car();
    params.front.toe = table(&[(0.0, 0.01)]);
    let state = initial(&params);
    let straight = contacts(&params, &state, 0.0, &flat());
    // Toe-in points the left wheel to the right, and the right one to the left.
    assert!(near(straight[0].forward.y, -0.01, 1e-5) && near(straight[1].forward.y, 0.01, 1e-5));
    // Negative camber leans the left wheel's top to the right.
    assert!(near(straight[0].camber, -0.0175, 1e-9) && near(straight[1].camber, 0.0175, 1e-9));
    let turned = contacts(&params, &state, 1.0, &flat());
    assert!(near(turned[1].forward.y, 0.56f64.sin(), 1e-3) && near(turned[2].forward.y, -0.003, 1e-5));
    assert!(near_vector(turned[0].left, turned[0].normal.cross(turned[0].forward), 1e-12));
}

#[test]
fn tyres_roll_on_a_radius_that_follows_a_third_of_their_sink() {
    let mut params = sports_car();
    params.rear.camber = table(&[(0.0, 0.0)]);
    let mut state = initial(&params);
    let sunk = contacts(&params, &state, 0.0, &flat())[2];
    let sink = 2560.41 / 210_000.0;
    assert!(near(sunk.rolling_radius, 0.31 - sink / 3.0, 1e-7), "{}", sunk.rolling_radius);
    // The contact point is still on the ground.
    assert!(near(sunk.point.z, 0.0, 1e-12));
    state.position.z = 5.0;
    assert!(near(contacts(&params, &state, 0.0, &flat())[2].rolling_radius, 0.31, 1e-12));
}

/// The ground's force pushes the car, turns the wheels and rubs. A wheel without slip doesn't rub, so
/// what the first two take has to add up to what the driveshafts put in.
#[test]
fn rolling_without_slip_takes_and_gives_no_power() {
    let params = without_losses();
    let mut state = initial(&params);
    state.velocity.x = 20.0;
    let ground = flat();
    let before = energy(&params, &state, &ground);
    let mut work = 0.0;
    for _ in 0..2000 {
        let now = contacts(&params, &state, 0.0, &ground);
        let force = WheelForce { forward: 1000.0, ..FREE };
        // Massless wheels: the shafts' torque is the ground's.
        let forces = rolling(&now, [force; 4]);
        for wheel in 0..4 {
            let axis = now[wheel].left * now[wheel].camber.cos() - now[wheel].normal * now[wheel].camber.sin();
            let spin = now[wheel].speed_forward / now[wheel].rolling_radius;
            work += forces[wheel].axle_torque * (spin - axis.dot(state.angular_velocity)) * DT;
        }
        advance(&params, &mut state, &now, &forces, 1.0, DT);
    }
    let gained = energy(&params, &state, &ground) - before;
    assert!(gained > 100_000.0 && near(work, gained, 0.001 * gained), "{work} {gained}");
}

#[test]
fn contact_speeds_follow_the_body() {
    let mut params = sports_car();
    params.rear.camber = table(&[(0.0, 0.0)]);
    params.rear.toe = table(&[(0.0, 0.0)]);
    let mut state = initial(&params);
    let height = 0.31 - 2560.41 / 210_000.0;
    // Yaw to the left takes the rear to the right, and the left side backwards.
    state.angular_velocity = vec3(0.0, 0.0, 1.0);
    let yawing = contacts(&params, &state, 0.0, &flat());
    assert!(near(yawing[2].speed_left, -1.15, 0.01) && near(yawing[2].speed_forward, -0.735, 0.01));
    // Rolling to the right about the centre of mass swings the contact points to the left.
    state.angular_velocity = vec3(1.0, 0.0, 0.0);
    let rolling = contacts(&params, &state, 0.0, &flat());
    assert!(near(rolling[2].speed_left, 0.46, 0.01) && near(rolling[3].speed_left, 0.46, 0.01));
    // Pitch moves the hubs, but turns no wheel.
    state.angular_velocity = vec3(0.0, 1.0, 0.0);
    let pitching = contacts(&params, &state, 0.0, &flat());
    assert!(near(pitching[2].speed_forward, height - 0.46, 0.01));
    // In bump, a wheel swings outwards about a raised roll centre.
    state.angular_velocity = ZERO;
    state.travel_speed = [1.0; 4];
    let bump = contacts(&params, &state, 0.0, &flat());
    let outwards = 2.0 * 0.09 / 1.47;
    assert!(near(bump[2].speed_left, outwards, 1e-4) && near(bump[3].speed_left, -outwards, 1e-4));
}

/// Position and velocity of the whole car's centre of mass.
fn centre_of_mass(params: &ChassisParams, state: &ChassisState) -> (Vec3, Vec3) {
    let mut position = state.position * params.sprung_mass;
    let mut momentum = state.velocity * params.sprung_mass;
    for wheel in 0..4 {
        let (mass, at, velocity) = wheel_motion(params, state, wheel);
        position += at * mass;
        momentum += velocity * mass;
    }
    (position * (1.0 / total_mass(params)), momentum * (1.0 / total_mass(params)))
}

fn wheel_motion(params: &ChassisParams, state: &ChassisState, wheel: usize) -> (f64, Vec3, Vec3) {
    let mass = if wheel < 2 { params.front.unsprung_mass } else { params.rear.unsprung_mass };
    let arm = state.orientation.rotate(hub(params, state, wheel));
    let slide = state.orientation.rotate(vec3(0.0, 0.0, state.travel_speed[wheel]));
    (mass, state.position + arm, state.velocity + state.angular_velocity.cross(arm) + slide)
}

/// The wheels' axles in the world, to their left.
fn axles(contacts: &[WheelContact; 4]) -> [Vec3; 4] {
    contacts.map(|contact| contact.left * contact.camber.cos() - contact.normal * contact.camber.sin())
}

/// Of the body and the wheels about the world's origin, without wheel spin.
fn angular_momentum(params: &ChassisParams, state: &ChassisState) -> Vec3 {
    let spin = state.orientation.inverse().rotate(state.angular_velocity);
    let own = vec3(params.inertia.x * spin.x, params.inertia.y * spin.y, params.inertia.z * spin.z);
    let mut total = state.orientation.rotate(own) + state.position.cross(state.velocity) * params.sprung_mass;
    for wheel in 0..4 {
        let (mass, at, velocity) = wheel_motion(params, state, wheel);
        total += at.cross(velocity) * mass;
    }
    total
}

/// Kinetic energy, and what gravity, springs, bars, stops and tyres store.
fn energy(params: &ChassisParams, state: &ChassisState, ground: &[Ground; 4]) -> f64 {
    let spin = state.orientation.inverse().rotate(state.angular_velocity);
    let inertia = params.inertia;
    let mut total = params.sprung_mass * (0.5 * state.velocity.dot(state.velocity) + GRAVITY * state.position.z)
        + 0.5 * (inertia.x * spin.x * spin.x + inertia.y * spin.y * spin.y + inertia.z * spin.z * spin.z);
    for wheel in 0..4 {
        let axle = if wheel < 2 { &params.front } else { &params.rear };
        let (mass, at, velocity) = wheel_motion(params, state, wheel);
        let travel = state.travel[wheel];
        let across = travel - state.travel[wheel ^ 1];
        let stop = (travel - axle.bump_travel).max(0.0) + (travel + axle.droop_travel).min(0.0);
        let squash = (axle.tyre_radius - (at - ground[wheel].point).dot(ground[wheel].normal)).max(0.0);
        total += mass * (0.5 * velocity.dot(velocity) + GRAVITY * at.z)
            + super::geometry::sprung_load(params, wheel) * travel
            + 0.5 * axle.spring * travel * travel
            // Each bar is seen from both of its ends.
            + 0.25 * axle.anti_roll * across * across
            + 0.5 * axle.stop_stiffness * stop * stop
            + 0.5 * axle.tyre_stiffness * squash * squash;
    }
    total
}

#[derive(Clone, Copy)]
struct Errors {
    momentum: f64,
    angular: f64,
    energy: f64,
}

/// Each wheel's angular momentum about its axle in the test below. At 160 kg m^2/s, the car would do 50 m/s.
const SPINS: [f64; 4] = [160.0, 150.0, 170.0, 140.0];

/// Runs for half a second on a slope with changing forces at every wheel, and compares the car's
/// momentum, angular momentum and energy with what the forces should have put in.
fn conservation_errors(params: &ChassisParams, start: ChassisState, scale: f64, dt: f64, steps: usize) -> Errors {
    let steering = 0.3;
    let ground = plane(vec3(0.1, -0.15, 1.0).normalized_or(ZERO));
    let mut state = start;
    let mut momentum = centre_of_mass(params, &state).1 * total_mass(params);
    let mut angular = angular_momentum(params, &state) + spin_momentum(&contacts(params, &state, steering, &ground));
    let mut work = energy(params, &state, &ground);
    for step in 0..steps {
        let time = step as f64 * dt;
        let now = contacts(params, &state, steering, &ground);
        let hubs = wheel_centres(params, &state);
        let weight = vec3(0.0, 0.0, -GRAVITY * total_mass(params));
        momentum += weight * dt;
        angular += centre_of_mass(params, &state).0.cross(weight) * dt;
        let mut forces = [FREE; 4];
        for wheel in 0..4 {
            let phase = 9.0 * time + wheel as f64;
            let force = WheelForce {
                forward: 1500.0 * scale * phase.sin(),
                left: 2000.0 * scale * (1.3 * phase).cos(),
                aligning: 80.0 * scale * phase.cos(),
                axle_torque: 600.0 * scale * (0.7 * phase).sin(),
                upright_torque: 400.0 * scale * (0.8 * phase).cos(),
                angular_momentum: SPINS[wheel],
            };
            forces[wheel] = force;
            let contact = now[wheel];
            let push = contact.forward * force.forward + contact.left * force.left + contact.normal * contact.load;
            let axis = axles(&now)[wheel];
            // The wheel's share. It leaves out what the load does by acting ahead of the contact point.
            let height = (hubs[wheel] - contact.point).dot(contact.normal) * contact.camber.cos();
            let to_spin = force.axle_torque - force.forward * height;
            momentum += push * dt;
            angular += (contact.point.cross(push) + contact.normal * force.aligning - axis * to_spin) * dt;
            work += dt
                * (force.forward * contact.speed_forward
                    + force.left * contact.speed_left
                    + force.aligning * contact.normal.dot(state.angular_velocity)
                    - force.axle_torque * axis.dot(state.angular_velocity)
                    // What holds the brake turns with the upright too.
                    - force.upright_torque * upright_turn_of(params, wheel) * state.travel_speed[wheel]);
        }
        advance(params, &mut state, &now, &forces, 1.0, dt);
    }
    Errors {
        momentum: (momentum - centre_of_mass(params, &state).1 * total_mass(params)).length(),
        angular: (angular - angular_momentum(params, &state) - spin_momentum(&contacts(params, &state, steering, &ground)))
            .length(),
        energy: (work - energy(params, &state, &ground)).abs(),
    }
}

fn spin_momentum(contacts: &[WheelContact; 4]) -> Vec3 {
    let axles = axles(contacts);
    axles[0] * SPINS[0] + axles[1] * SPINS[1] + axles[2] * SPINS[2] + axles[3] * SPINS[3]
}

/// Links with every slope there is. Toe is steady, since the model leaves out that it turns the axles.
fn with_links(params: ChassisParams) -> ChassisParams {
    let mut params = params;
    params.front.toe = table(&[(0.0, 0.002)]);
    params.rear.toe = table(&[(0.0, 0.003)]);
    (params.front.brake_slope, params.front.drive_slope) = (0.09, -0.06);
    (params.rear.brake_slope, params.rear.drive_slope) = (0.2, 0.05);
    params.ackermann = 0.5;
    params
}

fn moving_start(params: &ChassisParams) -> ChassisState {
    let mut state = initial(params);
    state.velocity = vec3(8.0, -2.0, 0.3);
    state.angular_velocity = vec3(0.5, -0.4, 0.9);
    state.travel = [0.01, -0.02, 0.0, 0.02];
    state.travel_speed = [0.2, 0.1, -0.3, 0.0];
    state
}

#[test]
fn forces_change_momentum_and_energy_by_what_they_put_in() {
    let params = with_links(without_losses());
    let start = moving_start(&params);
    let coarse = conservation_errors(&params, start, 1.0, 1e-3, 500);
    let fine = conservation_errors(&params, start, 1.0, 1e-4, 5000);
    let finest = conservation_errors(&params, start, 1.0, 1e-5, 50_000);
    // The car has about 8000 kg m/s, 2000 kg m^2/s and 40 kJ. What is left is the step's error, which
    // goes with the step.
    assert!(coarse.momentum < 20.0 && fine.momentum < 0.15 * coarse.momentum);
    assert!(coarse.angular < 20.0 && fine.angular < 0.15 * coarse.angular);
    assert!(coarse.energy < 20.0 && fine.energy < 2.0 && finest.energy < 0.15 * fine.energy);
}

#[test]
fn a_free_spinning_car_keeps_its_momentum_and_energy() {
    let params = with_links(without_losses());
    let mut start = initial(&params);
    start.position.z = 100.0;
    start.angular_velocity = vec3(1.5, -2.0, 3.0);
    let coarse = conservation_errors(&params, start, 0.0, 1e-3, 1000);
    let fine = conservation_errors(&params, start, 0.0, 1e-4, 10_000);
    let ground = plane(vec3(0.1, -0.15, 1.0).normalized_or(ZERO));
    let spin = (angular_momentum(&params, &start) + spin_momentum(&contacts(&params, &start, 0.3, &ground))).length();
    assert!(coarse.angular < 0.02 * spin && fine.angular < 0.15 * coarse.angular);
    assert!(coarse.energy < 0.02 * energy(&params, &start, &flat()) && fine.energy < 0.15 * coarse.energy);
    assert!(fine.momentum < 0.15 * coarse.momentum.max(1e-6));
}

#[test]
fn damping_only_takes_energy() {
    let params = without_air();
    let start = moving_start(&params);
    let mut state = start;
    let ground = flat();
    let mut before = energy(&params, &state, &ground);
    let first = before;
    for _ in 0..3000 {
        let now = contacts(&params, &state, 0.0, &ground);
        advance(&params, &mut state, &now, &[FREE; 4], 1.0, DT);
        let after = energy(&params, &state, &ground);
        assert!(after < before + 0.05);
        before = after;
    }
    assert!(before < first - 50.0);
}

#[test]
fn the_links_lift_the_body_on_the_loaded_side() {
    let params = sports_car();
    // Pushed inwards, the left wheel is pressed down and the body up.
    assert!(scrub_of(&params, 0) > 0.0 && scrub_of(&params, 1) < 0.0);
    let mut state = initial(&params);
    let now = contacts(&params, &state, 0.0, &flat());
    let inwards = WheelForce { left: -1000.0, ..FREE };
    advance(&params, &mut state, &now, &[inwards, FREE, FREE, FREE], 1.0, DT);
    assert!(state.velocity.z > 0.0 && state.travel_speed[0] < 0.0);
}

#[test]
fn validity_catches_bad_numbers() {
    let good = sports_car();
    assert!(good.is_valid());
    let mut cases = 0;
    for case in 0..18 {
        let mut bad = good.clone();
        match case {
            0 => bad.sprung_mass = f64::NAN,
            1 => bad.inertia.z = 5000.0,
            2 => bad.mass_height = -0.4,
            3 => bad.front.position = -1.2,
            4 => bad.rear.position = 1.2,
            5 => bad.front.track = 0.0,
            6 => bad.rear.unsprung_mass = 0.0,
            7 => bad.front.tyre_stiffness = f64::INFINITY,
            8 => bad.steering_arm = 0.0,
            9 => bad.rear.camber = table(&[(0.0, 2.0)]),
            // The wheel would shake itself apart at 1 ms.
            10 => bad.front.bump_damping = 50_000.0,
            11 => bad.drag = -1.0,
            12 => bad.front.brake_slope = 3.0,
            13 => bad.rear.drive_slope = f64::NAN,
            14 => bad.ackermann = 9.0,
            15 => bad.side_drag = -1.0,
            16 => bad.drag_height = -0.5,
            _ => bad.drag_height = f64::INFINITY,
        }
        assert!(!bad.is_valid(), "case {case}");
        cases += 1;
    }
    assert!(cases == 18);
}
