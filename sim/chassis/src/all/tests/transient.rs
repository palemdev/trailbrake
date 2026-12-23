//! A drive with everything in it at once, against a second model that shares no code with this one.
//!
//! `sim/chassis/reference/transient.py` is that model. It prints the table below, which half its step changes by
//! less than 0.000001, and says what the car does.

use super::*;
use math::smooth_step;

/// Seconds, and then position, velocity, angular velocity and travel.
const REFERENCE: [(f64, [f64; 13]); 5] = [
    (0.25, [6.2422552, -0.0103701, 0.4582547, 24.9319502, 0.1731305, -0.0024451, 0.1467837, -0.0029241, 0.1669530, -0.0035339, 0.0057181, -0.0032510, 0.0069496]),
    (0.5, [12.4556354, 0.1719559, 0.4798276, 24.7337119, 1.4414424, 0.1619262, 0.0792847, 0.1255658, 0.2469499, -0.0229519, 0.0069704, -0.0080508, 0.0426305]),
    (0.75, [18.5684649, 0.7477415, 0.4813301, 24.0562198, 3.5001435, 0.0510953, 0.2325148, -0.0443581, 0.5158361, -0.0278720, 0.0375503, -0.0405409, 0.0271941]),
    (1.0, [24.4481778, 1.9643712, 0.5325968, 22.9555298, 6.1146302, 0.2177252, -0.0463598, -0.0150171, 0.4885875, -0.0423361, 0.0225460, -0.0496130, 0.0176364]),
    (1.5, [35.1736792, 6.2634451, 0.6620202, 19.7314760, 10.9774797, 0.3246054, -0.0019473, -0.0171264, 0.4892911, -0.0451373, 0.0253414, -0.0546951, 0.0179395]),
];

/// The road's height, which is 3% more per metre to the left, with a bump of 4 cm from 10 to 14 m.
fn ground_below(centre: Vec3) -> Ground {
    let (mut height, mut slope) = (0.03 * centre.y, 0.0);
    if centre.x > 10.0 && centre.x < 14.0 {
        let phase = std::f64::consts::FRAC_PI_2 * (centre.x - 10.0);
        height += 0.02 * (1.0 - phase.cos());
        slope = 0.02 * std::f64::consts::FRAC_PI_2 * phase.sin();
    }
    let normal = vec3(-slope, -0.03, 1.0).normalized_or(ZERO);
    Ground { point: vec3(centre.x, centre.y, height), normal, surface: Surface::ASPHALT }
}

/// The greatest difference from the reference, of places and travel in m, and of speeds.
fn errors(dt: f64) -> (f64, f64) {
    let params = with_links(sports_car());
    let mut state = initial(&params);
    state.orientation = Quat::about(vec3(1.0, 0.0, 0.0), 0.03f64.atan());
    state.position = state.orientation.rotate(state.position);
    state.velocity.x = 25.0;
    let (mut places, mut speeds) = (0.0f64, 0.0f64);
    let mut step = 0;
    for (end, expected) in REFERENCE {
        while (step as f64 + 0.5) * dt < end {
            let time = step as f64 * dt;
            let steering = 0.05 * smooth_step(0.1, 0.25, time) / params.steering_lock;
            let push = smooth_step(0.4, 0.6, time);
            let now = contacts(&params, &state, steering, &wheel_centres(&params, &state).map(ground_below));
            let mut forces = [FREE; 4];
            for wheel in 0..4 {
                let forward = if wheel < 2 { -900.0 } else { 400.0 } * push;
                let left = -14.0 * now[wheel].load * now[wheel].speed_left / now[wheel].speed_forward;
                forces[wheel] = WheelForce {
                    forward,
                    left,
                    aligning: -0.02 * left,
                    axle_torque: 0.3 * forward,
                    upright_torque: if wheel < 2 { 0.3 * forward } else { 0.0 },
                    angular_momentum: 25.0 / 0.3,
                };
            }
            advance(&params, &mut state, &now, &forces, dt);
            step += 1;
        }
        let ChassisState { position: p, velocity: v, angular_velocity: w, travel: t, .. } = state;
        let found = [p.x, p.y, p.z, v.x, v.y, v.z, w.x, w.y, w.z, t[0], t[1], t[2], t[3]];
        for i in 0..13 {
            let error = (found[i] - expected[i]).abs();
            if i < 3 || i > 8 { places = places.max(error) } else { speeds = speeds.max(error) }
        }
    }
    (places, speeds)
}

/// The car drives 35 m and turns by 40 degrees. What is left goes with the step, so it is the step's error.
#[test]
fn a_transient_agrees_with_a_second_model() {
    let (places, speeds) = errors(DT);
    assert!(places < 0.01 && speeds < 0.007);
    let (finer_places, finer_speeds) = errors(0.1 * DT);
    assert!(finer_places < 0.11 * places && finer_speeds < 0.11 * speeds);
    let (finest_places, finest_speeds) = errors(0.01 * DT);
    assert!(finest_places < 1e-4 && finest_speeds < 7e-5);
}
