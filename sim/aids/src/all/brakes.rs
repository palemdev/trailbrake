//! ABS.
//!
//! From how a wheel's speed changes and what its brake does, the control unit knows what else turns the wheel: the road,
//! and at the back also the engine. A brake of just that torque holds the wheel's slip where it is, and a little less or
//! more brings it to the target. A wheel that stands far from it is let go altogether.

use super::reference::GroundSpeed;
use super::{LOOSE_SLIP, target, turning_share, AidsParams, AidsState, Build, Sensors};
use math::{clamp, divide_or};
use tb_types::Aids;

/// ABS stops below the first of these speeds in m/s, and begins above the second one. They are 7 and 10 km/h.
const SLOW: (f64, f64) = (1.944, 2.778);
/// How quickly a wheel is brought to its slip, in 1/s, and the share of that which the tyre can follow: its force comes
/// some 0.15 m after its slip.
const BRINGS: f64 = 40.0;
const TYRE_SHARE: f64 = 0.4;
const TYRE_LAG: f64 = 0.15;
/// Seconds over which the torque on a wheel is averaged.
const AVERAGED: f64 = 0.008;
/// The most by which a cap changes in 1/s.
const OPENS: f64 = 12.0;
const CLOSES: f64 = 40.0;

/// The drag in N per kg of the car, beyond the air's, from which on the ground counts as loose, and at which it does so
/// fully.
const LOOSE: (f64, f64) = (0.9, 1.9);
const LOOKS: f64 = 0.10;

/// How far apart the front brakes may be when they begin to differ, how quickly they may part in 1/s, and how much that
/// goes back for each rad/s by which they turn the car.
const BEGINS_APART: f64 = 0.03;
const FIRST_APART: f64 = 0.15;
const PARTS: f64 = 0.6;
const TURNS_BACK: f64 = 10.0;
/// By how much a car's nose runs wide of its front wheels, in s^2/m.
const BENDS_LESS: f64 = 0.0025;
/// The tail comes out when the car turns that much faster in rad/s than it is steered, and the rear brakes let go of it
/// over the next one, down to that share of their slip.
const LET_BE: f64 = 0.17;
const TAIL_OUT: f64 = 0.3;
const LEAST_TAIL: f64 = 0.2;

/// Finds what turns each wheel, and from it what the ground does: what slows the car and isn't the air or a tyre's grip
/// is ground that gives way.
pub(super) fn weigh(build: &Build, state: &mut AidsState, sensors: &Sensors, ground: &GroundSpeed, dt: f64) {
    let mut held = [0.0; 2];
    for wheel in 0..4 {
        let axle = wheel / 2;
        let gained = build.wheel_inertia * (sensors.wheel_spin[wheel] - state.wheel_spin[wheel]) / dt;
        let braked = build.brake_torque[axle] * sensors.brake.min(state.caps.brakes[wheel]);
        state.turning[wheel] += dt / AVERAGED * (gained + braked - state.turning[wheel]);
        held[axle] += state.turning[wheel] / build.radius[axle];
    }
    // A standing wheel's brake does less than it could.
    let stands = sensors.wheel_spin.iter().any(|spin| spin.abs() < 1.0);
    // Front wheels that are turned push to the car's side, and that a part of it backwards.
    let front_share = divide_or(-build.ahead[1], build.ahead[0] - build.ahead[1], 0.5);
    let aside = build.mass * front_share * state.push_left;
    let front = divide_or(held[0] + aside * ground.sin, ground.cos, held[0]);
    let rear = held[1] - state.drive_torque / build.radius[1];
    let speed = state.forward;
    // The accelerometer shows what pushes the car, and no slope is a part of that.
    let pushed = build.mass * (ground.gain + state.slope);
    let extra = -pushed - build.drag * speed * speed.abs() - front - rear;
    let loose = clamp((extra / build.mass - LOOSE.0) / (LOOSE.1 - LOOSE.0), 0.0, 1.0);
    if !stands && speed > 1.0 {
        state.looseness += dt / LOOKS * (loose - state.looseness);
    }
}

pub(super) fn advance(
    params: &AidsParams,
    build: &Build,
    state: &mut AidsState,
    settings: Aids,
    sensors: &Sensors,
    ground: &GroundSpeed,
    dt: f64,
) -> [f64; 4] {
    let speed = state.forward;
    let was_on = state.is_braking;
    state.is_braking =
        settings.has_abs && sensors.brake > 0.0 && speed > if was_on { SLOW.0 } else { SLOW.1 };
    let slip = target(&params.abs, turning_share(state));
    let slip = slip + state.looseness * (LOOSE_SLIP - slip).max(0.0);
    let bring = BRINGS.min(TYRE_SHARE * speed.abs() / TYRE_LAG);
    // How fast the front wheels alone would turn the car, in rad/s to the left.
    let steered = sensors.steering * build.steering_lock * speed / (build.ahead[0] - build.ahead[1] + BENDS_LESS * speed * speed);
    // The tail needs its tyres for itself when it comes out.
    let out = (sensors.yaw_rate - steered) * math::sign(sensors.yaw_rate) - LET_BE;
    let tail_slip = slip * clamp(1.0 - out / TAIL_OUT, LEAST_TAIL, 1.0);
    let mut caps = [1.0; 4];
    for wheel in 0..4 {
        let slip = if wheel < 2 { slip } else { tail_slip };
        let axle = wheel / 2;
        let most = build.brake_torque[axle];
        let spin = sensors.wheel_spin[wheel];
        let wanted = ground.wheels[wheel] * (1.0 - slip) / build.radius[axle];
        let follow = ground.gain * (1.0 - slip) / build.radius[axle];
        let torque = state.turning[wheel] - build.wheel_inertia * (follow + bring * (wanted - spin));
        caps[wheel] = clamp(torque / most, 0.0, 1.0);
    }
    let rear = caps[2].min(caps[3]);
    caps[2] = rear;
    caps[3] = rear;
    // The one on better ground pulls the car to its side.
    let further = if caps[0] > caps[1] { 0 } else { 1 };
    let (more, less) = (caps[further].min(sensors.brake), caps[1 - further].min(sensors.brake));
    if state.is_braking && more - less > BEGINS_APART {
        let way = if further == 0 { 1.0 } else { -1.0 };
        let turned = (sensors.yaw_rate * way - steered.abs()).max(0.0);
        state.apart = clamp(state.apart + dt * (PARTS - TURNS_BACK * turned), 0.0, 1.0);
        caps[further] = caps[further].min(less + state.apart);
    } else {
        state.apart = FIRST_APART;
    }
    if settings.has_abs && state.probing > 0.0 {
        return [1.0, 1.0, 0.0, 0.0];
    }
    if !state.is_braking {
        return [1.0; 4];
    }
    for wheel in 0..4 {
        let before = state.caps.brakes[wheel].min(sensors.brake);
        let cap = clamp(caps[wheel], before - CLOSES * dt, before + OPENS * dt);
        // A foot that lets up and comes down again finds the brake as open as at first.
        caps[wheel] = if cap < sensors.brake { cap } else { 1.0 };
    }
    caps
}
