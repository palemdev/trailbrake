//! The driver's seat with a steering wheel: once a tick it takes where hands and feet are, and gives the wheel its force.
//!
//! It is the one place that decides whether there may be a force. There is none unless the setup has found out which way
//! the motor turns, the game says that the car drives by this wheel, and the device answers. Whatever ends one of these
//! lets the force go within a tenth of a second, and it comes back slowly.
//!
//! Time is the clock's, and not counted in ticks: a game that was held up steps several at once.

mod bench;
#[cfg(test)]
mod tests;

pub use bench::Bench;

use input::{Hands, Lost, Rig, RigReader};
use math::clamp_finite;
use tb_types::AllWheelAxes;
use wheel::{level, steering, Found, Rim, Steering, Tuning};
use wheel_limit::{Limiter, Phase, FALL};

/// The backend lets go of a force that nobody renews for so long, in ms. After such a gap it has to begin from nothing.
const GAP: u64 = 50;
/// The motor sees only the last of the steps that are made up for after a delay. So the force changes by at most as much as
/// in so many ms, however late it is. Its way to nothing isn't held up.
const CATCH_UP: u64 = 2;
/// Between two looks at the rim, in us. Less than this says nothing about its rate.
const LEAST_LOOK: u64 = 500;

/// The way to the devices. `()` is none.
pub trait Line {
    /// Gives the motor this share of its strength, -1 to 1, and takes where all axes are. `None` if it doesn't work.
    fn swap(&mut self, level: f64) -> Option<AllWheelAxes>;
}

impl Line for () {
    fn swap(&mut self, _level: f64) -> Option<AllWheelAxes> {
        None
    }
}

/// All that the setup found out and the player chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitting {
    pub rig: Rig,
    /// Its `inertia` and `delay` count only without a `motor`, and then nothing pushes.
    pub tuning: Tuning,
    /// `None` until the motor has passed its test, and then there is no force.
    pub motor: Option<Found>,
}

impl Fitting {
    /// With what the test of the motor has found.
    pub fn tuned(&self) -> Tuning {
        let tuning = match self.motor {
            Some(found) => Tuning { inertia: found.inertia, delay: found.delay, ..self.tuning },
            None => Tuning { strength: 0.0, ..self.tuning },
        };
        tuning.checked()
    }

    /// The most that the motor may get, 0 to 1, for the backend, which checks it once more.
    pub fn most(&self) -> f64 {
        let tuning = self.tuned();
        if self.motor.is_none() { 0.0 } else { level(tuning.most(), tuning.base, false) }
    }
}

/// What the car does to the rim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// In the steering rack, in N, as `Snapshot::rack_force`.
    pub rack_force: f64,
    /// In m/s.
    pub speed: f64,
}

/// For the display and the report.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub phase: Phase,
    /// In N m, positive to the left.
    pub torque: f64,
    /// The most that it may be.
    pub most: f64,
    /// The car wants more than that.
    pub is_at_limit: bool,
    pub lost: Option<Lost>,
    /// How many ms there was a force, and in how many of them it was at the limit.
    pub pushed: u64,
    pub at_limit: u64,
    /// How often the rim ran away from its push.
    pub locks: u64,
}

pub struct Seat {
    reader: RigReader,
    tuning: Tuning,
    is_reversed: bool,
    has_motor: bool,
    rim: Rim,
    limiter: Limiter,
    /// When the limiter was last asked and the rim last looked at, in us.
    asked: Option<u64>,
    looked: Option<u64>,
    /// In mN m.
    given: i32,
    was_locked: bool,
    hands: Result<Hands, Lost>,
    status: Status,
}

impl Seat {
    /// `None` if the rig isn't valid. The first hands are off everything. `before` is what read the same devices up to now.
    pub fn new(fitting: &Fitting, car: &Steering, before: Option<&RigReader>) -> Option<Seat> {
        let reader = RigReader::after(&fitting.rig, before)?;
        let tuning = fitting.tuned();
        let has_motor = fitting.motor.is_some();
        let most = if has_motor { tuning.most() } else { 0.0 };
        Some(Seat {
            reader,
            tuning,
            is_reversed: fitting.motor.map_or(false, |found| found.is_reversed),
            has_motor,
            rim: Rim::new(&tuning, car),
            limiter: Limiter::new(milli(most)),
            asked: None,
            looked: None,
            given: 0,
            was_locked: false,
            hands: Ok(Hands { angle: 0.0, throttle: 0.0, brake: 0.0, brake_way: 0.0 }),
            status: Status {
                phase: Phase::Off,
                torque: 0.0,
                most,
                is_at_limit: false,
                lost: None,
                pushed: 0,
                at_limit: 0,
                locks: 0,
            },
        })
    }

    /// Call it before each tick with the car's last one, and also while the car doesn't drive. `now` is in us.
    /// `is_driving` says that the car runs, and by this wheel. What it gives is where hands and feet are now.
    pub fn turn(&mut self, line: &mut impl Line, feel: &Feel, is_driving: bool, now: u64) -> Result<Hands, Lost> {
        let may = is_driving && self.has_motor && self.hands.is_ok();
        self.push(feel, may, now);
        let level = level(self.given as f64 * 1e-3, self.tuning.base, self.is_reversed);
        self.hands = match line.swap(level) {
            Some(all) => self.reader.read(&all),
            // Without a way there, it is as if the wheel were gone.
            None => self.reader.read(&AllWheelAxes::NONE),
        };
        match self.hands {
            Ok(hands) => self.look(hands.angle, now),
            Err(_) => {
                self.rim.forget();
                self.looked = None;
            }
        }
        self.status.lost = self.hands.err();
        self.hands
    }

    /// The car's share of its steering lock, -1 to 1, by these hands.
    pub fn steering(&self, hands: &Hands) -> f64 {
        steering(hands.angle, self.tuning.half_range)
    }

    /// The car was put somewhere else. The force falls at once, and comes back slowly.
    pub fn jump(&mut self) {
        self.let_go();
    }

    /// The player wants the force again after the rim ran away.
    pub fn unlock(&mut self) {
        self.limiter.unlock();
    }

    /// It ran away before, in a seat that this one takes the place of. Only `unlock` ends that.
    pub fn lock(&mut self) {
        self.limiter.lock();
        self.was_locked = true;
        self.status.phase = Phase::Locked;
    }

    pub fn is_locked(&self) -> bool {
        self.limiter.phase() == Phase::Locked
    }

    pub fn reader(&self) -> &RigReader {
        &self.reader
    }

    pub fn status(&self) -> Status {
        self.status
    }

    fn let_go(&mut self) {
        for _ in 0..FALL {
            self.given = self.limiter.next(0, 0, 0, false);
        }
    }

    fn look(&mut self, angle: f64, now: u64) {
        match self.looked {
            Some(before) if now < before.saturating_add(LEAST_LOOK) => {}
            Some(before) => {
                self.rim.see(angle, (now - before) as f64 * 1e-6);
                self.looked = Some(now);
            }
            None => {
                self.rim.see(angle, 1e-3);
                self.looked = Some(now);
            }
        }
    }

    fn push(&mut self, feel: &Feel, may: bool, now: u64) {
        let mut since = match self.asked {
            Some(before) => now.saturating_sub(before) / 1000,
            None => 1,
        };
        if since == 0 {
            return;
        }
        // The rest of a ms counts next time, so that the limiter's time is the clock's.
        self.asked = Some(self.asked.map_or(now, |before| before + since * 1000));
        if since > GAP {
            self.let_go();
            self.rim.forget();
            self.looked = None;
            self.asked = Some(now);
            since = 1;
        }
        self.rim.roll(feel.rack_force, since as f64 * 1e-3);
        let push = self.rim.push(feel.rack_force, feel.speed);
        let (wanted, telling) = (milli(push.torque), milli(push.force));
        let rate = clamp_finite(self.rim.rate().to_degrees(), -1e6, 1e6) as i32;
        for i in 0..since {
            let wanted = if i + CATCH_UP < since { self.given } else { wanted };
            self.given = self.limiter.next(wanted, telling, rate, may);
        }

        let phase = self.limiter.phase();
        let is_at_limit = phase == Phase::On && push.torque.abs() > self.status.most;
        if self.given != 0 {
            self.status.pushed += since;
            if is_at_limit {
                self.status.at_limit += since;
            }
        }
        let is_locked = phase == Phase::Locked;
        if is_locked && !self.was_locked {
            self.status.locks += 1;
        }
        self.was_locked = is_locked;
        self.status.phase = phase;
        self.status.torque = self.given as f64 * 1e-3;
        self.status.is_at_limit = is_at_limit;
    }
}

/// From N m to mN m.
fn milli(torque: f64) -> i32 {
    clamp_finite(torque * 1e3, -1e6, 1e6) as i32
}
