//! Clutch, gearbox, differential, brakes and the speeds that they leave the engine and wheels at.

use super::friction::{self, Hold, Joint, JOINTS, PARTS};
use super::{gearbox, PowertrainOutput, PowertrainParams, PowertrainState};
use math::clamp;

/// Places in the arrays of joints.
const CLUTCH: usize = 0;
const DIFFERENTIAL: usize = 1;
const LOSS: usize = 2;
const LEFT_WHEEL: usize = 3;
const RIGHT_WHEEL: usize = 4;

/// The limits of the differential and of the losses follow from the clutch torque, which depends
/// on them only weakly. The first pass takes it to be the engine's, and each later one takes what the
/// one before found. That leaves less than a tenth of the error every time. Two passes are enough for
/// wheels that push the car. Four bring the limits within 1% even when both rear wheels are in the air.
const PASSES: usize = 4;
/// No further pass follows if the clutch torque changed by less than this share of its capacity.
const CLOSE_ENOUGH: f64 = 0.001;

/// What acts during one step.
pub(super) struct Turning {
    pub(super) engine_torque: f64,
    pub(super) clutch_limit: f64,
    pub(super) brake: [f64; 4],
    pub(super) ground_torque: [f64; 4],
    pub(super) rolling_limit: [f64; 4],
    pub(super) dt: f64,
}

impl Turning {
    /// The greatest torque of one brake on an axle that gets this share of all.
    fn brake_limit(&self, params: &PowertrainParams, share: f64, wheel: usize) -> f64 {
        0.5 * self.brake[wheel] * params.brake_torque * share
    }

    /// The greatest torque of the brake and of rolling resistance together. Both work against the
    /// wheel's spin, so to the wheel they are one joint.
    fn wheel_limit(&self, brake_limit: f64, wheel: usize) -> f64 {
        let rolling = self.rolling_limit[wheel];
        if rolling < 0.0 { brake_limit } else { brake_limit + rolling }
    }
}

/// The brake's part of what holds a wheel. The brake comes first, and rolling resistance gives what
/// is left, so a wheel that the brake can lock doesn't lean on the ground.
fn brake_part(torque: f64, brake_limit: f64) -> f64 {
    clamp(torque, -brake_limit, brake_limit)
}

/// The rear axle's joints when the clutch puts `cage_torque` on the differential's cage. The cage
/// turns at the mean of the wheels' speeds, and half of any torque on it goes to each wheel.
fn joints(params: &PowertrainParams, turning: &Turning, ratio: f64, cage_torque: f64) -> [Joint; JOINTS] {
    let input = cage_torque.abs();
    let ramp = if cage_torque < 0.0 { params.differential_coast_ramp } else { params.differential_ramp };
    let locking = params.differential_preload + ramp * input;
    let loss = (1.0 - params.efficiency) * input;
    let share = 1.0 - params.brake_bias;
    let (left, right) = (turning.brake_limit(params, share, 2), turning.brake_limit(params, share, 3));
    [
        Joint { arms: [-1.0, 0.5 * ratio, 0.5 * ratio], limit: turning.clutch_limit },
        Joint { arms: [0.0, 0.5, -0.5], limit: locking },
        Joint { arms: [0.0, 0.5, 0.5], limit: loss },
        Joint { arms: [0.0, 1.0, 0.0], limit: turning.wheel_limit(left, 2) },
        Joint { arms: [0.0, 0.0, 1.0], limit: turning.wheel_limit(right, 3) },
    ]
}

/// The torque that the joints of the driveline put on the rear wheel in place `part`.
fn drive_torque(joints: &[Joint; JOINTS], torques: &[f64; JOINTS], part: usize) -> f64 {
    let mut sum = 0.0;
    for i in [CLUTCH, DIFFERENTIAL, LOSS] {
        sum += joints[i].arms[part] * torques[i];
    }
    sum
}

/// Engine and rear axle. Returns the torques of the joints, and those of the two driveshafts.
fn advance_rear(
    params: &PowertrainParams,
    state: &mut PowertrainState,
    turning: &Turning,
) -> ([f64; JOINTS], [f64; 2]) {
    let dt = turning.dt;
    let ratio = gearbox::ratio(params, state.gear);
    let inertias = [params.engine_inertia, params.wheel_inertia, params.wheel_inertia];
    let mut speeds = [
        state.engine_speed + dt * turning.engine_torque / inertias[0],
        state.wheel_spin[2] + dt * turning.ground_torque[2] / inertias[1],
        state.wheel_spin[3] + dt * turning.ground_torque[3] / inertias[2],
    ];
    let mut holds = [Hold::Sticks; JOINTS];
    let mut torques = [0.0; JOINTS];
    let mut assumed = clamp(turning.engine_torque, -turning.clutch_limit, turning.clutch_limit);
    let mut parts = joints(params, turning, ratio, assumed * ratio);
    for pass in 0..PASSES {
        if pass > 0 {
            // Near enough, the limits won't change.
            if (torques[CLUTCH] - assumed).abs() < CLOSE_ENOUGH * params.clutch_capacity {
                break;
            }
            assumed = torques[CLUTCH];
            parts = joints(params, turning, ratio, assumed * ratio);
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

/// One undriven wheel. Returns the brake's torque. Friction stops the wheel but never turns it back.
fn advance_front(params: &PowertrainParams, spin: &mut f64, turning: &Turning, wheel: usize) -> f64 {
    let brake = turning.brake_limit(params, params.brake_bias, wheel);
    let limit = turning.wheel_limit(brake, wheel);
    let free = *spin + turning.dt * turning.ground_torque[wheel] / params.wheel_inertia;
    let stopping = -free * params.wheel_inertia / turning.dt;
    if stopping.abs() <= limit {
        *spin = 0.0;
        return brake_part(stopping, brake);
    }
    let torque = clamp(stopping, -limit, limit);
    *spin = free + turning.dt * torque / params.wheel_inertia;
    brake_part(torque, brake)
}

pub(super) fn advance(
    params: &PowertrainParams,
    state: &mut PowertrainState,
    turning: &Turning,
) -> PowertrainOutput {
    let front_left = advance_front(params, &mut state.wheel_spin[0], turning, 0);
    let front_right = advance_front(params, &mut state.wheel_spin[1], turning, 1);
    let (torques, shafts) = advance_rear(params, state, turning);
    let share = 1.0 - params.brake_bias;
    PowertrainOutput {
        brake_torque: [
            front_left,
            front_right,
            brake_part(torques[LEFT_WHEEL], turning.brake_limit(params, share, 2)),
            brake_part(torques[RIGHT_WHEEL], turning.brake_limit(params, share, 3)),
        ],
        drive_torque: [0.0, 0.0, shafts[0], shafts[1]],
        clutch_torque: torques[CLUTCH],
        engine_torque: turning.engine_torque,
    }
}
