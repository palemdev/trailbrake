//! One driver of the computer: races by its plan and by what the others do, and knows when it is stuck.

use driver::{Driver, Hands, Launch, Limits, Mode, Plan};
use math::{clamp, vec3, Vec3};
use race::{Dice, Digest, Fate, Order, Runner, Wish, MOST_CARS};
use tb_types::{Aids, ControlInput, DT};

use super::circuit::{Circuit, TARGETS, WAYS};
use super::field_of::{LEAST_SHARE, MOST_SHARE, SPREAD};
use super::future::{Future, Rival, CRAWLS, LEADS};
use super::sights::Sight;
use super::ways::{Book, Desk, Shortlist, Situation, Way, MOVE_TIMES};
use super::Form;

/// So many ticks lie between two decisions of a driver.
pub(super) const THINKS: u64 = 100;
/// How far ahead and behind others count, in m. Ahead it is for the roadster, and more by `Form::vigour`: a GT3 car met one that
/// came the wrong way too late to get out of its way. `sees` has the whole rule.
const FAR: f64 = 120.0;
const FAR_BEHIND: f64 = 40.0;
/// The same for whoever comes to lap it. That is as far as `COMES` reaches at 80 m/s.
const FAR_BEHIND_BLUE: f64 = 240.0;
/// The brake for each m/s that it is too quick. With half as much it hit cars that braked fully, at up to 5 m/s.
const FOLLOW_GAIN: f64 = 0.7;
/// Beside another car, it gives way if less than this will be between their sides, in m, at one of these times ahead, in s.
/// Then it goes slower than the other one by so much, in m/s. A stranger may cut across the road without looking, and gets
/// clear ahead only if that begins early.
const TOO_NEAR: f64 = 0.25;
const GIVES_WAY: (&[f64], f64) = (&[0.5], 3.0);
const GIVES_WAY_GUESSED: (&[f64], f64) = (&[0.5, 1.0, 1.5, 2.0], 6.0);
/// Beside a racing person with right of way, lift by this much (m/s) only on imminent door-to-door closing.
const GIVES_WAY_RIGHT: f64 = 3.0;
/// Behind another car, it looks at so many steps of 0.2 s ahead, and this is close in m.
const CLOSE: f64 = 12.0;
/// A stranger who comes the wrong way is also close whom it would reach in so many s, if they stood. That counts from bumper
/// to bumper.
const CLOSE_GUESSED: f64 = 0.2;
/// A stranger who goes the same way is close from further away, by the way that they make in so many s. Without that it went
/// for the inside 10 m/s quicker than somebody who came across to the apex and braked: it had 13 m then, and needed 30. At any
/// distance it braked for whoever crawled along the edge, 80 m before it got there.
const CLOSE_SAME_WAY: f64 = 2.0;
/// Somebody close is let in who would turn in within so many s: an opponent, which tells what it is up to, and a stranger.
const TURNS_IN_TOLD: f64 = 1.3;
pub(super) const TURNS_IN_GUESSED: f64 = 1.7;
/// Behind a stranger in a bend, it keeps so many s more for the whole of the brakes that the bend takes. Both brake as hard
/// as they can then, but the one behind is quicker, so it has less left for it: a tenth less in a bend at 45 m/s.
const BENDS: f64 = 0.2;
/// So many steps ahead it looks for that, of so many s.
const TURNS_IN: (usize, f64) = (12, 0.2);
/// It goes backwards only with so much room behind it, in m.
const ROOM_BEHIND: f64 = 10.0;
/// Behind it, an opponent that stands needs only so much. A person may set off at any moment.
const STANDS_BEHIND: f64 = 3.0;
const STANDS_BEHIND_GUESSED: f64 = 6.0;
/// But not once it has waited for so many ticks, or it would stand for good before a person who waits politely.
const WAITS_LONG: u64 = 5_000;
/// It counts whoever is less than a car's width and so many m to the side. A person who drives may come across: one was put
/// back 3.7 m to the side, set off, and met it. Whoever stands doesn't count from further away, or both would wait.
const ASIDE_BEHIND: f64 = 1.0;
const ASIDE_BEHIND_GUESSED: f64 = 2.5;
/// Whoever comes up from behind also needs the way that they make in so many s.
const COMES_UP: f64 = 1.5;
/// A car slower than this in m/s stands. Whoever has stood behind one for so many ticks doesn't wait any longer, but goes
/// back a little and round it.
const STANDS: f64 = 0.5;
/// Whoever goes backwards more slowly than this in m/s counts as standing too, or the one behind would close up to them.
/// Whoever is quicker comes the wrong way.
const REVERSES: f64 = 4.0;
/// But not whoever moves across the road more quickly than this, in m/s.
const CROSSES: f64 = 1.0;
const WAITS: u64 = 1_000;
/// Whoever hasn't moved so many ticks after the lights went out stays on the grid.
const STAYS: u64 = 1_000;
/// It goes past a car that stands with so much room between their sides, in m.
const PASSES: f64 = 0.1;
/// Whoever goes back for that goes on until there is so much, in m, or it would soon have to stop again.
const PASSES_WELL: f64 = 0.6;
/// With so much room it needn't go slowly.
const PASSES_FREELY: f64 = 1.5;
/// Behind them it stops so many m earlier than behind others.
const TURNS_OUT: f64 = 9.0;
/// As long as it is slower than this, in m/s.
const SLOW_ROUND: f64 = 8.0;
/// How fast it then is at most, in m/s.
const ROUND_SPEED: f64 = 6.4;
/// It goes back until there are so many m between them, or its way leads round. With 12, it was just too near to turn out.
const GOES_BACK: f64 = 15.0;
/// But at least so many m, if there is room. A few cm often led round it only on paper: it crept forward, was too near again,
/// and took more than 20 s for that at the start.
const GOES_BACK_LEAST: f64 = 3.0;
/// Who gets no further than this in m for so many ticks is stuck, and so is who lies on the roof for so long.
const STUCK_WAY: f64 = 5.0;
const STUCK_TIME: u64 = 10_000;
/// So often in a race it is put back. After that it is out.
const MOST_RETURNS: u32 = 3;
/// Nobody drives each bend equally well: from one stretch of so many m to the next, the share of the grip differs by up
/// to so much from the driver's own.
const STRETCH: f64 = 150.0;
const VARIATION: f64 = 0.015;
/// If it isn't as quick as `Form::launched` after so many ticks, somebody is in its way.
const LAUNCH_TIME: u64 = 5_000;
/// Somebody less than so many m ahead holds it up at the start if they are slower than it is by more than so many m/s.
const HOLDS_UP: (f64, f64) = (40.0, 1.0);
/// Who is at least so many laps further laps it, as in `sim/stewards`.
const LAPS: f64 = 0.5;
/// Somebody comes to lap it if they are less than so many s behind it and quicker than so many m/s. The
/// blue flag comes out only 1.5 s before, which is too late to get off the line. This also counts under a yellow one.
const COMES: (f64, f64) = (3.0, 5.0);
/// It lifts for them until it is slower than this share of their speed, or of its own plan. So it never slows down more and
/// more with somebody who stays behind it.
const LETS_BY: f64 = 0.6;
/// They have to be quicker than it is by its plan, wherever they are. Less than so many s behind it, where they may be held up,
/// it is enough if they are as quick as it is now, less so many m/s. It doesn't lift for whoever it has just passed because
/// they were slow, nor from afar for whoever is only still on a faster stretch.
const AS_QUICK: (f64, f64) = (1.5, 1.0);
/// With somebody else less than so many m behind it, it lifts only once the leader is beside it. The other one would run into
/// it out of its tow.
const TOWED: f64 = 20.0;
/// So many ticks after the lights the driver of strength 0 gets away. All of a field of strength 100 are on time.
const LATEST: f64 = 200.0;
/// Of its grip, for the time after the finish.
const SLOW: f64 = 0.7;

/// For whom an opponent has to be slower than on its way alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Yields {
    Nobody,
    /// The car in this seat, which is beside it.
    Beside(usize),
    /// The car in this seat, which is ahead.
    Behind(usize),
}

/// Why an opponent does what it does, for tools. No decision goes by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reason {
    /// The throttle and the brake that its own way asked for. What it did is in `Contest::orders`.
    pub throttle: f64,
    pub brake: f64,
    /// Who allows it the least speed, and how much in m/s.
    pub yields: Yields,
    pub most: f64,
    /// It is on the way across the road, and it defends.
    pub is_moving: bool,
    pub defends: bool,
    /// The worth in m of each way at the last decision: first the line, then the lanes from right to left, then the dive.
    pub scores: [Option<f64>; WAYS],
}

impl Reason {
    const NONE: Reason = Reason {
        throttle: 0.0,
        brake: 0.0,
        yields: Yields::Nobody,
        most: f64::MAX,
        is_moving: false,
        defends: false,
        scores: [None; WAYS],
    };
}

pub(super) struct Pilot {
    driver: Driver,
    limits: Limits,
    /// Of the grip that practice has found.
    pub(super) share: f64,
    seed: u64,
    pub(super) lap: Plan,
    caps: Vec<Vec<f64>>,
    pub(super) way: Way,
    /// What the first part of a decision has found, until the next tick.
    pub(super) shortlist: Shortlist,
    /// For `way`, and good only for some seconds ahead.
    plan: Plan,
    /// Where it was in the world when it last got on, and since how many ticks that is.
    anchor: Vec3,
    stuck: u64,
    /// For so many ticks it has stood behind somebody who stands.
    behind: u64,
    /// It makes room to get round them.
    pub(super) goes_back: bool,
    /// Where it began to.
    pub(super) began_back: f64,
    returns: u32,
    epoch: u64,
    /// It is getting away from the grid.
    is_launching: bool,
    reason: Reason,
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
    /// With the rules on, who laps whom counts, by the progress of these.
    pub(super) lapping: Option<&'a [Runner]>,
}

impl View<'_> {
    /// Whether that car still races and is about a lap further, as for the blue flag, and whether it is about a lap behind.
    fn laps(&self, seat: usize) -> (bool, bool) {
        let Some(runners) = self.lapping else { return (false, false) };
        let of = |runner: &Runner| (runner.fate() == Fate::Racing).then(|| runner.progress().metres());
        laps(of(self.runner), of(&runners[seat]), self.circuit.track().info().length)
    }
}

/// Of two cars and how far they have come in m, if they still race: whether the other one laps this one, and is lapped by it.
pub(super) fn laps(own: Option<f64>, its: Option<f64>, length: f64) -> (bool, bool) {
    let (Some(own), Some(its)) = (own, its) else { return (false, false) };
    (its - own >= LAPS * length, own - its >= LAPS * length)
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
            shortlist: Shortlist::None,
            limits: limits.clone(),
            anchor: math::ZERO,
            stuck: 0,
            behind: 0,
            goes_back: false,
            began_back: 0.0,
            returns: 0,
            epoch: u64::MAX,
            is_launching: true,
            reason: Reason::NONE,
        }
    }

    /// The person's hands are off the wheel now, and this was their last input.
    pub(super) fn take_over(&mut self, given: &ControlInput) {
        self.driver.take_over(given);
        self.is_launching = false;
    }

    /// It begins somewhere on the lap, and not on the grid.
    pub(super) fn get_under_way(&mut self) {
        self.is_launching = false;
    }

    /// The way that it is on.
    pub(super) fn target(&self) -> usize {
        self.way.target
    }

    pub(super) fn reason(&self) -> &Reason {
        &self.reason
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
            (self.behind, self.goes_back) = (0, false);
        }
        let speed = snapshot.body.velocity.length();
        let future = &view.futures[0];
        let nobody = Rival {
            gap: 0.0,
            offset: 0.0,
            speed: 0.0,
            aside: 0.0,
            future,
            age: 0.0,
            crawls: false,
            laps: false,
            makes_way: false,
            stands: false,
            reaches: 0.0,
            wide: 0.0,
        };
        let mut rivals = [nobody; MOST_CARS];
        let mut seats = [0; MOST_CARS];
        let mut count = 0;
        if let Some(own) = view.runner.place() {
            for (seat, sight) in view.sights.iter().enumerate() {
                let Some(sight) = sight else { continue };
                let gap = view.circuit.between(own.distance, sight.distance);
                let (laps, makes_way) = view.laps(seat);
                // Before it goes backwards, it looks further.
                let is_far = laps || self.goes_back || self.behind > 0;
                let behind = if is_far { FAR_BEHIND_BLUE } else { FAR_BEHIND };
                if seat != view.seat && gap < sees(&view.circuit.form, speed, sight.speed) && gap > -behind {
                    let is_still = sight.speed < STANDS && !is_wrong_way(sight.speed) && sight.aside.abs() < CROSSES;
                    let stands = speed < SLOW_ROUND && is_still && view.time > STAYS;
                    let reaches = if stands { view.circuit.form.reaches(sight.turned) } else { 0.0 };
                    let future = &view.futures[seat];
                    // Slowly, `reaches` says it.
                    let wide = if stands { future.wide } else { Rival::takes(&view.circuit.form, sight, future) };
                    rivals[count] = Rival { laps, makes_way, stands, reaches, wide, ..Rival::of(sight, gap, future, view.tick) };
                    seats[count] = seat;
                    count += 1;
                }
            }
        }
        let rivals = &rivals[..count];

        let lets_by = view.runner.place().is_some_and(|own| {
            let planned = |ahead: f64| self.lap.marks[view.circuit.station(own.distance + ahead)].speed;
            lets_by(&view.circuit.form, rivals, own.offset, speed, planned)
        });
        let mut future = None;
        if let Some(own) = view.runner.place() {
            if is_new {
                self.begin(view.circuit, own.distance, own.offset);
            }
            self.way.left -= speed * DT;
            // Also after the start, or all of them would decide in the tick in which the lights go out.
            let turn = view.seat as u64 * THINKS / view.futures.len() as u64;
            let (is_first, is_last) = ((view.tick + 1) % THINKS == turn, view.tick % THINKS == turn);
            if is_first || is_last {
                let situation = Situation {
                    tick: view.tick,
                    distance: own.distance,
                    offset: own.offset,
                    speed,
                    aside: snapshot.body.velocity.dot(view.circuit.track().centre(own.distance).left),
                    gear: snapshot.gear.max(1) as usize - 1,
                    air: view.air,
                    share: self.share_at(view.runner) * if is_home { SLOW } else { 1.0 },
                    rivals,
                    is_lapped: is_lapped(rivals),
                    lets_by,
                };
                let book = Book { circuit: view.circuit, limits: &self.limits, lap: &self.lap, caps: &self.caps };
                // The ways that only the first part looked at keep its score.
                let mut before = [None; WAYS];
                if is_first {
                    self.shortlist = desk.shortlist(&book, &situation, &self.way);
                } else {
                    let shortlist = std::mem::replace(&mut self.shortlist, Shortlist::None);
                    if shortlist != Shortlist::None {
                        before = self.reason.scores;
                    }
                    future = Some(desk.choose(&book, &situation, &mut self.way, &mut self.plan, shortlist));
                }
                self.reason.scores = std::array::from_fn(|target| desk.scores[target].or(before[target]));
            }
        }
        let own_future = future.as_ref().unwrap_or(&view.futures[view.seat]);
        let passes = if self.goes_back { PASSES_WELL } else { PASSES };
        let Look { mut most, is_blocked_behind, yields } =
            look(view, rivals, speed, &self.way.offsets, own_future, passes, self.behind >= WAITS_LONG);
        let is_behind_one = matches!(yields, Yields::Behind(rival) | Yields::Beside(rival) if rivals[rival].stands);
        self.behind = match speed < STANDS && is_behind_one {
            true => self.behind + 1,
            // Whoever has waited long goes back in one go.
            false if self.goes_back && self.behind >= WAITS_LONG => self.behind,
            false => 0,
        };
        let room = match yields {
            Yields::Behind(rival) | Yields::Beside(rival) if rivals[rival].stands => {
                rivals[rival].gap - view.circuit.form.length
            }
            _ => f64::MAX,
        };
        let went_back = self.goes_back;
        let distance = view.runner.place().map_or(0.0, |own| own.distance);
        if !went_back {
            self.began_back = distance;
        }
        let is_too_near = went_back && view.circuit.between(distance, self.began_back) < GOES_BACK_LEAST;
        self.goes_back = (went_back || self.behind >= WAITS) && (room < GOES_BACK || is_too_near) && !is_blocked_behind;
        if self.goes_back {
            // In one go: when each of three in a queue stopped and waited in between, it took them 20 s to get apart.
            self.driver.back_off();
            most = 0.0;
            self.is_launching = false;
        }
        let is_queueing = most < 0.5 && !self.goes_back;
        if is_queueing || is_blocked_behind || went_back && !self.goes_back {
            self.driver.wait();
        }
        self.is_launching &= speed < view.circuit.form.launched && view.time < LAUNCH_TIME;
        self.driver.launch(launch(self.is_launching, rivals, speed));
        let mut input = self.driver.drive(&self.plan, snapshot);
        if self.is_launching {
            (input.throttle, input.brake) = if view.time < delay(self.share) { (0.0, 1.0) } else { (1.0, 0.0) };
        }
        let yields = match yields {
            Yields::Nobody => Yields::Nobody,
            Yields::Beside(rival) => Yields::Beside(seats[rival]),
            Yields::Behind(rival) => Yields::Behind(seats[rival]),
        };
        self.reason = Reason {
            throttle: input.throttle,
            brake: input.brake,
            yields,
            most,
            is_moving: self.way.left > 0.0,
            defends: self.way.guard.is_some(),
            ..self.reason
        };
        // Backwards, the car ahead is no reason to brake.
        if self.driver.mode() != Mode::Reversing {
            let over = speed - most;
            if over > -0.3 || lets_by {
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
        (Order { input, wish: self.wish(view, is_queueing, is_home) }, future)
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
        let states = [self.goes_back as u64, self.is_launching as u64];
        [self.stuck, self.behind, self.returns as u64, self.epoch].iter().chain(&states).for_each(|word| digest.add(*word));
        digest.add(self.way.target as u64);
        digest.add_float(self.way.left);
        digest.add_float(if self.goes_back { self.began_back } else { 0.0 });
        digest.add(self.way.guard.map_or(0, |(lane, station)| 1 + lane as u64 + ((station as u64) << 8)));
        let (before, tick) = self.way.before.map_or((0, 0), |(target, tick)| (1 + target as u64, tick));
        let best = if let Shortlist::Best(target) = self.shortlist { 1 + target as u64 } else { 0 };
        [before, tick, best].iter().for_each(|word| digest.add(*word));
        self.way.offsets.iter().for_each(|offset| digest.add_float(*offset));
        // The rest of a mark follows from these two and the track.
        for mark in &self.plan.marks {
            digest.add_float(mark.offset);
            digest.add_float(mark.speed);
        }
    }

    /// The car stands somewhere else than before. It begins on the way that it is nearest to.
    pub(super) fn begin(&mut self, circuit: &Circuit, distance: f64, offset: f64) {
        let station = circuit.station(distance);
        let away = |target: usize| (circuit.targets[target][station] - offset).abs();
        let target = (0..TARGETS).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0);
        self.way.target = target;
        (self.way.left, self.way.before) = (0.0, None);
        self.shortlist = Shortlist::None;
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

/// Whether somebody is about to lap it.
pub(super) fn is_lapped(rivals: &[Rival]) -> bool {
    rivals.iter().any(comes)
}

fn comes(rival: &Rival) -> bool {
    rival.laps && rival.gap < 0.0 && rival.speed > COMES.1 && -rival.gap < COMES.0 * rival.speed
}

/// Whether a car at this offset and speed lifts for somebody who laps it. `planned` is the speed by its own plan, so many m
/// ahead of it or behind.
pub(super) fn lets_by(form: &Form, rivals: &[Rival], offset: f64, speed: f64, planned: impl Fn(f64) -> f64) -> bool {
    let is_towing = rivals.iter().any(|rival| !rival.laps && rival.gap < 0.0 && rival.gap > -TOWED);
    rivals.iter().any(|rival| {
        let is_beside = rival.laps && rival.gap.abs() < form.length && (rival.offset - offset).abs() > 0.5 * form.width;
        let is_held_up = rival.gap > -AS_QUICK.0 * rival.speed && rival.speed > speed - AS_QUICK.1;
        let is_quicker = is_held_up || rival.speed > planned(rival.gap);
        let is_quick = speed > LETS_BY * rival.speed && speed > LETS_BY * planned(0.0);
        (is_beside || comes(rival) && !is_towing) && is_quicker && is_quick
    })
}

pub(super) fn launch(is_launching: bool, rivals: &[Rival], speed: f64) -> Launch {
    let holds_up = |rival: &Rival| rival.gap > 0.0 && rival.gap < HOLDS_UP.0 && rival.speed < speed - HOLDS_UP.1;
    match is_launching {
        false => Launch::Over,
        true if rivals.iter().any(holds_up) => Launch::HeldUp,
        true => Launch::Clear,
    }
}

pub(super) struct Look {
    /// The most speed in m/s that keeps it behind those whose way it would cross, or a very great one.
    pub(super) most: f64,
    is_blocked_behind: bool,
    /// Who allows no more, by their place among the rivals.
    yields: Yields,
}

impl Look {
    fn allow(&mut self, most: f64, yields: Yields) {
        if most < self.most {
            (self.most, self.yields) = (most, yields);
        }
    }
}

/// Whether a car with this speed comes the wrong way. One that stands on its brakes also rolls back by a hair now and then.
pub(super) fn is_wrong_way(speed: f64) -> bool {
    speed < -REVERSES
}

/// How many m ahead a car with this speed sees another one. If that one hardly moves, it has to be able to stop for it, and to
/// go round it with the slowest move across the road. From `FAR`, a roadster at 52 m/s could do neither. The same holds for
/// whoever comes the wrong way, at any speed. Whoever drives is further on by then, and it would only brake too early for them.
/// That is a little short for a car just above `CRAWLS`, but the trials with 6 and 9 m/s had no hits.
pub(super) fn sees(form: &Form, speed: f64, its_speed: f64) -> f64 {
    let far = FAR * form.vigour;
    if its_speed < CRAWLS { far.max(form.last_room(speed, 0.0, 0.0)).max(MOVE_TIMES.1 * speed) } else { far }
}

/// Whether a car `gap` m ahead is so near that it counts where both are across the track. With one that comes the wrong way
/// that is over once they have passed each other: as long as it wasn't, its line to the inside of the next bend counted as
/// their place, so it braked on every way instead of going round them. The two get past each other quickly, so `look`
/// misses nothing between its steps. The plan looks only every 0.6 s, and may miss them in one of its own steps.
pub(super) fn is_near(length: f64, gap: f64, speed: f64, its_speed: f64) -> bool {
    let is_past = is_wrong_way(its_speed) && gap < -(length + 1.0) - TURNS_IN.1 * (speed - its_speed);
    gap < length + 1.0 && !is_past
}

/// From how many m on a stranger is close. Whoever stops for somebody who comes the wrong way is hit all the same, so it goes
/// round them.
pub(super) fn close_guessed(length: f64, speed: f64, its_speed: f64) -> f64 {
    CLOSE.max(length + CLOSE_GUESSED * speed) + CLOSE_SAME_WAY * its_speed.max(0.0)
}

/// So much of its width in m may a car have behind another one and still get past beside it, and so many steps of `TURNS_IN.1` s
/// it looks ahead for that. With its nose beside them already, but behind by more than `LEADS` m, it leaves them so much instead:
/// a touch at the rear wheel turns a car round.
const GRAZES: f64 = 0.15;
const QUARTER: f64 = 0.05;
/// That only counts if it goes at least so many m across towards them itself. Whoever turns in on a car that has its nose
/// inside takes the risk, or no attack ever got through.
const CLOSES: f64 = 0.3;
const RUNS_INTO: usize = 7;

/// Whether a car on its way gets to the back of a person who races or into their rear wheel, and not beside them. `made` is how far it says that it gets.
fn runs_into(
    circuit: &Circuit,
    rival: &Rival,
    distance: f64,
    offsets: &[f64],
    error: f64,
    speed: f64,
    made: &impl Fn(f64) -> f64,
) -> bool {
    let Form { length, width, .. } = circuit.form;
    let mut before = rival.gap;
    let from = offsets[circuit.station(distance)] + error;
    let side = (rival.offset - from).signum();
    for step in 0..RUNS_INTO + 1 {
        let time = step as f64 * TURNS_IN.1;
        let way = made(time).max(0.8 * speed * time);
        let (its, its_offset, _) = rival.after(time);
        let gap = its - way;
        let is_behind = before > LEADS;
        let room = if before > 0.7 * length { -GRAZES } else { QUARTER };
        let offset = offsets[circuit.station(distance + way)] + error * (1.0 - time).max(0.0);
        let closes = before > 0.7 * length || (offset - from) * side > CLOSES;
        if is_behind && closes && gap < length + 1.0 + 0.1 * speed && (its_offset - offset).abs() < width + room {
            return true;
        }
        before = gap;
    }
    false
}

/// `offsets` are where the car goes, and `own` is what it said that it is up to. `has_waited` is for `WAITS_LONG`.
pub(super) fn look(
    view: &View<'_>,
    rivals: &[Rival],
    speed: f64,
    offsets: &[f64],
    own: &Future,
    passes: f64,
    has_waited: bool,
) -> Look {
    let mut look = Look { most: f64::MAX, is_blocked_behind: false, yields: Yields::Nobody };
    let Some(place) = view.runner.place() else { return look };
    let age = view.tick.saturating_sub(own.tick) as f64 * DT;
    let drift = |time: f64| own.at(age + time).1 - own.at(age).1;
    let made = |time: f64| own.at(age + time).0 - own.at(age).0;
    // How far it is off its way, which it comes back to, and how fast it moves across the road.
    let error = place.offset - offsets[view.circuit.station(place.distance)];
    let own_aside = view.runner.snapshot().body.velocity.dot(view.circuit.track().centre(place.distance).left);
    let form = view.circuit.form;
    let Form { length, width, .. } = form;
    for (i, rival) in rivals.iter().enumerate() {
        let gap = rival.gap;
        let aside = (rival.offset - place.offset).abs();
        if gap <= 0.0 {
            let room = match (rival.stands, rival.future.is_guess) {
                (true, false) => STANDS_BEHIND,
                (true, true) if !has_waited => STANDS_BEHIND_GUESSED,
                (true, true) => STANDS_BEHIND,
                _ => ROOM_BEHIND + COMES_UP * rival.speed.max(0.0),
            };
            let beside = if rival.future.is_guess && !rival.stands { ASIDE_BEHIND_GUESSED } else { ASIDE_BEHIND };
            look.is_blocked_behind |= gap > -(length + room) && aside < width + beside;
            continue;
        }
        let its_speed = rival.speed.max(0.0);
        if rival.is_fought() {
            // A person who races gets no room as a present. Who is level with them goes on, and who comes from behind brakes
            // only if it would run into their back or their rear wheel.
            if gap > LEADS && runs_into(view.circuit, rival, place.distance, offsets, error, speed, &made) {
                let lost = view.circuit.brakes_lose(place.distance, speed);
                look.allow(rival.most_behind_fought(&form, lost, speed, 0.0, 0.0), Yields::Behind(i));
            }
            continue;
        }
        if gap < 0.6 * length || (gap < length && aside > 0.8 * width) {
            // Beside each other: with right of way against a racing person, hold line unless they actually steer into us.
            if rival.stands && aside > width + rival.reaches + PASSES {
                continue;
            }
            if rival.is_beside_racing_guess() && aside > width - 0.15 {
                let closing = (rival.offset - place.offset).signum() * (own_aside - rival.aside);
                // Door-to-door beside a racing person: keep our lane and throttle. Only lift for an imminent
                // sideways collision (or an aggressive weaver swerving across at > 1.2 m/s), never for clean
                // 2.0–2.3 m parallel racing.
                if gap > 0.1 {
                    if closing > 1.2 && aside - closing * 0.45 < width + 0.15 {
                        look.allow((its_speed - GIVES_WAY_GUESSED.1).max(0.0), Yields::Beside(i));
                    } else if (closing > 0.6 && aside < width + 0.6 && aside - closing * 0.18 < width - 0.02)
                        || (aside < width - 0.05 && closing > 0.1)
                    {
                        look.allow((its_speed - GIVES_WAY_RIGHT).max(0.0), Yields::Beside(i));
                    }
                }
                continue;
            }
            let (soon, slower) = if rival.future.is_guess { GIVES_WAY_GUESSED } else { GIVES_WAY };
            let apart = |&time: &f64| (rival.offset + rival.drift(time) - place.offset - drift(time)).abs();
            if gap > 0.1 && soon.iter().map(apart).fold(aside, f64::min) < width + TOO_NEAR {
                look.allow((its_speed - slower).max(0.0), Yields::Beside(i));
            }
            continue;
        }
        if rival.stands && rival.is_passed(view.circuit, offsets, place.distance, error, passes) {
            // Slowly if it is narrow, but only once it gets there.
            if !rival.is_passed(view.circuit, offsets, place.distance, error, PASSES_FREELY) {
                let room = (gap - length).max(0.0);
                look.allow((ROUND_SPEED * ROUND_SPEED + 2.0 * form.gentle * room).sqrt(), Yields::Nobody);
            }
            continue;
        }
        // Attacking cleanly on a separate lane into a corner: project both cars along their trajectories and check the
        // first instant our paths laterally overlap. We earn right of way at turn-in only if we are already close enough
        // to arrive alongside smoothly (not dive-bombing from 20 m back at +20 m/s) and they are not cutting directly
        // into our lane right now. If turn-in is still far ahead (`t > 1.2 s`), don't brake early on the approach.
        let racing_guess = rival.is_racing_guess();
        let can_pass = view.circuit.can_pass(place.distance + gap);
        let own_standing = own.way[own.way.len() - 1] == 0.0;
        let horizon = if rival.brakes_hard(0.0) { 1.4 } else { 1.0 };
        let own_at_rival = offsets[view.circuit.station(place.distance + gap)];
        if racing_guess && aside > width + 0.35 && (rival.offset - own_at_rival).abs() > width + 0.35 {
            let dir = (place.offset - rival.offset).signum();
            let straight_cut = view.circuit.bend_at(place.distance + gap) < 0.002
                && (dir * rival.aside > 1.2 || (rival.future.steady.is_none() && dir * rival.drift(1.0) > 1.2));
            if straight_cut && gap > 0.6 * length {
                let mut cuts_across = false;
                for step in 1..=12 {
                    let t = step as f64 * TURNS_IN.1;
                    let step_made = if own_standing { speed * t } else { made(t) };
                    let (its_gap, its_off, _) = rival.after(t);
                    let future_gap = its_gap - step_made;
                    let own_off = offsets[view.circuit.station(place.distance + step_made)] + error;
                    if future_gap > 0.6 * length && (its_off - own_off).abs() < width + 0.25 {
                        cuts_across = true;
                        break;
                    }
                }
                if cuts_across {
                    look.allow(form.follow(gap, its_speed, speed, true), Yields::Behind(i));
                    continue;
                }
            }
            let closing = (place.offset - rival.offset).signum() * rival.aside;
            let cuts_now = (closing > 0.5 && aside - closing * 0.40 < width + 0.25)
                || (closing > 1.2 && aside - closing * 0.60 < width + 0.35);
            if !cuts_now {
                let mut yields_turn_in = false;
                for step in 1..=10 {
                    let t = step as f64 * TURNS_IN.1;
                    if t > horizon {
                        break;
                    }
                    let step_made = if own_standing { speed * t } else { made(t) };
                    let (its_gap, its_off, _) = rival.after(t);
                    let future_gap = its_gap - step_made;
                    let own_off = offsets[view.circuit.station(place.distance + step_made)] + error;
                    if (its_off - own_off).abs() < width + 0.25 {
                        let controlled = gap < length + 6.5 && speed - its_speed < 9.0;
                        if future_gap > 0.65 * length && future_gap < length + 8.0 {
                            yields_turn_in = true;
                            break;
                        }
                        if future_gap > -length && future_gap <= 0.65 * length && !controlled {
                            yields_turn_in = true;
                            break;
                        }
                    }
                }
                if !yields_turn_in {
                    continue;
                }
            }
            if !can_pass {
                let takes = view.circuit.turn_takes(place.distance, speed);
                look.allow(form.follow(gap - BENDS * takes * speed, its_speed, speed, true), Yields::Behind(i));
            } else {
                let lost = view.circuit.brakes_lose(place.distance, speed);
                let bends_pad = BENDS * view.circuit.turn_takes(place.distance, speed) * speed;
                look.allow(rival.most_behind_racing(&form, lost, bends_pad, speed, 0.0, 0.0), Yields::Behind(i));
            }
            continue;
        }
        // Where this car will be across the track when it gets there, and where the other one is then.
        let time = clamp(gap / speed.max(5.0), 0.0, 1.0);
        let there = offsets[view.circuit.station(place.distance + gap)];
        // Whoever comes the wrong way is somewhere else by then.
        let mut least = if is_wrong_way(rival.speed) { f64::MAX } else { (rival.offset + rival.drift(time) - there).abs() };
        let (close, far) = if rival.future.is_guess {
            (close_guessed(length, speed, rival.speed), TURNS_IN_GUESSED)
        } else {
            (CLOSE, TURNS_IN_TOLD)
        };
        // One that isn't beside the other yet has to let it turn in: when they actually approach each other longitudinally.
        // For a racing person, project along our real planned trajectory (`made`) rather than unbraked `speed * time`,
        // otherwise approaching a hairpin from 55 m behind hallucinates arriving at 260 km/h and slams full brakes early.
        for step in 0..TURNS_IN.0 + 1 {
            let time = step as f64 * TURNS_IN.1;
            let step_made = if (rival.future.is_guess && !racing_guess) || own_standing { speed * time } else { made(time) };
            let future_gap = rival.after(time).0 - step_made;
            let approaching = !rival.stands && gap < close && time < far && future_gap < length + 10.0;
            if approaching || is_near(length, future_gap, speed, rival.speed) {
                let there = offsets[view.circuit.station(place.distance + step_made)] + error;
                least = least.min((rival.offset + rival.drift(time) - there).abs());
            }
        }
        // A stranger who brakes hard may stay in front of it, or come there. So it brakes too, until there is room beside them.
        let shuts = if racing_guess {
            gap < 28.0 && rival.shuts(0.0, place.offset, width)
        } else {
            rival.shuts(0.0, place.offset, width)
        };
        if rival.stands || shuts || least < width + 0.2 + rival.wide {
            // Behind one who stands it stops where it can still turn out.
            let most = if rival.stands {
                form.follow(gap - TURNS_OUT, its_speed, speed, rival.future.is_guess)
            } else if racing_guess && can_pass {
                let lost = view.circuit.brakes_lose(place.distance, speed);
                let bends_pad = BENDS * view.circuit.turn_takes(place.distance, speed) * speed;
                rival.most_behind_racing(&form, lost, bends_pad, speed, 0.0, 0.0)
            } else if rival.future.is_guess {
                let takes = view.circuit.turn_takes(place.distance, speed);
                form.follow(gap - BENDS * takes * speed, its_speed, speed, true)
            } else {
                rival.most_behind_told(&form, view.circuit.brakes_lose(place.distance, speed), speed, 0.0, 0.0)
            };
            look.allow(most, Yields::Behind(i));
        }
    }
    look
}
