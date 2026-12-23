//! How fast the car goes over the ground.
//!
//! Between two looks at the wheels the accelerometer carries the speed on. A braked wheel never turns faster than the
//! road, so the fastest one can only pull the speed up at once. Down, the speed follows the wheels no faster than the
//! accelerometer says, or four wheels that lock together would take it with them.

use super::{AidsState, Build, Sensors};
use math::{clamp, divide_or};

/// In m/s^2. A wall pushes harder, but wheels don't.
const MOST_PUSH: f64 = 15.0;
/// The body dives when it brakes, so that its accelerometer shows some of gravity too.
const DIVE: f64 = 0.98;
/// How quickly the speed and the slope follow the wheels, in 1/s and 1/s^2.
const FOLLOWS: f64 = 20.0;
const LEARNS: f64 = 40.0;
/// In m/s^2, about 14 degrees.
const MOST_SLOPE: f64 = 2.5;
/// How much faster than the accelerometer says the speed may go to that of the wheels, in m/s^2: up, down with free
/// wheels, down with braked wheels that nearly roll, and down with others.
const UP: f64 = 15.0;
const DOWN_FREE: f64 = 20.0;
const DOWN_BRAKED: f64 = 1.0;
const DOWN_SLIPPING: f64 = 0.1;
/// Of the car's speed.
const NEARLY_ROLLS: f64 = 0.05;
/// A car that shows less than this in m/s^2 while all wheels stand, stands too.
const STANDS: f64 = 2.0;
/// So does one that was last seen to go slower than this in m/s, or a steep slope would seem to push it on and on.
const CREEPS: f64 = 0.3;
/// A wheel whose brake has been open for so long in s turns as fast as the road again.
const SPINS_UP: f64 = 0.2;
const LEAST_BLIND: f64 = 0.5;
/// Wheels that stand while the car slows down harder than this in m/s^2, and by so much in m/s, are locked. ABS lets go
/// below less than that, so the control unit has lost the speed. It opens the rear brakes for so long in s.
const SLIDES: f64 = 2.5;
const NOTICES: f64 = 2.6;
const PROBES: f64 = 0.4;
/// That long at least, and until they hardly gain speed any more, in m/s^2.
const PROBES_LEAST: f64 = 0.05;
const UP_TO_SPEED: f64 = 5.0;
const FORGETS: f64 = 1.0;

/// What passes below the car, as far as the control unit knows.
pub(super) struct GroundSpeed {
    /// Along each wheel in m/s.
    pub(super) wheels: [f64; 4],
    /// The car's acceleration in m/s^2.
    pub(super) gain: f64,
    /// Of the angle by which the front wheels are turned.
    pub(super) sin: f64,
    pub(super) cos: f64,
}

struct Pose {
    sin: f64,
    cos: f64,
}

pub(super) fn advance(build: &Build, state: &mut AidsState, sensors: &Sensors, dt: f64) -> GroundSpeed {
    let angle = sensors.steering * build.steering_lock;
    let square = angle * angle;
    // Good to 0.1% up to 35 degrees.
    let front = Pose {
        sin: angle * (1.0 - square / 6.0 * (1.0 - square / 20.0)),
        cos: 1.0 - 0.5 * square * (1.0 - square / 12.0),
    };
    let rear = Pose { sin: 0.0, cos: 1.0 };
    let poses = [&front, &front, &rear, &rear];
    // The car's speed, if each wheel rolled.
    let mut seen = [0.0; 4];
    for wheel in 0..4 {
        let axle = wheel / 2;
        let side = if wheel % 2 == 0 { build.aside[axle] } else { -build.aside[axle] };
        let across = state.left + sensors.yaw_rate * build.ahead[axle];
        let edge = sensors.wheel_spin[wheel] * build.radius[axle];
        seen[wheel] = (edge - across * poses[wheel].sin) / poses[wheel].cos + sensors.yaw_rate * side;
    }
    if !state.is_awake {
        state.is_awake = true;
        state.wheel_spin = sensors.wheel_spin;
        state.forward = 0.25 * (seen[0] + seen[1] + seen[2] + seen[3]);
    }

    let push = clamp(state.push_forward, -MOST_PUSH, MOST_PUSH) * DIVE - state.slope;
    let mut are_locked = true;
    for wheel in 0..4 {
        are_locked = are_locked && sensors.wheel_spin[wheel].abs() < 0.5;
    }
    let way = if state.forward < 0.0 { -1.0 } else { 1.0 };
    let mut carried = state.forward + dt * (push + sensors.yaw_rate * state.left);
    if are_locked && carried * way < 0.0 {
        // Standing wheels don't tell when the car turns back.
        carried = 0.0;
    }
    for wheel in 0..2 {
        let is_open = sensors.brake.min(state.caps.brakes[wheel]) < 0.05;
        state.freed[wheel] = if is_open { state.freed[wheel] + dt } else { 0.0 };
    }
    let is_freed = state.freed[0] > SPINS_UP || state.freed[1] > SPINS_UP;
    let is_braked = sensors.brake > 0.02;
    let is_driven = sensors.throttle > 0.02;
    let best = if is_braked {
        let front = (way * seen[0]).max(way * seen[1]);
        way * if is_driven { front } else { front.max(way * seen[2]).max(way * seen[3]) }
    } else {
        0.5 * (seen[0] + seen[1])
    };
    let error = best - carried;
    let slips = -way * error > NEARLY_ROLLS * carried.abs().max(3.0);
    state.stuck = if are_locked && push < -SLIDES { state.stuck - push * dt } else { 0.0 };
    let down = if !is_braked || (are_locked && (push.abs() < STANDS || state.forward.abs() < CREEPS)) {
        DOWN_FREE
    } else if slips {
        DOWN_SLIPPING
    } else {
        DOWN_BRAKED
    };
    state.blind = if is_braked { state.blind + dt } else { 0.0 };
    if is_braked && is_freed && way * error < 0.0 {
        // The wheel that ABS has let go of shows how far the speed was off, and so by how much the slope was since the
        // wheels last told it.
        state.slope = clamp(state.slope - error / state.blind.max(LEAST_BLIND), -MOST_SLOPE, MOST_SLOPE);
        state.forward = best;
        state.blind = 0.0;
    } else {
        state.forward = carried + way * clamp(way * FOLLOWS * error, -down, UP) * dt;
    }
    state.probing = (state.probing - dt).max(0.0);
    if state.probing > 0.0 && state.probing < PROBES - PROBES_LEAST {
        let gained = (sensors.wheel_spin[2] - state.wheel_spin[2]).max(sensors.wheel_spin[3] - state.wheel_spin[3]);
        if gained * build.radius[1] < UP_TO_SPEED * dt {
            state.probing = 0.0;
        }
        state.forward = state.forward.max(seen[2]).max(seen[3]);
    }
    if state.stuck > NOTICES {
        state.stuck = 0.0;
        state.probing = PROBES;
    }
    if !is_braked && error.abs() < 2.0 {
        state.slope = clamp(state.slope - LEARNS * error * dt, -MOST_SLOPE, MOST_SLOPE);
    }
    let left = clamp(state.push_left, -MOST_PUSH, MOST_PUSH) - sensors.yaw_rate * state.forward;
    state.left += dt * (left - state.left / FORGETS);

    let mut wheels = [0.0; 4];
    for wheel in 0..4 {
        let axle = wheel / 2;
        let side = if wheel % 2 == 0 { build.aside[axle] } else { -build.aside[axle] };
        let across = state.left + sensors.yaw_rate * build.ahead[axle];
        wheels[wheel] = (state.forward - sensors.yaw_rate * side) * poses[wheel].cos + across * poses[wheel].sin;
    }
    GroundSpeed { wheels, gain: push, sin: front.sin, cos: front.cos }
}

/// Positive for a wheel that turns faster than the road.
pub(super) fn slip_of(edge: f64, ground: f64) -> f64 {
    divide_or(edge - ground, ground.abs().max(2.0), 0.0)
}
