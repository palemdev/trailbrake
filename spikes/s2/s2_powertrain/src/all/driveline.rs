//! Clutch, gearbox, differential, brakes and the speeds that they leave the engine and wheels at.

use super::friction::{self, Hold, Joint, JOINTS, PARTS};
use super::{gearbox, PowertrainOutput, PowertrainParams, PowertrainState};
use s2_math::clamp;

/// Places in the arrays of joints.
const CLUTCH: usize = 0;
const DIFFERENTIAL: usize = 1;
const LOSS: usize = 2;
const LEFT_BRAKE: usize = 3;
const RIGHT_BRAKE: usize = 4;

/// The limits of the differential and of the losses follow from the clutch torque, which depends
/// on them only weakly. The first pass takes it to be the engine's, and the second takes what the
/// first one found.
const PASSES: usize = 2;

/// What acts during one step.
pub(super) struct Turning {
    pub(super) engine_torque: f64,
    pub(super) clutch_limit: f64,
    pub(super) brake: f64,
    pub(super) dt: f64,
}

/// The rear axle's joints when the clutch puts `cage_torque` on the differential's cage. The cage
/// turns at the mean of the wheels' speeds, and half of any torque on it goes to each wheel.
fn joints(params: &PowertrainParams, turning: &Turning, ratio: f64, cage_torque: f64) -> [Joint; JOINTS] {
    let input = cage_torque.abs();
    let locking = params.differential_preload + params.differential_ramp * input;
    let loss = (1.0 - params.efficiency) * input;
    let brake = 0.5 * turning.brake * params.brake_torque * (1.0 - params.brake_bias);
    [
        Joint { arms: [-1.0, 0.5 * ratio, 0.5 * ratio], limit: turning.clutch_limit },
        Joint { arms: [0.0, 0.5, -0.5], limit: locking },
        Joint { arms: [0.0, 0.5, 0.5], limit: loss },
        Joint { arms: [0.0, 1.0, 0.0], limit: brake },
        Joint { arms: [0.0, 0.0, 1.0], limit: brake },
    ]
}

/// The torque that all joints but the brakes put on the rear wheel in place `part`.
fn drive_torque(joints: &[Joint; JOINTS], torques: &[f64; JOINTS], part: usize) -> f64 {
    let mut sum = 0.0;
    for i in [CLUTCH, DIFFERENTIAL, LOSS] {
        sum += joints[i].arms[part] * torques[i];
    }
    sum
}

/// Engine and rear axle. Returns the torques of the joints with the brakes' last, and those of the
/// two driveshafts.
fn advance_rear(
    params: &PowertrainParams,
    state: &mut PowertrainState,
    turning: &Turning,
    ground: &[f64; 4],
) -> ([f64; JOINTS], [f64; 2]) {
    let dt = turning.dt;
    let ratio = gearbox::ratio(params, state.gear);
    let inertias = [params.engine_inertia, params.wheel_inertia, params.wheel_inertia];
    let mut speeds = [
        state.engine_speed + dt * turning.engine_torque / inertias[0],
        state.wheel_spin[2] + dt * ground[2] / inertias[1],
        state.wheel_spin[3] + dt * ground[3] / inertias[2],
    ];
    let mut holds = [Hold::Sticks; JOINTS];
    let mut torques = [0.0; JOINTS];
    torques[CLUTCH] = clamp(turning.engine_torque, -turning.clutch_limit, turning.clutch_limit);
    let mut parts = joints(params, turning, ratio, torques[CLUTCH] * ratio);
    for pass in 0..PASSES {
        if pass > 0 {
            parts = joints(params, turning, ratio, torques[CLUTCH] * ratio);
        }
        let impulses = friction::solve(&parts, &speeds, &inertias, &mut holds, dt);
        for i in 0..JOINTS {
            torques[i] = impulses[i] / dt;
        }
    }
    for part in 0..PARTS {
        for i in 0..JOINTS {
            speeds[part] += dt * parts[i].arms[part] * torques[i] / inertias[part];
        }
    }
    state.engine_speed = speeds[0];
    state.wheel_spin[2] = speeds[1];
    state.wheel_spin[3] = speeds[2];
    (torques, [drive_torque(&parts, &torques, 1), drive_torque(&parts, &torques, 2)])
}

/// One undriven wheel. Returns the brake's torque, which stops it but never turns it back.
fn advance_front(params: &PowertrainParams, spin: &mut f64, turning: &Turning, ground: f64) -> f64 {
    let limit = 0.5 * turning.brake * params.brake_torque * params.brake_bias;
    let free = *spin + turning.dt * ground / params.wheel_inertia;
    let stopping = -free * params.wheel_inertia / turning.dt;
    if stopping.abs() <= limit {
        *spin = 0.0;
        return stopping;
    }
    let torque = clamp(stopping, -limit, limit);
    *spin = free + turning.dt * torque / params.wheel_inertia;
    torque
}

pub(super) fn advance(
    params: &PowertrainParams,
    state: &mut PowertrainState,
    turning: &Turning,
    ground: &[f64; 4],
) -> PowertrainOutput {
    let front_left = advance_front(params, &mut state.wheel_spin[0], turning, ground[0]);
    let front_right = advance_front(params, &mut state.wheel_spin[1], turning, ground[1]);
    let (torques, shafts) = advance_rear(params, state, turning, ground);
    PowertrainOutput {
        brake_torque: [front_left, front_right, torques[LEFT_BRAKE], torques[RIGHT_BRAKE]],
        drive_torque: [0.0, 0.0, shafts[0], shafts[1]],
        clutch_torque: torques[CLUTCH],
    }
}
