//! Anti-dive, anti-squat and the spinning wheels.

use super::*;

/// With slopes at both ends, and without air. Camber and scrub would add small terms to the closed forms.
fn slanted() -> ChassisParams {
    let mut params = without_air();
    for axle in [&mut params.front, &mut params.rear] {
        axle.camber = table(&[(0.0, 0.0)]);
        axle.toe = table(&[(0.0, 0.0)]);
        axle.roll_centre = 0.0;
    }
    (params.front.brake_slope, params.front.drive_slope) = (0.10, -0.05);
    (params.rear.brake_slope, params.rear.drive_slope) = (0.20, 0.06);
    params
}

fn without_slopes() -> ChassisParams {
    let mut params = slanted();
    for axle in [&mut params.front, &mut params.rear] {
        (axle.brake_slope, axle.drive_slope) = (0.0, 0.0);
    }
    params
}

/// Runs until it is steady, and gives how much more a front and a rear strut push than at rest, and the loads. The body
/// pitches, and its struts with it. What they carry of the push by that alone is left out.
fn struts(params: &ChassisParams, front: f64, rear: f64, by_upright: bool) -> ([f64; 2], [f64; 2]) {
    let mut state = initial(params);
    state.velocity.x = 50.0;
    let rest = strut_forces(params, &state);
    let start = contacts(params, &state, 0.0, &flat());
    let mut now = start;
    for _ in 0..4000 {
        let mut forces = [FREE; 4];
        for wheel in 0..4 {
            let forward = if wheel < 2 { front } else { rear };
            let torque = forward * wheel_centres(params, &state)[wheel].z;
            let upright_torque = if by_upright { torque } else { 0.0 };
            forces[wheel] = WheelForce { forward, axle_torque: torque, upright_torque, ..FREE };
        }
        advance(params, &mut state, &now, &forces, 1.0, DT);
        now = contacts(params, &state, 0.0, &flat());
    }
    let mut pushed = strut_forces(params, &state);
    let down = -state.orientation.rotate(vec3(1.0, 0.0, 0.0)).z;
    let gained = 2.0 * (front + rear) / 1000.0;
    pushed[0] -= (front - params.front.unsprung_mass * gained) * down;
    pushed[2] -= (rear - params.rear.unsprung_mass * gained) * down;
    ([pushed[0] - rest[0], pushed[2] - rest[2]], [now[0].load - start[0].load, now[2].load - start[2].load])
}

/// Of the load that moves onto a wheel, the links carry the slope times the push at the ground, and the strut the rest.
/// Which slope it is depends on who holds the torque.
#[test]
fn links_carry_their_share_of_the_load_that_moves() {
    let slanted = slanted();
    // Outboard brakes: the contact points' slopes, inwards and up at both ends.
    let (pushed, moved) = struts(&slanted, -1400.0, -600.0, true);
    assert!(moved[0] > 300.0 && moved[1] < -300.0);
    assert!(near(pushed[0], moved[0] - 0.10 * 1400.0, 4.0), "{pushed:?} {moved:?}");
    assert!(near(pushed[1], moved[1] + 0.20 * 600.0, 4.0), "{pushed:?} {moved:?}");
    // Brakes on the body, or drive through shafts: the centres' slopes.
    let (pushed, moved) = struts(&slanted, -1400.0, -600.0, false);
    assert!(near(pushed[0], moved[0] + 0.05 * 1400.0, 4.0), "{pushed:?} {moved:?}");
    assert!(near(pushed[1], moved[1] + 0.06 * 600.0, 4.0), "{pushed:?} {moved:?}");
    let (pushed, moved) = struts(&slanted, 0.0, 1500.0, false);
    assert!(moved[1] > 200.0 && near(pushed[1], moved[1] - 0.06 * 1500.0, 4.0), "{pushed:?} {moved:?}");
    // A motor in the hub.
    let (pushed, moved) = struts(&slanted, 0.0, 1500.0, true);
    assert!(near(pushed[1], moved[1] - 0.20 * 1500.0, 4.0), "{pushed:?} {moved:?}");
}

/// 100% of anti-dive needs a slope of the axle's load transfer by its push. The axle then stays where it is.
#[test]
fn full_anti_dive_and_anti_squat_keep_the_suspension_still() {
    let mut params = without_slopes();
    let (_, moved) = struts(&params, -1400.0, -600.0, true);
    params.front.brake_slope = moved[0] / 1400.0;
    params.rear.brake_slope = -moved[1] / 600.0;
    let (pushed, still) = struts(&params, -1400.0, -600.0, true);
    assert!(pushed[0].abs() < 6.0 && pushed[1].abs() < 6.0, "{pushed:?}");
    // It changes how the load gets there, and hardly how much.
    assert!(near(still[0], moved[0], 0.02 * moved[0]));
    // By the usual formula: the front's share of the brakes, times the slope, times wheelbase over height.
    let percent = 0.7 * params.front.brake_slope * 2.4 / (0.864 * 0.46 + 0.136 * 0.297);
    assert!(near(percent, 1.0, 0.04), "{percent}");

    let mut params = without_slopes();
    let (_, moved) = struts(&params, 0.0, 1500.0, false);
    params.rear.drive_slope = moved[1] / 1500.0;
    let (pushed, _) = struts(&params, 0.0, 1500.0, false);
    assert!(pushed[1].abs() < 6.0, "{pushed:?}");
}

/// Four wheels of 160 kg m^2/s that yaw to the left at 0.5 rad/s push the body over to the right with 320 N m.
#[test]
fn spinning_wheels_lean_the_body_out_of_a_turn() {
    let params = without_slopes();
    let after = |angular_momentum: f64| {
        let mut state = initial(&params);
        state.angular_velocity.z = 0.5;
        let now = contacts(&params, &state, 0.0, &flat()).map(|contact| WheelContact { load: 0.0, ..contact });
        advance(&params, &mut state, &now, &[WheelForce { angular_momentum, ..FREE }; 4], 1.0, DT);
        state.angular_velocity
    };
    let gained = (after(160.0) - after(0.0)) * (1.0 / DT);
    // The wheels hang 0.163 m below the body's centre and share its roll: 290 + 0.864 * 136 * 0.163^2.
    assert!(near(gained.x, 320.0 / 293.1, 0.01), "{gained:?}");
    assert!(gained.y.abs() < 1e-3 && gained.z.abs() < 0.01);
}
