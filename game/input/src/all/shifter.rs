//! Shifts for a driver who doesn't want to.
//!
//! It presses the same two buttons as a driver would, so the car and its recordings know nothing of it.

use tb_types::{CarInfo, RawInput, Snapshot};

use super::Motion;

/// It shifts up where the car says that the next gear pulls harder, and only with the throttle pressed further than
/// this and the brake less, or a lift before a corner would do it.
const PRESSED: f64 = 0.1;
/// The road has to turn the engine at least at this share of that speed too. Spinning wheels are no reason to shift.
const KEEPS_UP: f64 = 0.85;
/// It shifts down once the engine would turn at less than this share of it in the gear below, which is near its most
/// torque. That is far enough below `KEEPS_UP` that no shift brings back the last one.
const SHIFT_DOWN: f64 = 0.75;
/// So long in s it leaves the gear alone after the driver has shifted by hand.
const BY_HAND: f64 = 3.0;

/// Makes the shifts that the car gets out of the driver's own and, if they want that, the automatic ones. It runs once
/// per tick on the simulation's thread, beside the `Filter`.
#[derive(Clone, Debug, PartialEq)]
pub struct Shifter {
    /// From first gear on, as in `CarInfo`.
    ratios: Vec<f64>,
    up_speeds: Vec<f64>,
    /// Of the driven wheels in m.
    radius: f64,
    /// Its own shifts so far. The counts wrap.
    up: u32,
    down: u32,
    /// The driver's counts in the last tick.
    seen: (u32, u32),
    /// Seconds for which the driver's last shift still counts.
    by_hand: f64,
}

impl Shifter {
    pub fn new(car: &CarInfo) -> Shifter {
        Shifter {
            ratios: car.gear_ratios.clone(),
            up_speeds: car.shift_speeds.clone(),
            radius: car.rear.wheel_radius,
            up: 0,
            down: 0,
            seen: (0, 0),
            by_hand: 0.0,
        }
    }

    /// Forgets its shifts, for a car that was put somewhere else and that counts from 0 again.
    pub fn release(&mut self) {
        self.up = 0;
        self.down = 0;
        self.seen = (0, 0);
        self.by_hand = 0.0;
    }

    /// The counts of shifts up and down for `ControlInput`. `latest` is the car at the end of the last tick, and
    /// `motion` how it moves there.
    pub fn step(&mut self, raw: &RawInput, latest: &Snapshot, motion: &Motion, dt: f64) -> (u32, u32) {
        let now = (raw.shift_up, raw.shift_down);
        self.by_hand = if now != self.seen { BY_HAND } else { (self.by_hand - dt).max(0.0) };
        self.seen = now;
        if raw.is_automatic && self.by_hand <= 0.0 {
            let way = self.due(raw, latest, motion);
            if way > 0 {
                self.up = self.up.wrapping_add(1);
            } else if way < 0 {
                self.down = self.down.wrapping_add(1);
            }
        }
        (raw.shift_up.wrapping_add(self.up), raw.shift_down.wrapping_add(self.down))
    }

    /// 1 to shift up now, -1 down, and 0 neither. Neutral and reverse are the driver's.
    fn due(&self, raw: &RawInput, latest: &Snapshot, motion: &Motion) -> i32 {
        if latest.gear < 1 || latest.next_gear != latest.gear {
            return 0;
        }
        let gear = (latest.gear - 1) as usize;
        let is_pulling = raw.throttle > PRESSED && !(raw.brake > PRESSED);
        if is_pulling && gear < self.up_speeds.len() {
            let up = self.up_speeds[gear];
            if latest.engine_speed >= up && self.turned_by_road(gear, motion) >= KEEPS_UP * up {
                return 1;
            }
        }
        if gear >= 1 && gear <= self.up_speeds.len() {
            if self.turned_by_road(gear - 1, motion) < SHIFT_DOWN * self.up_speeds[gear - 1] {
                return -1;
            }
        }
        0
    }

    /// How fast the engine would turn in this gear, from 0 on, if the driven wheels rolled, in rad/s. That holds also
    /// for wheels that lock or spin.
    fn turned_by_road(&self, gear: usize, motion: &Motion) -> f64 {
        if gear < self.ratios.len() { math::divide_or(motion.forward, self.radius, 0.0) * self.ratios[gear] } else { 0.0 }
    }
}
