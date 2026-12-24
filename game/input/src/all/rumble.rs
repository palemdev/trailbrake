//! From what the car does to the two motors of a gamepad.
//!
//! The high motor is small and quick, and the low one heavy. So a light buzz is the front tyres at their limit, and a
//! heavy one a tail that slides or a wheel that locks. Driving below the limit on asphalt is silent. ABS pulses with
//! the heavy motor, and traction control buzzes with the light one.
//!
//! It keeps nothing between two calls. What has to change over time goes by the ticks of the snapshot and by how far a
//! wheel has turned, so one snapshot always feels the same.

use math::{clamp, clamp_finite, divide_or};
use std::f64::consts::TAU;
use tb_types::{CarInfo, Snapshot, SurfaceKind, Wheel, DT};

/// A car that stands or creeps, in m/s, has slip that means nothing.
const CREEPING: f64 = 1.0;
const MOVING: f64 = 4.0;
/// A tyre with less than this share of its load at rest counts for less, since it hardly holds the car.
const LOAD_SHARE: f64 = 0.4;
/// `Wheel::grip_used` at which the front tyres begin to buzz, and at which they do so with all of `FRONT`.
const FRONT_LIMIT: (f64, f64) = (0.95, 1.8);
const FRONT: Strength = Strength { low: 0.0, high: 0.35 };
/// The same for the rear ones.
const REAR_LIMIT: (f64, f64) = (1.0, 2.5);
const REAR: Strength = Strength { low: 0.9, high: 0.2 };
/// The same for a wheel that turns slower than the road, by its slip ratio without the sign.
const LOCKING: (f64, f64) = (0.25, 0.75);
const LOCKED: Strength = Strength { low: 0.7, high: 0.3 };

/// On ribs of a kerb that are this high in m, or higher.
const KERB: Strength = Strength { low: 0.5, high: 0.25 };
const RIBS: f64 = 0.008;
/// What a kerb without ribs has of that.
const SMOOTH: f64 = 1.0 / 3.0;
/// The pulses of a kerb in 1/s from which on they blur, and at which they are one hum. No motor follows quicker ones.
const BLUR: (f64, f64) = (8.0, 20.0);
/// What is left of a kerb between two pulses, and in the hum.
const BETWEEN: f64 = 0.2;

const GRASS: Strength = Strength { low: 0.35, high: 0.2 };
const GRAVEL: Strength = Strength { low: 0.65, high: 0.4 };
/// The speed in m/s from which on rough ground shakes with all of its strength.
const ROUGH_SPEED: f64 = 15.0;
/// Rough ground has a new strength after so many ticks, at least this share of the whole.
const ROUGH_TICKS: u64 = 70;
const ROUGH_LEAST: f64 = 0.35;
/// How much less one wheel on such ground shakes than all four.
const ONE_WHEEL: f64 = 0.6;

/// Seconds that a hit lasts, the speeds into the wall in m/s of the lightest one and of one with all the strength, and
/// how strong the lightest one is.
const HIT_TIME: f64 = 0.3;
const HIT_SPEED: (f64, f64) = (0.3, 8.0);
const HIT_LEAST: f64 = 0.3;

/// At the limiter, from this share of the engine's limit on, with the foot down by at least this much.
const LIMITER: Strength = Strength { low: 0.0, high: 0.1 };
const LIMITER_START: f64 = 0.985;
const FOOT_DOWN: f64 = 0.5;

/// While ABS acts. It takes the place of a locked wheel, and is as strong. A pulse and the pause after it last so many
/// ticks each, which makes 12 pulses a second. 30 frames a second are just enough to meet every one of them.
const ABS: Strength = Strength { low: 0.7, high: 0.0 };
const ABS_TICKS: u64 = 42;
/// What the heavy motor does of rough ground meanwhile. All of it would drown the pulses in gravel.
const UNDER_ABS: f64 = 0.5;
/// While traction control acts.
const TRACTION_CONTROL: Strength = Strength { low: 0.0, high: 0.3 };
/// An aid acts from this far below the pedal on, as a share of its travel. A cap that only follows the foot, or a pedal
/// held just where the aid would hold it, comes to less than that. `hud` has the same number for its lamps.
const HELD: f64 = 0.02;

/// Of the two motors, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Strength {
    low: f64,
    high: f64,
}

impl Strength {
    const NONE: Strength = Strength { low: 0.0, high: 0.0 };

    fn times(self, share: f64) -> Strength {
        Strength { low: self.low * share, high: self.high * share }
    }

    /// The motors do the stronger of the two. Added up, two light things would feel like a heavy one.
    fn or(self, other: Strength) -> Strength {
        Strength { low: self.low.max(other.low), high: self.high.max(other.high) }
    }
}

/// Makes the strengths of the motors for one car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rumbler {
    /// Of a front and a rear wheel at rest, in N.
    front_load: f64,
    rear_load: f64,
    /// Of the engine, in rad/s.
    speed_limit: f64,
}

impl Rumbler {
    /// For when the car isn't known: that of a car of about 1000 kg, without the limiter.
    const UNKNOWN: Rumbler = Rumbler { front_load: 2500.0, rear_load: 2500.0, speed_limit: f64::INFINITY };

    pub fn new(car: &CarInfo) -> Rumbler {
        Rumbler {
            front_load: car.front.load_at_rest,
            rear_load: car.rear.load_at_rest,
            speed_limit: car.speed_limit,
        }
    }

    /// The strengths of the low and the high motor, from 0 to 1.
    pub fn strengths(&self, snapshot: &Snapshot) -> (f64, f64) {
        if snapshot.fault.is_some() {
            return (0.0, 0.0);
        }
        let speed = snapshot.body.velocity.length();
        let moving = ramp(speed, (CREEPING, MOVING));
        let [a, b, c, d] = &snapshot.wheels;
        let held = Held::of(snapshot);
        let ground = rough(snapshot);
        let ground = if held.has_abs { Strength { low: UNDER_ABS * ground.low, ..ground } } else { ground };
        let [e, f, g, h] = held.wheels;
        let front = sliding(a, e, FRONT_LIMIT, self.front_load).max(sliding(b, f, FRONT_LIMIT, self.front_load));
        let rear = sliding(c, g, REAR_LIMIT, self.rear_load).max(sliding(d, h, REAR_LIMIT, self.rear_load));
        let locked = locking(a, e, self.front_load)
            .max(locking(b, f, self.front_load))
            .max(locking(c, g, self.rear_load))
            .max(locking(d, h, self.rear_load));
        let felt = FRONT
            .times(front)
            .or(REAR.times(rear))
            .or(LOCKED.times(locked))
            .or(kerb(&snapshot.wheels))
            .times(moving)
            .or(ground.times(ramp(speed, (CREEPING, ROUGH_SPEED))))
            .or(hit(snapshot))
            .or(self.limiter(snapshot))
            .or(held.felt(snapshot.tick));
        (clamp(felt.low, 0.0, 1.0), clamp(felt.high, 0.0, 1.0))
    }

    fn limiter(&self, snapshot: &Snapshot) -> Strength {
        let is_there = snapshot.engine_speed > LIMITER_START * self.speed_limit;
        if is_there && snapshot.control.throttle >= FOOT_DOWN { LIMITER } else { Strength::NONE }
    }
}

/// As `Rumbler::strengths`, without what goes by the car's data.
pub fn rumble(snapshot: &Snapshot) -> (f64, f64) {
    Rumbler::UNKNOWN.strengths(snapshot)
}

/// What the aids do. How far a wheel slips along its way is then up to them, near the slip with the most force and at
/// times beyond it. So that is felt as the aid and not as a slide too, which would fill the pauses between the pulses.
/// How far the wheel slides to the side is still the driver's.
struct Held {
    has_abs: bool,
    has_traction_control: bool,
    /// Those whose slip an aid takes care of.
    wheels: [bool; 4],
}

impl Held {
    fn of(snapshot: &Snapshot) -> Held {
        let (control, aids) = (&snapshot.control, &snapshot.aids);
        let mut wheels = [false; 4];
        let mut has_abs = false;
        for i in 0..4 {
            wheels[i] = aids.brakes[i] < control.brake - HELD;
            has_abs = has_abs || wheels[i];
        }
        let has_traction_control = aids.throttle < control.throttle - HELD;
        if has_traction_control {
            wheels[2] = true;
            wheels[3] = true;
        }
        Held { has_abs, has_traction_control, wheels }
    }

    fn felt(&self, tick: u64) -> Strength {
        let is_pulse = (tick / ABS_TICKS) % 2 == 0;
        let abs = if self.has_abs && is_pulse { ABS } else { Strength::NONE };
        abs.or(if self.has_traction_control { TRACTION_CONTROL } else { Strength::NONE })
    }
}

/// From 0 at the first number to 1 at the second one. One that isn't finite counts as 0.
fn ramp(x: f64, (start, full): (f64, f64)) -> f64 {
    if x.is_finite() { clamp((x - start) / (full - start), 0.0, 1.0) } else { 0.0 }
}

fn loaded(wheel: &Wheel, load_at_rest: f64) -> f64 {
    clamp_finite(divide_or(wheel.load, LOAD_SHARE * load_at_rest, 0.0), 0.0, 1.0)
}

/// Of a wheel that an aid holds, only what goes to the side counts.
fn sliding(wheel: &Wheel, is_held: bool, limit: (f64, f64), load_at_rest: f64) -> f64 {
    let used = if is_held { wheel.grip_used * sideways(wheel) } else { wheel.grip_used };
    ramp(used, limit) * loaded(wheel, load_at_rest)
}

fn locking(wheel: &Wheel, is_held: bool, load_at_rest: f64) -> f64 {
    if is_held { 0.0 } else { ramp(-wheel.slip_ratio, LOCKING) * loaded(wheel, load_at_rest) }
}

/// The share of the slip that goes to the side, from 0 to 1.
fn sideways(wheel: &Wheel) -> f64 {
    let (ratio, tangent) = (wheel.slip_ratio, wheel.slip_tangent);
    divide_or(tangent.abs(), (ratio * ratio + tangent * tangent).sqrt(), 0.0)
}

/// One pulse for each turn of the wheel, which is every 2 m or so. The ribs come closer, and quicker than a motor can
/// follow at any speed. Of several wheels, the one on the highest ribs counts, and the first of those that are equal: the
/// pulses of two would fill each other's pauses.
fn kerb(wheels: &[Wheel; 4]) -> Strength {
    let (mut strongest, mut most) = (None, 0.0);
    for wheel in wheels {
        if wheel.surface == SurfaceKind::Kerb && wheel.is_touching() {
            let share = math::blend(SMOOTH, 1.0, ramp(wheel.ribs.height, (0.0, RIBS)));
            if share > most {
                (strongest, most) = (Some(wheel), share);
            }
        }
    }
    let Some(wheel) = strongest else { return Strength::NONE };
    let pulse = if clamp_finite(wheel.angle, 0.0, TAU) < 0.5 * TAU { 1.0 } else { BETWEEN };
    let hum = 0.5 * (1.0 + BETWEEN);
    let blurred = ramp(wheel.spin.abs() / TAU, BLUR);
    KERB.times(most * math::blend(pulse, hum, blurred))
}

/// Grass and gravel, by the roughest ground under a wheel and by how many wheels are on such ground.
fn rough(snapshot: &Snapshot) -> Strength {
    let (mut felt, mut count) = (Strength::NONE, 0.0);
    for wheel in &snapshot.wheels {
        let ground = match wheel.surface {
            SurfaceKind::Grass => GRASS,
            SurfaceKind::Gravel => GRAVEL,
            SurfaceKind::Asphalt | SurfaceKind::RunOff | SurfaceKind::Kerb => continue,
        };
        if wheel.is_touching() {
            felt = felt.or(ground);
            count += 1.0;
        }
    }
    if count == 0.0 {
        return Strength::NONE;
    }
    let share = math::blend(ONE_WHEEL, 1.0, (count - 1.0) / 3.0);
    felt.times(share * math::blend(ROUGH_LEAST, 1.0, noise(snapshot.tick / ROUGH_TICKS)))
}

/// From 0 to 1, as if by chance, but always the same for one number.
fn noise(number: u64) -> f64 {
    let mixed = (number as u32).wrapping_mul(2_654_435_769);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(1_540_483_477);
    ((mixed >> 16) & 0xffff) as f64 / 65535.0
}

fn hit(snapshot: &Snapshot) -> Strength {
    let Some(blow) = snapshot.last_blow else { return Strength::NONE };
    let since = snapshot.tick.wrapping_sub(blow.tick) as f64 * DT;
    if !(blow.speed >= HIT_SPEED.0) || since >= HIT_TIME {
        return Strength::NONE;
    }
    let size = math::blend(HIT_LEAST, 1.0, ramp(blow.speed.min(HIT_SPEED.1), HIT_SPEED)) * (1.0 - since / HIT_TIME);
    Strength { low: size, high: size }
}
