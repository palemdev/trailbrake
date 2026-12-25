//! Drag, side force and downforce.

use super::*;

/// The change of speed and of turning in one step, in m/s^2 and rad/s^2, by the air alone. The body falls freely with
/// its wheels at rest, so nothing else turns it.
fn air_at(params: &ChassisParams, velocity: Vec3) -> (Vec3, Vec3) {
    let after = |params: &ChassisParams| {
        let mut state = initial(params);
        let now = contacts(params, &state, 0.0, &flat()).map(|contact| WheelContact { load: 0.0, ..contact });
        state.velocity = velocity;
        advance(params, &mut state, &now, &[FREE; 4], 1.0, DT);
        state
    };
    let mut calm = params.clone();
    (calm.drag, calm.side_drag, calm.downforce_front, calm.downforce_rear) = (0.0, 0.0, 0.0, 0.0);
    let (with, without) = (after(params), after(&calm));
    ((with.velocity - without.velocity) * (1.0 / DT), (with.angular_velocity - without.angular_velocity) * (1.0 / DT))
}

#[test]
fn drag_acts_against_the_motion_whichever_way_it_goes() {
    let mut params = sports_car();
    (params.downforce_front, params.downforce_rear) = (0.0, 0.0);
    // At the body's centre it doesn't turn the body, but for the wheels that hang below.
    params.drag_height = params.mass_height;
    let (ahead, _) = air_at(&params, vec3(50.0, 0.0, 0.0));
    let (back, _) = air_at(&params, vec3(-50.0, 0.0, 0.0));
    // 0.38 * 50^2 = 950 N, and 1.8 * 50^2 = 4500 N on the flank. The whole car is 1000 kg.
    assert!(near(ahead.x, -0.95, 0.02) && near(back.x, -ahead.x, 1e-9));
    let (across, _) = air_at(&params, vec3(0.0, 50.0, 0.0));
    assert!(near(across.y, -4.5, 0.15) && across.x.abs() < 1e-9);
    // At a small angle there is a side force of 1.8 * 50 * 5 N, which is 0.029 per degree on 1.77 m^2.
    let (sliding, _) = air_at(&params, vec3(50.0, 5.0, 0.0));
    assert!(near(sliding.y, -0.4523, 0.02));
}

#[test]
fn drag_above_the_centre_lifts_the_nose() {
    let mut params = sports_car();
    (params.downforce_front, params.downforce_rear) = (0.0, 0.0);
    let turning = |height: f64| {
        let mut params = params.clone();
        params.drag_height = height;
        air_at(&params, vec3(50.0, 0.0, 0.0)).1.y
    };
    // 950 N on 0.1 m, about the body with its wheels: 1050 kg m^2 and 136 kg on 0.163 m, less 136 / 1000 of that.
    assert!(near(turning(0.56) - turning(0.46), -95.0 / 1053.1, 1e-4));
}

#[test]
fn downforce_loads_each_axle_by_its_own() {
    let mut params = sports_car();
    params.drag = 0.0;
    let mut steady = initial(&params);
    for _ in 0..3000 {
        steady.velocity.x = 50.0;
        let now = contacts(&params, &steady, 0.0, &flat());
        advance(&params, &mut steady, &now, &[FREE; 4], 1.0, DT);
    }
    let end = contacts(&params, &steady, 0.0, &flat());
    // 0.08 * 50^2 and 0.15 * 50^2.
    assert!(near(end[0].load + end[1].load, 2.0 * 2344.59 + 200.0, 2.0));
    assert!(near(end[2].load + end[3].load, 2.0 * 2560.41 + 375.0, 2.0));
}

#[test]
fn only_forwards_does_the_shape_press_down() {
    let params = sports_car();
    let (ahead, _) = air_at(&params, vec3(50.0, 0.0, 0.0));
    // The body alone slides down on its springs: 575 N on 864 kg.
    assert!(near(ahead.z, -575.0 / 864.0, 1e-3));
    for velocity in [vec3(-50.0, 0.0, 0.0), vec3(0.0, 50.0, 0.0)] {
        assert!(air_at(&params, velocity).0.z.abs() < 1e-6);
    }
}
