//! From what the driver does to what the car gets.
//!
//! It knows only the speed, not how the car slides, so it never helps: at one speed, one place of the stick always
//! ends at one angle of the road wheels. `game/input/lab` shows what the constants do to the car.

use play::{RawInput, Source};
use s2_math::clamp;
use s2_sim::ControlInput;

/// What the filter knows of the car, from `spikes/s2/data/roadster.car`. Angles are of the road wheels, in rad.
/// Another car steers by the wrong limits until these come from its data.
const LOCK: f64 = 0.5585;
const WHEELBASE: f64 = 2.35;
/// The most lateral acceleration in m/s^2 that it holds in a steady turn.
const GRIP: f64 = 9.4;
/// By how much the front tyres slip more than the rear ones there. The front ones push hardest at a slip angle of
/// 9.5 degrees, but nearly as hard from 8 on, and the rear ones are at 3.5 to 4 by then.
const UNDERSTEER: f64 = 0.0785;
/// What is on top of that for catching a slide, in s of turning at the limit of the grip. The front wheels then
/// have to point where the car goes, and while the driver sees the tail step out and turns the wheels, the tail
/// goes on. The yaw rate that the tyres can give falls with the speed, and so does how far the tail gets.
const REACTION: f64 = 0.3;

/// The slowest speed in m/s that makes a difference to the limits.
const WALKING: f64 = 2.0;
/// Stands in for a speed that isn't a number. It is a fast one, since those limits are the careful ones.
const UNKNOWN_SPEED: f64 = 60.0;
/// A tick is never longer than this, in s.
const LONGEST_TICK: f64 = 0.1;

/// The share of the stick's curve that is a straight line. The rest is a cube, which is flat around the centre.
const LINEAR: f64 = 0.35;

/// Seconds that the road wheels take from straight ahead to the limit of the grip.
const STICK_TURN_IN: f64 = 0.4;
const KEY_TURN_IN: f64 = 0.7;
/// The same on the way back from there after letting go of a key. Every other way back is at `QUICKEST`.
const KEY_RETURN: f64 = 0.3;
/// The same to the other side than the car has been turning to, as against a slide, at `COUNTER_SPEED`. It goes
/// with the square of the speed, but is never longer than turning in. A slow car is thrown out by its engine and has
/// to be caught at once, while a fast one spins if it is thrown from one side to the other as quickly.
const COUNTER: f64 = 0.4;
/// 100 km/h, in m/s.
const COUNTER_SPEED: f64 = 27.8;
/// In rad/s. No hand is faster, and it is the stick's speed for all but turning in.
const QUICKEST: f64 = 3.14;
/// How long it takes to forget to which side the car was turning, in s.
const MEMORY: f64 = 0.5;

/// Pedals, in full travels per second.
const TRIGGER_RATE: f64 = 12.5;
const KEY_THROTTLE_RATE: f64 = 2.0;
const KEY_BRAKE_RATE: f64 = 2.0;
const KEY_RELEASE_RATE: f64 = 6.0;
/// As far as a key brakes.
const KEY_BRAKE: f64 = 0.66;

/// Turns `RawInput` into what the car gets, once per tick on the simulation's thread: speed-dependent
/// steering, limited rates, and pedals that build up for keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// Of the road wheels, in rad.
    angle: f64,
    throttle: f64,
    brake: f64,
    /// The side to which the car has been steered lately: 1 is left, -1 right, and 0 neither.
    side: f64,
    /// Whether the driver steers against such a turn. It lasts until they let go or change sides, since a slide may
    /// last longer than the memory, and the lock mustn't shrink under a key that is held.
    against: bool,
}

/// What the road wheels may do at one speed.
struct Limits {
    /// Where the front tyres push hardest in a steady turn, in rad.
    grip: f64,
    /// With the reserve for a slide.
    most: f64,
    /// To the other side than the car has been turning to, in rad/s.
    counter_rate: f64,
}

impl Limits {
    /// In a steady turn of radius `r` the road wheels are at `WHEELBASE / r` plus the difference of the slip angles
    /// of the two axles, and `1 / r` is the lateral acceleration by the square of the speed.
    fn at(speed: f64) -> Limits {
        let speed = speed.max(WALKING);
        let grip = (WHEELBASE * GRIP / (speed * speed) + UNDERSTEER).min(LOCK);
        let share = speed / COUNTER_SPEED;
        Limits {
            grip,
            most: (grip + REACTION * GRIP / speed).min(LOCK),
            counter_rate: grip / (COUNTER * share * share),
        }
    }
}

impl Filter {
    pub fn new() -> Filter {
        Filter { angle: 0.0, throttle: 0.0, brake: 0.0, side: 0.0, against: false }
    }

    /// `speed` is the car's speed over the ground in m/s. The result is always in range and finite.
    pub fn step(&mut self, raw: &RawInput, speed: f64, dt: f64) -> ControlInput {
        let dt = held(dt, 0.0, LONGEST_TICK);
        let limits = Limits::at(if speed.is_finite() { speed.abs() } else { UNKNOWN_SPEED });
        let steering = held(raw.steering, -1.0, 1.0);
        let (throttle, brake) = (held(raw.throttle, 0.0, 1.0), held(raw.brake, 0.0, 1.0));
        if steering * self.side < 0.0 {
            self.against = true;
        } else if steering * self.angle <= 0.0 {
            self.against = false;
        }
        match raw.source {
            Source::Gamepad => {
                self.steer_by_stick(steering, &limits, dt);
                self.throttle = toward(self.throttle, throttle, TRIGGER_RATE * dt);
                self.brake = toward(self.brake, brake, TRIGGER_RATE * dt);
            }
            Source::Keyboard => {
                self.steer_by_key(steering, &limits, dt);
                self.throttle = pressed(self.throttle, throttle, KEY_THROTTLE_RATE, dt);
                self.brake = pressed(self.brake, brake * KEY_BRAKE, KEY_BRAKE_RATE, dt);
            }
        }
        // Half of what the grip allows counts as a turn.
        let turn = clamp(2.0 * self.angle / limits.grip, -1.0, 1.0);
        self.side = toward(self.side, turn, dt / MEMORY);
        ControlInput {
            steering: clamp(self.angle / LOCK, -1.0, 1.0),
            throttle: self.throttle,
            brake: self.brake,
            shift_up: raw.shift_up,
            shift_down: raw.shift_down,
        }
    }

    fn steer_by_stick(&mut self, stick: f64, limits: &Limits, dt: f64) {
        let size = stick.abs();
        let square = size * size;
        let cube = size * square;
        // The reserve is in the last fifth of the way.
        let share = square * square;
        let goal = limits.grip * (LINEAR * size + (1.0 - LINEAR) * cube) + (limits.most - limits.grip) * share * share;
        let goal = if stick < 0.0 { -goal } else { goal };
        self.steer(goal, limits.grip / STICK_TURN_IN, QUICKEST, limits, dt);
    }

    fn steer_by_key(&mut self, key: f64, limits: &Limits, dt: f64) {
        // Holding a key turns as hard as the car can. The reserve is there only against a turn.
        let goal = key * if self.against { limits.most } else { limits.grip };
        let back = if key == 0.0 { limits.grip / KEY_RETURN } else { QUICKEST };
        self.steer(goal, limits.grip / KEY_TURN_IN, back, limits, dt);
    }

    /// One step of the road wheels towards `goal`, with the rates for turning in and for the way back.
    fn steer(&mut self, goal: f64, turn_in: f64, back: f64, limits: &Limits, dt: f64) {
        let is_outwards = goal * self.angle >= 0.0 && goal.abs() > self.angle.abs();
        let rate = if !is_outwards {
            back
        } else if self.against {
            limits.counter_rate.max(turn_in)
        } else {
            turn_in
        };
        self.angle = toward(self.angle, goal, rate.min(QUICKEST) * dt);
    }
}

/// `x` within its range, and 0 if it isn't a number.
fn held(x: f64, low: f64, high: f64) -> f64 {
    if x.is_finite() { clamp(x, low, high) } else { 0.0 }
}

/// One step from `from`, which ends exactly at `to`.
fn toward(from: f64, to: f64, step: f64) -> f64 {
    if to > from + step {
        from + step
    } else if to < from - step {
        from - step
    } else {
        to
    }
}

/// A pedal under a key: slow on the way down and quick on the way up.
fn pressed(from: f64, to: f64, rate: f64, dt: f64) -> f64 {
    toward(from, to, if to > from { rate } else { KEY_RELEASE_RATE } * dt)
}
