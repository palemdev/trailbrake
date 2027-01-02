//! A steering wheel that doesn't exist: a motor, a rim, a sensor, the way there and back, and hands.

use math::clamp;
use std::collections::VecDeque;
use tb_types::DT;
use wheel::{level, Rim, Steering, Tuning};
use wheel_limit::{Limiter, Phase};

/// From the middle to the stop of the base in rad: 900 degrees from one to the other.
pub const HALF_RANGE: f64 = 7.853_981_633_974_483;
/// What the sensor's steps are: the axis of a device is a number of 16 bits.
const STEP: f64 = HALF_RANGE / 32_767.0;

/// What the device is, whatever the game believes. All of these are estimates, until somebody measures a real one.
#[derive(Clone, Copy, Debug)]
pub struct Base {
    /// Of the rim and the motor in kg m^2.
    pub inertia: f64,
    /// In N m, against any movement.
    pub friction: f64,
    /// The most that the motor can do in N m.
    pub most: f64,
    /// Ticks until a push arrives, and until an angle is seen.
    pub there: usize,
    pub back: usize,
    /// The force is renewed every so many ticks.
    pub every: usize,
    /// The device tells its angle every so many ticks.
    pub reports: usize,
    /// The device turns the sign round, and doesn't say so.
    pub is_reversed: bool,
}

pub const USUAL: Base =
    Base { inertia: 0.05, friction: 0.1, most: 25.0, there: 3, back: 3, every: 1, reports: 1, is_reversed: false };
/// The motor follows an order with this delay in s.
const LAG: f64 = 0.002;
/// Friction that grows with the rate, in N m s/rad.
const DRAG: f64 = 0.01;

/// The device alone.
pub struct Device {
    base: Base,
    pub angle: f64,
    pub rate: f64,
    motor: f64,
    seen: VecDeque<f64>,
    sent: VecDeque<f64>,
    held: f64,
    told: f64,
    tick: usize,
}

impl Device {
    pub fn new(base: Base) -> Device {
        Device {
            base,
            angle: 0.0,
            rate: 0.0,
            motor: 0.0,
            seen: VecDeque::from(vec![0.0; base.back + 1]),
            sent: VecDeque::from(vec![0.0; base.there + 1]),
            held: 0.0,
            told: 0.0,
            tick: 0,
        }
    }

    /// The angle that it reports.
    pub fn read(&self) -> f64 {
        self.told
    }

    /// A tick with this share of the motor's force, and this torque by the hands in N m.
    pub fn step(&mut self, level: f64, hands: f64) {
        if self.tick % self.base.every == 0 {
            self.held = level;
        }
        self.tick += 1;
        self.sent.push_back(if self.base.is_reversed { -self.held } else { self.held });
        let asked = self.sent.pop_front().unwrap_or(0.0) * self.base.most;
        self.motor += (asked - self.motor) * (DT / (DT + LAG));

        let free = self.rate + (self.motor + hands - DRAG * self.rate) / self.base.inertia * DT;
        let brake = self.base.friction / self.base.inertia * DT;
        self.rate = if free.abs() <= brake { 0.0 } else { free - brake * free.signum() };
        self.angle += self.rate * DT;
        if self.angle.abs() > HALF_RANGE {
            self.angle = clamp(self.angle, -HALF_RANGE, HALF_RANGE);
            self.rate = 0.0;
        }
        self.seen.push_back((self.angle / STEP).round() * STEP);
        self.seen.pop_front();
        if self.tick % self.base.reports == 0 {
            self.told = self.seen[0];
        }
    }
}

/// The device with the game's own part.
pub struct Wheel {
    pub device: Device,
    rim: Rim,
    limiter: Limiter,
    tuning: Tuning,
}

/// What a setup finds out if it measures well.
pub fn tuning_of(base: &Base, strength: f64) -> Tuning {
    let delay = (base.there + base.back + base.every + base.reports - 1) as f64 * DT + LAG;
    Tuning { half_range: HALF_RANGE, strength, damping: 1.0, road: 1.0, least: 0.0, base: base.most, inertia: base.inertia, delay }
}

impl Wheel {
    /// `tuning` is what the game believes.
    pub fn new(base: Base, tuning: Tuning, steering: Steering) -> Wheel {
        let mut limiter = Limiter::new((tuning.most() * 1e3) as i32);
        // It has been held for a while when a test begins.
        for _ in 0..wheel_limit::RISE {
            limiter.next(0, 0, 0, true);
        }
        Wheel {
            device: Device::new(base),
            rim: Rim::new(&tuning, &steering),
            limiter,
            tuning: tuning.checked(),
        }
    }

    /// The angle that the game knows.
    pub fn read(&self) -> f64 {
        self.device.read()
    }

    /// What the car's steering is then.
    pub fn steering(&self) -> f64 {
        wheel::steering(self.read(), self.tuning.half_range)
    }

    pub fn motor(&self) -> f64 {
        self.device.motor
    }

    pub fn phase(&self) -> Phase {
        self.limiter.phase()
    }

    /// A tick with this force in the car's rack in N, at this speed in m/s, and this torque by the hands in N m.
    pub fn step(&mut self, rack_force: f64, speed: f64, hands: f64) {
        self.rim.see(self.read(), DT);
        self.rim.roll(rack_force, DT);
        let push = self.rim.push(rack_force, speed);
        let [wanted, telling] = [push.torque, push.force].map(|torque| (torque * 1e3) as i32);
        let given = self.limiter.next(wanted, telling, self.rim.rate().to_degrees() as i32, true);
        self.device.step(level(given as f64 * 1e-3, self.tuning.base, false), hands);
    }

    /// Somebody holds the rim still at this angle.
    pub fn hold(&mut self, angle: f64) {
        self.device.angle = angle;
        self.device.rate = 0.0;
    }
}
