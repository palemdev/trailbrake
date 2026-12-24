//! One driver of the computer: follows its plan, brakes for others, and knows when it is stuck.

use driver::{Driver, Hands, Limits, Mode, Plan};
use math::{vec3, Vec3};
use race::{Digest, Fate, Order, Runner, Wish};
use tb_types::{Aids, ControlInput, DT};

use super::circuit::Circuit;
use super::sights::Sight;
use super::{LENGTH, WIDTH};

/// How far ahead others count, in m.
const FAR: f64 = 90.0;
/// How hard a follower counts on braking in m/s^2, and what it keeps from the car ahead, in m and in s.
const FOLLOW_BRAKES: f64 = 5.0;
const FOLLOW_GAP: f64 = 0.9;
const FOLLOW_TIME: f64 = 0.3;
/// The brake for each m/s that it is too quick. With half as much it hit cars that braked fully, at up to 5 m/s.
const FOLLOW_GAIN: f64 = 0.7;
/// Whoever drives close ahead comes onto the line too, as from the other side of the grid. In m/s and m.
const MERGING_SPEED: f64 = 2.0;
const MERGING_GAP: f64 = 20.0;
/// It goes backwards only with so much room behind it, in m, and a car's width and some more to the side.
const ROOM_BEHIND: f64 = 10.0;
/// Who gets no further than this in m for so many ticks is stuck, and so is who lies on the roof for so long.
const STUCK_WAY: f64 = 5.0;
const STUCK_TIME: u64 = 10_000;
/// So often in a race it is put back. After that it is out.
const MOST_RETURNS: u32 = 3;

pub(super) struct Pilot {
    driver: Driver,
    plan: Plan,
    /// For the time after the finish.
    slow: Plan,
    /// Where it was in the world when it last got on, and since how many ticks that is.
    anchor: Vec3,
    stuck: u64,
    returns: u32,
    epoch: u64,
}

/// What it goes by in a tick.
pub(super) struct View<'a> {
    pub(super) circuit: &'a Circuit,
    pub(super) runner: &'a Runner,
    pub(super) has_rolled_over: bool,
    /// Of the other cars that are on the road.
    pub(super) others: &'a [Sight],
}

impl Pilot {
    pub(super) fn new(circuit: &Circuit, car: &sim::Car, limits: &Limits, share: f64, slow: f64) -> Pilot {
        Pilot {
            driver: Driver::new(limits, &sim::info(car), Hands::QUICK, DT),
            plan: circuit.plan(limits, share),
            slow: circuit.plan(limits, slow),
            anchor: math::ZERO,
            stuck: 0,
            returns: 0,
            epoch: u64::MAX,
        }
    }

    /// The person's hands are off the wheel now, and this was their last input.
    pub(super) fn take_over(&mut self, given: &ControlInput) {
        self.driver.take_over(given);
    }

    /// For a car on the road that isn't held.
    pub(super) fn order(&mut self, view: &View<'_>) -> Order {
        let snapshot = view.runner.snapshot();
        let is_home = matches!(view.runner.fate(), Fate::Finished(_));
        if self.epoch != snapshot.epoch {
            (self.epoch, self.anchor, self.stuck) = (snapshot.epoch, snapshot.body.position, 0);
        }
        let speed = snapshot.body.velocity.length();
        let Look { most, is_blocked_behind } = look(view, speed);
        if most < 0.5 || is_blocked_behind {
            self.driver.wait();
        }
        let mut input = self.driver.drive(if is_home { &self.slow } else { &self.plan }, snapshot);
        // Backwards, the car ahead is no reason to brake.
        if self.driver.mode() != Mode::Reversing {
            let over = speed - most;
            if over > -0.3 {
                input.throttle = 0.0;
            }
            if over > 0.0 {
                input.brake = input.brake.max((FOLLOW_GAIN * over).min(1.0));
            }
            if most <= 0.0 {
                input.brake = input.brake.max(0.3);
            }
        }
        input.aids = Aids::ALL;
        Order { input, wish: self.wish(view, most < 0.5, is_home) }
    }

    fn wish(&mut self, view: &View<'_>, is_queueing: bool, is_home: bool) -> Wish {
        let position = view.runner.snapshot().body.position;
        let moved = vec3(position.x - self.anchor.x, position.y - self.anchor.y, 0.0).length();
        let gets_on = moved > STUCK_WAY || is_queueing;
        if gets_on && !view.has_rolled_over {
            (self.anchor, self.stuck) = (position, 0);
            return Wish::None;
        }
        self.stuck += 1;
        if self.stuck < STUCK_TIME {
            return Wish::None;
        }
        self.stuck = 0;
        if is_home || self.returns == MOST_RETURNS {
            return Wish::Leave;
        }
        self.returns += 1;
        Wish::PutBack
    }

    pub(super) fn add_to(&self, digest: &mut Digest) {
        self.driver.memory().iter().for_each(|word| digest.add(*word));
        [self.anchor.x, self.anchor.y].iter().for_each(|number| digest.add_float(*number));
        [self.stuck, self.returns as u64, self.epoch].iter().for_each(|word| digest.add(*word));
    }
}

struct Look {
    /// The most speed in m/s that keeps it behind whoever is ahead, or a very great one.
    most: f64,
    is_blocked_behind: bool,
}

fn look(view: &View<'_>, speed: f64) -> Look {
    let mut look = Look { most: f64::MAX, is_blocked_behind: false };
    let Some(own) = view.runner.place() else { return look };
    for other in view.others {
        let gap = view.circuit.between(own.distance, other.distance);
        let aside = (other.offset - own.offset).abs();
        if gap <= 0.0 {
            look.is_blocked_behind |= gap > -(LENGTH + ROOM_BEHIND) && aside < WIDTH + 1.0;
            continue;
        }
        if gap > FAR {
            continue;
        }
        let its_speed = other.speed.max(0.0);
        if gap < LENGTH && aside > 0.8 * WIDTH {
            // Beside each other. Both want onto the same line, so the one that is behind gives way.
            if aside < WIDTH + 1.0 && gap > 0.1 {
                look.most = look.most.min((its_speed - 3.0).max(0.0));
            }
            continue;
        }
        // This car will be on its line when it gets there. Close by, it is still where it is.
        let its = view.circuit.offset(other.distance.rem_euclid(view.circuit.track().info().length));
        let there = (other.offset - its).abs();
        let is_coming = its_speed > MERGING_SPEED && gap < MERGING_GAP;
        if is_coming || (if gap < 10.0 { there.min(aside) } else { there }) < WIDTH + 0.2 {
            look.most = look.most.min(follow(gap, its_speed, speed));
        }
    }
    look
}

/// The most speed behind a car with this speed, whose middle is `gap` m ahead.
fn follow(gap: f64, speed: f64, own: f64) -> f64 {
    let room = gap - LENGTH - FOLLOW_GAP - FOLLOW_TIME * own;
    if room > 0.0 { (speed * speed + 2.0 * FOLLOW_BRAKES * room).sqrt() } else { (speed + 1.5 * room).max(0.0) }
}
