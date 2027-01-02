//! What a steering wheel with a motor should push, from the force in the car's steering rack.
//!
//! Angles are of the rim in radians and torques are at the rim in N m, both positive to the left. `Rim` sees the angle
//! that the device reports in each tick, and `Rim::push` says what the torque should be. What may really go out is for
//! `wheel_limit` to decide. Nothing here panics, whatever the numbers, and what comes out is always finite.

#[cfg(test)]
mod tests;
mod trial;

pub use trial::{Failure, Found, Outcome, Trial, TRIAL_MOST};

use math::{blend, clamp, clamp_finite, divide_or, smooth_step};

/// The torque in N m that a limit at 100% strength leaves room for. The hardest ribs of a kerb come to 15.4.
pub const ROOM: f64 = 16.0;
/// Stronger than any base that we know of, in N m: the strongest on sale has 35. One whose strength nobody knows counts as
/// this strong, and so gets too little.
pub const STRONGEST_BASE: f64 = 40.0;
/// More delay than this there and back in s, and the full force makes the rim swing.
pub const SLOW: f64 = 0.012;
const SLOW_STRENGTH: f64 = 0.5;
/// A car's wheel that turns by this much to each side in rad, or further, may have any strength that we offer. With 10 ms
/// there and back it is calm at all of them. At exactly `SLOW`, 3 of 60 rims swing in the GT3 at 100%, and none at 40%.
const CALM_RANGE: f64 = 7.853_981_633_974_483;
/// If it turns by less, the force grows more steeply with the angle, and from some point on a rim that nobody holds swings.
/// `simlab/wheel` finds all of them calm up to this share of how steep 100% is at `CALM_RANGE`, and some not from 90% on.
/// That is for this share of the range and less. From there to the whole range, the share grows to 1.
const CALM_STEEPNESS: f64 = 0.8;
const NARROW: f64 = 0.8;
const SLOW_ROAD: f64 = 2.0;

/// Up to this speed in m/s the car's own force is too weak to hold the rim, so it is damped like a parked car's.
const PARKED: f64 = 3.0;
const PARKED_DAMPING: f64 = 0.8;
/// A rim that is heavier than believed swings, and one that is lighter doesn't. So the damping is for a heavier one.
const HEAVIER: f64 = 1.5;
/// The spring behind the car's lock, for a base that turns further, in N m/rad.
const STOP: f64 = 30.0;
/// The rim's rate is smoothed over about this time in s, since a device reports its angle in steps.
const SMOOTHING: f64 = 0.005;
/// Many devices tell a new angle only every few ms. The rim keeps its rate until the next one is due, and for so many s
/// more, since a busy computer sees it late now and then.
const OVERDUE: f64 = 0.004;
/// The longest time in s between two angles that belong to one movement.
const LONGEST_REPORT: f64 = 0.05;

/// Most of what the road does to the rack is quicker than this in Hz, and most of what the driver does is slower.
const ROAD_FROM: f64 = 5.0;
/// The most that `Tuning::road` may be. At 4, a rim that nobody holds swings by itself in the GT3, and with a slow base from
/// 2.5, by `wheel_lab check`.
pub const ROAD_MOST: f64 = 3.0;

/// The most that `Tuning::least` may be, and the most in N m that it ever gives.
pub const LEAST_MOST: f64 = 0.2;
const LEAST_TORQUE: f64 = 1.5;
/// Near the middle, a minimum force makes the force grow as steeply as at this strength, and no steeper, or a rim that
/// nobody holds would swing. This holds for a car's wheel that turns by `CALM_RANGE` or further.
const LEAST_STEEPEST: f64 = CALM_STEEPNESS;

/// The part of the car that turns the rack's force into torque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steering {
    /// The most that the road wheels turn, in rad.
    pub lock: f64,
    /// From the kingpin to the rack in m, times the share of the force that power steering leaves.
    pub arm: f64,
}

/// What the player chose, and what the setup found out about the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// From the middle to the car's lock in rad, at the rim.
    pub half_range: f64,
    /// The share of a real car's force without power steering.
    pub strength: f64,
    /// The share of the damping that a calm rim needs.
    pub damping: f64,
    /// How strong bumps and kerbs are, where 1 is as in the car. Nothing else of the force changes.
    pub road: f64,
    /// A share of the base's strength that even a weak force gets on top, for a motor that swallows weak ones. See `Rim::lift`.
    pub least: f64,
    /// The most that the base can do in N m, as the player says.
    pub base: f64,
    /// Of the rim and the motor in kg m^2.
    pub inertia: f64,
    /// From a push to the angle that shows it, in s.
    pub delay: f64,
}

impl Tuning {
    /// Every number within what a device can be. One that isn't finite becomes the careful one.
    pub fn checked(&self) -> Tuning {
        let or = |x: f64, low: f64, high: f64, careful: f64| if x.is_finite() { clamp(x, low, high) } else { careful };
        let delay = or(self.delay, 0.002, 0.1, 0.1);
        let base = or(self.base, 0.5, STRONGEST_BASE, STRONGEST_BASE);
        let strength = or(self.strength, 0.0, 1.0, 0.0);
        let road = or(self.road, 1.0, ROAD_MOST, 1.0);
        Tuning {
            half_range: or(self.half_range, 1.0, 20.0, 7.854),
            strength: if delay > SLOW { strength.min(SLOW_STRENGTH) } else { strength },
            damping: or(self.damping, 0.0, 2.0, 1.0),
            road: if delay > SLOW { road.min(SLOW_ROAD) } else { road },
            least: or(self.least, 0.0, LEAST_MOST, 0.0),
            base,
            inertia: or(self.inertia, 0.01, 0.3, 0.03),
            delay,
        }
    }

    /// The strength that is as steep as this one is at `CALM_RANGE`. If the car's wheel turns by half as much, the same force
    /// is twice as strong at the rim, and there after half the way, so it is four times as steep. A slow device takes less.
    fn as_steep_as(&self, strength: f64) -> f64 {
        let share = self.share();
        if self.checked().delay > SLOW { strength * SLOW_STRENGTH * share * share } else { strength * share * share }
    }

    /// Of `CALM_RANGE`, at most 1.
    fn share(&self) -> f64 {
        (self.checked().half_range / CALM_RANGE).min(1.0)
    }

    /// The most strength that the car's force gets, whatever the player chose: with more, a rim that nobody holds would swing.
    pub fn strongest(&self) -> f64 {
        let widened = clamp((self.share() - NARROW) / (1.0 - NARROW), 0.0, 1.0);
        self.as_steep_as(blend(CALM_STEEPNESS, 1.0, widened))
    }

    /// From this strength on, a minimum force adds nothing.
    pub fn lifts_until(&self) -> f64 {
        self.as_steep_as(LEAST_STEEPEST)
    }

    /// The most that may go out, in N m: what the strength leaves room for, and never more than the base can do.
    pub fn most(&self) -> f64 {
        let checked = self.checked();
        (ROOM * checked.strength).min(checked.base)
    }
}

/// The steering for the car, -1 to 1, by a rim at this angle.
pub fn steering(angle: f64, half_range: f64) -> f64 {
    clamp_finite(divide_or(angle, half_range, 0.0), -1.0, 1.0)
}

/// The share of what the base can do, -1 to 1, that gives this torque in N m. `is_reversed` is what a `Trial` has found.
pub fn level(torque: f64, base: f64, is_reversed: bool) -> f64 {
    let level = clamp_finite(divide_or(torque, base, 0.0), -1.0, 1.0);
    if is_reversed { -level } else { level }
}

/// What the motor should do, in N m.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub torque: f64,
    /// The part of it that a rim gives way to, if nobody holds it. The rest is damping.
    pub force: f64,
}

/// The rim as the game knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rim {
    tuning: Tuning,
    /// N m at the rim for each N at the rack.
    ratio: f64,
    /// Of the tuning.
    lifts_until: f64,
    angle: Option<f64>,
    rate: f64,
    /// How long the device has told the same angle, and how long it told the one before, in s.
    same: f64,
    before: f64,
    /// The car's torque without what is quick in it, after one filter and after two, in N m.
    slow: [f64; 2],
    /// What bumps and kerbs get on top, in N m.
    more: f64,
}

impl Rim {
    pub fn new(tuning: &Tuning, steering: &Steering) -> Rim {
        let tuning = tuning.checked();
        // Only the car's force is held to that. `Tuning::most` goes by the player's strength, or kerbs would be cut off.
        let strength = tuning.strength.min(tuning.strongest());
        let ratio = clamp_finite(steering.arm * steering.lock / tuning.half_range, 0.0, 0.1) * strength;
        Rim { tuning, ratio, lifts_until: tuning.lifts_until(), angle: None, rate: 0.0, same: 0.0, before: 0.0, slow: [0.0; 2], more: 0.0 }
    }

    /// The angle that the device has reported, `dt` s after the last one.
    pub fn see(&mut self, angle: f64, dt: f64) {
        if !angle.is_finite() || !(dt > 0.0) {
            return;
        }
        let Some(last) = self.angle else {
            self.angle = Some(angle);
            return;
        };
        self.same += dt;
        if angle != last {
            // After a rest, nobody knows when in that time it began.
            self.before = self.same.min(LONGEST_REPORT);
            self.turn((angle - last) / self.before, self.before);
            self.same = 0.0;
        } else if self.same > self.before + OVERDUE {
            self.turn(0.0, dt);
        }
        self.angle = Some(angle);
    }

    /// It turned at this rate for `dt` s.
    fn turn(&mut self, rate: f64, dt: f64) {
        self.rate = clamp_finite(blend(self.rate, rate, dt / (dt + SMOOTHING)), -1000.0, 1000.0);
    }

    /// Forgets how the rim moved, for a device that has just come back.
    pub fn forget(&mut self) {
        self.angle = None;
        (self.rate, self.same, self.before) = (0.0, 0.0, 0.0);
    }

    /// The force in the rack for the next `push`, `dt` s after the last one. It looks for what the road does.
    pub fn roll(&mut self, rack_force: f64, dt: f64) {
        if !(dt > 0.0) {
            return;
        }
        let share = dt / (dt + 1.0 / (std::f64::consts::TAU * ROAD_FROM));
        let mut quick = self.by_car(rack_force);
        for slow in &mut self.slow {
            *slow = clamp_finite(blend(*slow, quick, share), -1e4, 1e4);
            quick -= *slow;
        }
        self.more = (self.tuning.road - 1.0) * quick;
    }

    /// What a minimum force adds to the car's torque, in N m. It is there in full once the car's own is large enough, and goes
    /// through the middle as a line, since a step there would throw the rim from side to side. The stronger the force is set,
    /// the longer that line, and from `Tuning::lifts_until` on nothing is added.
    fn lift(&self, by_car: f64) -> f64 {
        let Tuning { least, base, strength, .. } = self.tuning;
        let most = (least * base).min(LEAST_TORQUE);
        // So many times as steep as the car's own torque, on top of it.
        let more = divide_or(self.lifts_until, strength, 0.0) - 1.0;
        if !(more > 0.0) || !(most > 0.0) {
            return 0.0;
        }
        clamp_finite(by_car * more, -most, most)
    }

    fn by_car(&self, rack_force: f64) -> f64 {
        clamp_finite(rack_force, -1e5, 1e5) * self.ratio
    }

    /// In rad/s.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// The torque for this force in the rack in N, positive if it turns the wheels to the left, at this speed in m/s.
    pub fn push(&self, rack_force: f64, speed: f64) -> Push {
        let Some(angle) = self.angle else { return Push::default() };
        let by_car = self.by_car(rack_force);
        let by_car = by_car + self.lift(by_car) + self.more;
        let past = angle - clamp(angle, -self.tuning.half_range, self.tuning.half_range);
        let by_stop = -STOP * past * self.tuning.strength.min(1.0);
        let force = by_car + by_stop;
        Push { torque: force - self.damping(speed) * self.rate, force }
    }

    /// In N m s/rad. A light rim needs less of it, and gets no more than it can take after the delay.
    pub fn damping(&self, speed: f64) -> f64 {
        let Tuning { inertia, delay, damping, .. } = self.tuning;
        let speed = clamp_finite(speed.abs(), 0.0, 200.0);
        let rolling = 0.2 + 0.2 * HEAVIER * inertia * speed;
        let parked = PARKED_DAMPING.max(rolling);
        let wanted = damping * blend(parked, rolling, smooth_step(0.0, PARKED, speed));
        wanted.min(0.5 * inertia / delay)
    }
}
