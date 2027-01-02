//! The steering wheel on the car's thread. It puts hands and feet into the orders just before each tick, and gives the
//! wheel its force. `game/wheel/seat` has the last word on that. This only tells it whether the car drives.

use input::{Hands, Rig, RigReader};
use tb_types::{RawInput, Source};
use wheel::{Outcome, Steering};
use wheel_seat::{Bench, Feel, Fitting, Line, Seat, Status};

use super::engine::Orders;

/// The main thread gives orders in every frame. If it hasn't for so long, in us, nobody could pause the game, and the
/// force falls.
const SILENCE: u64 = 500_000;
/// How often to look while the motor is tested, in us.
const TESTING: u64 = 1000;

/// What the main thread wants with the wheel.
pub(super) enum WheelOrder {
    /// `None` is no wheel. The last one says that the rim ran away before.
    Fit(Option<Fitting>, Option<RigReader>, bool),
    Test { rig: Rig, base: f64 },
}

/// How the wheel does, for whoever reads the session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelNow {
    /// Where hands and feet are, or were when the devices last told.
    pub hands: Hands,
    /// The car's share of its lock by them, -1 to 1.
    pub steering: f64,
    pub status: Status,
    /// For the next session's `fit_wheel`, so that a pedal that is down needn't be let go first.
    pub reader: RigReader,
}

/// The test of the motor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestNow {
    pub outcome: Outcome,
    /// 0 to 1.
    pub progress: f64,
}

/// The car, as the wheel has to know it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct CarNow {
    pub(super) steering: Steering,
    /// As in its snapshot.
    pub(super) epoch: u64,
    /// `None` if the player doesn't drive it now, whatever the reason.
    pub(super) feel: Option<Feel>,
}

enum Job {
    /// The line is left alone.
    Nothing,
    Drive { seat: Seat, fitting: Fitting, hands: Hands },
    Test(Bench),
}

pub(super) struct Cockpit<L> {
    line: L,
    job: Job,
    /// Of the car that the seat was made for.
    steering: Steering,
    epoch: u64,
    /// The rim ran away from its push. It outlasts the seat, since the player changes a setting or pulls the plug without
    /// a thought of that. Only the player's wish or a passed test of the motor ends it.
    pub(super) is_locked: bool,
    /// The count of the main thread's orders, and when it last changed.
    heard: u32,
    heard_at: u64,
}

const LET_GO: Hands = Hands { angle: 0.0, throttle: 0.0, brake: 0.0, brake_way: 0.0 };

impl<L: Line> Cockpit<L> {
    pub(super) fn new(line: L, car: &CarNow, now: u64) -> Cockpit<L> {
        Cockpit { line, job: Job::Nothing, steering: car.steering, epoch: car.epoch, is_locked: false, heard: 0, heard_at: now }
    }

    /// Before each turn of the engine, with its orders and its car. `now` is in us.
    pub(super) fn turn(&mut self, orders: &mut Orders, car: &CarNow, now: u64) {
        if orders.count != self.heard {
            self.heard = orders.count;
            self.heard_at = now;
        }
        let is_heard = now.saturating_sub(self.heard_at) < SILENCE;
        match orders.wheel.take() {
            Some(WheelOrder::Fit(fitting, before, was_locked)) => {
                self.is_locked = self.is_locked || was_locked;
                match fitting {
                    Some(fitting) => self.fit(fitting, before, car),
                    None => self.leave(),
                }
            }
            Some(WheelOrder::Test { rig, base }) => {
                self.leave();
                if let Some(bench) = Bench::new(&rig, base) {
                    self.job = Job::Test(bench);
                }
            }
            None => {}
        }
        if car.steering != self.steering {
            self.steering = car.steering;
            if let Job::Drive { fitting, .. } = &self.job {
                self.fit(*fitting, None, car);
            }
        }
        let has_jumped = car.epoch != self.epoch;
        self.epoch = car.epoch;

        match &mut self.job {
            Job::Nothing => self.is_locked = self.is_locked && !orders.wants_force,
            Job::Drive { seat, hands, .. } => {
                if has_jumped {
                    seat.jump();
                }
                if orders.wants_force {
                    seat.unlock();
                }
                let is_used = orders.raw.source == Source::Wheel;
                let is_driving = is_used && is_heard && !orders.is_paused && car.feel.is_some();
                let feel = car.feel.unwrap_or(Feel { rack_force: 0.0, speed: 0.0 });
                *hands = match seat.turn(&mut self.line, &feel, is_driving, now) {
                    Ok(hands) => hands,
                    // Until the game pauses, the car goes on around its bend and neither brakes nor speeds up.
                    Err(_) => Hands { angle: hands.angle, ..LET_GO },
                };
                self.is_locked = seat.is_locked();
                if is_used {
                    let Hands { throttle, brake, .. } = *hands;
                    orders.raw = RawInput { steering: seat.steering(hands), throttle, brake, ..orders.raw };
                }
            }
            // The car stands still for it, and somebody has to be there who can stop it.
            Job::Test(bench) => {
                bench.turn(&mut self.line, orders.is_paused && is_heard, now);
                if matches!(bench.outcome(), Outcome::Found(_)) || orders.wants_force {
                    self.is_locked = false;
                }
            }
        }
    }

    /// With another fitting for the same devices, it begins without a force, but knows where the feet are.
    fn fit(&mut self, fitting: Fitting, before: Option<RigReader>, car: &CarNow) {
        let (own, hands) = match &self.job {
            Job::Drive { seat, hands, .. } => (Some(*seat.reader()), *hands),
            _ => (None, LET_GO),
        };
        self.leave();
        if let Some(mut seat) = Seat::new(&fitting, &car.steering, own.or(before).as_ref()) {
            if self.is_locked {
                seat.lock();
            }
            self.job = Job::Drive { seat, fitting, hands };
        }
    }

    /// Lets go of the wheel at once.
    pub(super) fn leave(&mut self) {
        if !matches!(self.job, Job::Nothing) {
            self.job = Job::Nothing;
            let _ = self.line.swap(0.0);
        }
    }

    /// When to call `turn` again at the latest.
    pub(super) fn next_turn(&self, now: u64) -> u64 {
        if matches!(self.job, Job::Test(_)) { now + TESTING } else { u64::MAX }
    }

    pub(super) fn wheel(&self) -> Option<WheelNow> {
        let Job::Drive { seat, hands, .. } = &self.job else { return None };
        Some(WheelNow { hands: *hands, steering: seat.steering(hands), status: seat.status(), reader: *seat.reader() })
    }

    pub(super) fn test(&self) -> Option<TestNow> {
        let Job::Test(bench) = &self.job else { return None };
        Some(TestNow { outcome: bench.outcome(), progress: bench.progress() })
    }
}
