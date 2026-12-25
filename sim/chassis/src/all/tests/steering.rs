//! Which way the front wheels go, and what the rack feels.

use super::*;

#[test]
fn rack_force_centres_the_wheels() {
    let params = sports_car();
    let mut state = initial(&params);
    let now = contacts(&params, &state, 0.0, &flat());
    // In a left turn the ground pushes the front wheels to the left, and aligning turns them right.
    let turn = WheelForce { left: 2000.0, aligning: -50.0, ..FREE };
    let rack = advance(&params, &mut state, &now, &[turn, turn, FREE, FREE], 1.0, DT);
    assert!(near(rack, -2.0 * (50.0 + 0.02 * 2000.0) / 0.13, 1e-9));
    let right = mirrored_force(turn);
    assert!(near(advance(&params, &mut state, &now, &[right, right, FREE, FREE], 1.0, DT), -rack, 1e-9));
    assert!(advance(&params, &mut state, &now, &[FREE, FREE, turn, turn], 1.0, DT) == 0.0);
}

/// The spinning wheels don't want to lean. Rolling to the right pushes them to the right too.
#[test]
fn spinning_wheels_kick_back_as_they_lean() {
    let mut params = sports_car();
    params.front.camber = table(&[(0.0, 0.0)]);
    let mut state = initial(&params);
    let now = contacts(&params, &state, 0.0, &flat());
    let spinning = WheelForce { angular_momentum: 150.0, ..FREE };
    assert!(advance(&params, &mut state, &now, &[spinning; 4], 1.0, DT) == 0.0);
    state.angular_velocity = vec3(0.2, 0.0, 0.0);
    let rack = advance(&params, &mut state, &now, &[spinning; 4], 1.0, DT);
    assert!(near(rack, -2.0 * 0.2 * 150.0 / 0.13, 1.0), "{rack}");
    // So does a wheel whose top leans to the right as it rises by 1 m/s.
    params.front.camber = table(&[(-0.07, 0.028), (0.07, -0.028)]);
    let mut state = initial(&params);
    state.travel_speed[0] = 1.0;
    let rack = advance(&params, &mut state, &now, &[spinning; 4], 1.0, DT);
    assert!(near(rack, -0.4 * 150.0 / 0.13, 1.0), "{rack}");
}

/// The cotangent of each front wheel's angle to the left, without toe.
fn cotangents(params: &ChassisParams, steering: f64) -> (f64, f64) {
    let poses = wheel_poses(params, &initial(params), steering);
    (1.0 / poses[0].steer.tan(), 1.0 / poses[1].steer.tan())
}

#[test]
fn the_inner_wheel_turns_further() {
    let mut params = sports_car();
    let (left, right) = cotangents(&params, 0.7);
    assert!(left == right && near(1.0 / left, (0.7f64 * 0.55).tan(), 1e-12));
    // With all of it, both axles point at one place on the rear axle's line.
    params.ackermann = 1.0;
    for steering in [-1.0, -0.3, 0.1, 1.0] {
        let (left, right) = cotangents(&params, steering);
        assert!(near(right - left, 1.46 / 2.4, 1e-9) && near(0.5 * (left + right), 1.0 / (steering * 0.55).tan(), 1e-9));
    }
    // An MX-5 of 2008 turns its wheels by 38.7 and 32.9 degrees, on 2.33 by 1.49 m.
    params.ackermann = 0.465;
    params.front.track = 1.49;
    params.rear.position = params.front.position - 2.33;
    params.steering_lock = 35.58f64.to_radians();
    let poses = wheel_poses(&params, &initial(&params), 1.0);
    assert!(near(poses[0].steer.to_degrees(), 38.7, 0.05) && near(poses[1].steer.to_degrees(), 32.9, 0.05));
}

/// The steering axis leans back, so both wheels lean into the turn.
#[test]
fn caster_leans_the_wheels_into_the_turn() {
    let mut params = sports_car();
    params.front.camber = table(&[(0.0, 0.0)]);
    let caster = params.steering_trail / params.front.tyre_radius;
    let back = vec3(-caster.sin(), 0.0, caster.cos());
    for steering in [-1.0, 0.2, 1.0] {
        let turned = Quat::about(back, steering * 0.55).rotate(vec3(0.0, 1.0, 0.0));
        let poses = wheel_poses(&params, &initial(&params), steering);
        assert!(near(poses[0].lean, -turned.z.asin(), 1e-4) && poses[0].lean == poses[1].lean);
        assert!(poses[0].lean * steering > 0.0);
    }
}

/// Toe-out in bump turns a wheel that rises away from the car's middle, so rolling out of a turn steers out of it.
#[test]
fn a_bump_steers_by_the_toe() {
    let params = sports_car();
    let mut state = initial(&params);
    state.travel = [-0.07, 0.07, 0.0, 0.0];
    let poses = wheel_poses(&params, &state, 0.0);
    assert!(near(poses[0].steer, -0.001, 1e-9) && near(poses[1].steer, -0.002, 1e-9));
}
