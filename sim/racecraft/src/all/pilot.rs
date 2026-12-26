//! One driver of the computer: races by its plan and by what the others do, and knows when it is stuck.

use driver::{Driver, Hands, Limits, Mode, Plan};
use math::{clamp, vec3, Vec3};
use race::{Dice, Digest, Fate, Order, Runner, Wish, MOST_CARS};
use tb_types::{Aids, ControlInput, DT};

use super::circuit::{Circuit, TARGETS};
use super::field_of::{LEAST_SHARE, MOST_SHARE, SPREAD};
use super::future::{Future, Rival};
use super::sights::Sight;
use super::ways::{Book, Desk, Situation, Way};
use super::{follow, LENGTH, WIDTH};

/// So many ticks lie between two decisions of a driver.
pub(super) const THINKS: u64 = 100;
/// How far ahead and behind others count, in m.
const FAR: f64 = 120.0;
const FAR_BEHIND: f64 = 25.0;
/// The brake for each m/s that it is too quick. With half as much it hit cars that braked fully, at up to 5 m/s.
const FOLLOW_GAIN: f64 = 0.7;
/// Beside another car, it gives way if less than this will be between their sides, in m.
const TOO_NEAR: f64 = 0.25;
/// Behind another car, it looks at so many steps of 0.2 s ahead, and this is close in m.
const CLOSE: f64 = 12.0;
const TURNS_IN: usize = 12;
/// It goes backwards only with so much room behind it, in m, and a car's width and some more to the side.
const ROOM_BEHIND: f64 = 10.0;
/// Who gets no further than this in m for so many ticks is stuck, and so is who lies on the roof for so long.
const STUCK_WAY: f64 = 5.0;
const STUCK_TIME: u64 = 10_000;
/// So often in a race it is put back. After that it is out.
const MOST_RETURNS: u32 = 3;
/// Nobody drives each bend equally well: from one stretch of so many m to the next, the share of the grip differs by up
/// to so much from the driver's own.
const STRETCH: f64 = 150.0;
const VARIATION: f64 = 0.015;
/// At the start it holds the throttle down up to this speed in m/s, which is past the first shift, as a person does. A
/// tenth of a second there decides who is beside whom at the first bend. If it isn't that quick after so many ticks, somebody is in its way.
const LAUNCHED: f64 = 20.0;
const LAUNCH_TIME: u64 = 5_000;
/// So many ticks after the lights the driver of strength 0 gets away. All of a field of strength 100 are on time.
const LATEST: f64 = 200.0;
/// Of its grip, for the time after the finish.
const SLOW: f64 = 0.7;

pub(super) struct Pilot {
    driver: Driver,
    limits: Limits,
    /// Of the grip that practice has found.
    pub(super) share: f64,
    seed: u64,
    lap: Plan,
    caps: Vec<Vec<f64>>,
    pub(super) way: Way,
    /// For `way`, and good only for some seconds ahead.
    plan: Plan,
    /// Where it was in the world when it last got on, and since how many ticks that is.
    anchor: Vec3,
    stuck: u64,
    returns: u32,
    epoch: u64,
    /// It is getting away from the grid.
    is_launching: bool,
}

/// What it goes by in a tick.
pub(super) struct View<'a> {
    pub(super) circuit: &'a Circuit,
    pub(super) tick: u64,
    /// In ticks since the lights went out.
    pub(super) time: u64,
    /// Its own place among the cars.
    pub(super) seat: usize,
    pub(super) runner: &'a Runner,
    pub(super) has_rolled_over: bool,
    /// The share of the drag that it feels.
    pub(super) air: f64,
    /// Of all cars. Those that aren't on the road have no sight.
    pub(super) sights: &'a [Option<Sight>],
    pub(super) futures: &'a [Future],
}

impl Pilot {
    /// `share` is of the grip that practice has found.
    pub(super) fn new(circuit: &Circuit, car: &sim::Car, limits: &Limits, share: f64, seed: u64) -> Pilot {
        let lap = circuit.plan(limits, share);
        Pilot {
            driver: Driver::new(limits, &sim::info(car), Hands::QUICK, DT),
            share,
            seed,
            plan: lap.clone(),
            lap,
            caps: circuit.caps(share),
            way: Way::along(circuit, 0),
            limits: limits.clone(),
            anchor: math::ZERO,
            stuck: 0,
            returns: 0,
            epoch: u64::MAX,
            is_launching: true,
        }
    }

    /// The person's hands are off the wheel now, and this was their last input.
    pub(super) fn take_over(&mut self, given: &ControlInput) {
        self.driver.take_over(given);
        self.is_launching = false;
    }

    /// The way that it is on.
    pub(super) fn target(&self) -> usize {
        self.way.target
    }

    /// For a car on the road that isn't held. Whenever it has decided something, it also says what it is up to.
    pub(super) fn order(&mut self, view: &View<'_>, desk: &mut Desk) -> (Order, Option<Future>) {
        let snapshot = view.runner.snapshot();
        let is_home = matches!(view.runner.fate(), Fate::Finished(_));
        let is_new = self.epoch != snapshot.epoch;
        if is_new {
            // Whoever is put back doesn't start from the grid.
            self.is_launching &= self.epoch == u64::MAX;
            (self.epoch, self.anchor, self.stuck) = (snapshot.epoch, snapshot.body.position, 0);
        }
        let speed = snapshot.body.velocity.length();
        let nobody = Rival { gap: 0.0, offset: 0.0, speed: 0.0, future: &view.futures[0], age: 0.0 };
        let mut rivals = [nobody; MOST_CARS];
        let mut count = 0;
        if let Some(own) = view.runner.place() {
            for (seat, sight) in view.sights.iter().enumerate() {
                let Some(sight) = sight else { continue };
                let gap = view.circuit.between(own.distance, sight.distance);
                if seat != view.seat && gap < FAR && gap > -FAR_BEHIND {
                    rivals[count] = Rival::of(sight, gap, &view.futures[seat], view.tick);
                    count += 1;
                }
            }
        }
        let rivals = &rivals[..count];

        let mut future = None;
        if let Some(own) = view.runner.place() {
            if is_new {
                self.begin(view.circuit, own.distance, own.offset);
            }
            self.way.left -= speed * DT;
            // Also after the start, or all of them would decide in the tick in which the lights go out.
            if view.tick % THINKS == view.seat as u64 * THINKS / view.futures.len() as u64 {
                let situation = Situation {
                    tick: view.tick,
                    distance: own.distance,
                    offset: own.offset,
                    speed,
                    gear: snapshot.gear.max(1) as usize - 1,
                    air: view.air,
                    share: self.share_at(view.runner) * if is_home { SLOW } else { 1.0 },
                    rivals,
                };
                let book = Book { circuit: view.circuit, limits: &self.limits, lap: &self.lap, caps: &self.caps };
                future = Some(desk.choose(&book, &situation, &mut self.way, &mut self.plan));
            }
        }
        let own_future = future.as_ref().unwrap_or(&view.futures[view.seat]);
        let Look { most, is_blocked_behind } = look(view, rivals, speed, &self.way.offsets, own_future);
        if most < 0.5 || is_blocked_behind {
            self.driver.wait();
        }
        let mut input = self.driver.drive(&self.plan, snapshot);
        self.is_launching &= speed < LAUNCHED && view.time < LAUNCH_TIME;
        if self.is_launching {
            (input.throttle, input.brake) = if view.time < delay(self.share) { (0.0, 1.0) } else { (1.0, 0.0) };
        }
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
        (Order { input, wish: self.wish(view, most < 0.5, is_home) }, future)
    }

    /// As if it had been stuck here for nearly long enough.
    #[cfg(test)]
    pub(super) fn hold_at(&mut self, position: Vec3) {
        (self.stuck, self.anchor) = (STUCK_TIME - 1, position);
    }

    #[cfg(test)]
    pub(super) fn is_launching(&self) -> bool {
        self.is_launching
    }

    /// It defends on this lane.
    #[cfg(test)]
    pub(super) fn guard(&mut self) {
        self.way.guard = Some((2, 40));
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
        [self.stuck, self.returns as u64, self.epoch, self.is_launching as u64].iter().for_each(|word| digest.add(*word));
        digest.add(self.way.target as u64);
        digest.add_float(self.way.left);
        digest.add(self.way.guard.map_or(0, |(lane, station)| 1 + lane as u64 + ((station as u64) << 8)));
        self.way.offsets.iter().for_each(|offset| digest.add_float(*offset));
        // The rest of a mark follows from these two and the track.
        for mark in &self.plan.marks {
            digest.add_float(mark.offset);
            digest.add_float(mark.speed);
        }
    }

    /// The car stands somewhere else than before. It begins on the way that it is nearest to.
    fn begin(&mut self, circuit: &Circuit, distance: f64, offset: f64) {
        let station = circuit.station(distance);
        let away = |target: usize| (circuit.targets[target][station] - offset).abs();
        let target = (0..TARGETS).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0);
        self.way.target = target;
        self.way.left = 0.0;
        self.way.offsets.copy_from_slice(&circuit.targets[target]);
    }

    /// The share of the grip that it uses here, with tyres like these.
    pub(super) fn share_at(&self, runner: &Runner) -> f64 {
        let wheels = &runner.snapshot().wheels;
        let condition = wheels.iter().fold(1.0_f64, |least, wheel| least.min(wheel.condition));
        let stretch = runner.progress().metres() / STRETCH;
        let of = |stretch: f64| {
            let number = Dice::new(self.seed ^ (stretch as i64 as u64).wrapping_mul(0x2545_f491_4f6c_dd1d)).below(2001);
            number as f64 / 1000.0 - 1.0
        };
        let low = stretch.floor();
        let varied = math::blend(of(low), of(low + 1.0), stretch - low);
        self.share * (1.0 + VARIATION * varied) * clamp(condition, 0.3, 1.0)
    }
}

/// How many ticks after the lights a driver with this share of the grip gets away.
pub(super) fn delay(share: f64) -> u64 {
    let on_time = MOST_SHARE - SPREAD;
    (LATEST * clamp((on_time - share) / (on_time - LEAST_SHARE), 0.0, 1.0)).round() as u64
}

struct Look {
    /// The most speed in m/s that keeps it behind those whose way it would cross, or a very great one.
    most: f64,
    is_blocked_behind: bool,
}

/// `offsets` are where the car goes, and `own` is what it said that it is up to.
fn look(view: &View<'_>, rivals: &[Rival], speed: f64, offsets: &[f64], own: &Future) -> Look {
    let mut look = Look { most: f64::MAX, is_blocked_behind: false };
    let Some(place) = view.runner.place() else { return look };
    let age = view.tick.saturating_sub(own.tick) as f64 * DT;
    let drift = |time: f64| own.at(age + time).1 - own.at(age).1;
    let made = |time: f64| own.at(age + time).0 - own.at(age).0;
    // How far it is off its way, which it comes back to.
    let error = place.offset - offsets[view.circuit.station(place.distance)];
    for rival in rivals {
        let gap = rival.gap;
        let aside = (rival.offset - place.offset).abs();
        if gap <= 0.0 {
            look.is_blocked_behind |= gap > -(LENGTH + ROOM_BEHIND) && aside < WIDTH + 1.0;
            continue;
        }
        let its_speed = rival.speed.max(0.0);
        if gap < 0.6 * LENGTH || (gap < LENGTH && aside > 0.8 * WIDTH) {
            // Beside each other, the one that is behind gives way if they come too near.
            let soon = (rival.offset + rival.drift(0.5) - place.offset - drift(0.5)).abs();
            if gap > 0.1 && soon.min(aside) < WIDTH + TOO_NEAR {
                look.most = look.most.min((its_speed - 3.0).max(0.0));
            }
            continue;
        }
        // Where this car will be across the track when it gets there, and where the other one is then.
        let time = clamp(gap / speed.max(5.0), 0.0, 1.0);
        let mut least = (rival.offset + rival.drift(time) - offsets[view.circuit.station(place.distance + gap)]).abs();
        // One that isn't beside the other yet has to let it turn in: now, if it is close, and when it will be there.
        for step in 0..TURNS_IN + 1 {
            let time = step as f64 * 0.2;
            // Nobody knows whether a stranger goes on braking, so it doesn't count on its own brakes then.
            let made = if rival.future.is_guess { speed * time } else { made(time) };
            if gap < CLOSE && time < 1.3 || rival.after(time).0 - made < LENGTH + 1.0 {
                let there = offsets[view.circuit.station(place.distance + speed * time)] + error;
                least = least.min((rival.offset + rival.drift(time) - there).abs());
            }
        }
        if least < WIDTH + 0.2 + rival.future.wide {
            look.most = look.most.min(follow(gap, its_speed, speed));
        }
    }
    look
}
