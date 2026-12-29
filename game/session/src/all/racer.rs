//! A race against drivers of the computer, on the car's thread.
//!
//! The race decides everything by itself: when it begins, who is put back where, and when it ends. This only gives it the
//! player's orders at the right time. It gives no notes of laps, since others may have towed the player, and only a drive
//! alone counts there.

use math::{smooth_step, Vec3};
use race::{Charge, Fate, Field, Finish, Flag, Level, Order, Outing, Phase, Ruling, Wish, MOST_CARS};
use racecraft::Contest;
use tb_types::{LapTimes, RawInput, Road, Snapshot};
use timing::{Details, Timer};
use wheel::Steering;
use wheel_seat::Feel;

use super::clock::Clock;
use super::cockpit::CarNow;
use super::engine::{Engine, News, Orders, IDLE};
use super::hands::Hands;
use super::notes::Note;
use super::others::Seen;
use super::practice::PracticeNow;
use super::runner::{speed_of, steering_of};
use super::tape::Jump;
use super::Timing;

/// The place where a race is recorded. As for a `Tape`, none of this may touch a file or wait for long.
pub trait RaceTape {
    /// After each tick, with the orders that the people gave for it.
    fn tick(&mut self, people: &[Order], contest: &Contest);

    /// Nothing comes after this. It is called once, also if the race is left in the middle.
    fn finish(&mut self, contest: &Contest);
}

/// Records nothing.
impl RaceTape for () {
    fn tick(&mut self, _people: &[Order], _contest: &Contest) {}

    fn finish(&mut self, _contest: &Contest) {}
}

/// How one car does in the race.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// As in `OtherCar`.
    pub number: usize,
    pub fate: Fate,
    /// Since the line at the start, and below 0 on the grid.
    pub metres: f64,
    /// All its penalties together in s.
    pub penalty: u32,
    /// Its incident points.
    pub points: u32,
}

impl Standing {
    /// How it finished, and its time with the penalties, in ticks.
    pub fn finish(&self) -> Option<(Finish, u64)> {
        if let Fate::Finished(finish) = self.fate { Some((finish, finish.ticks_with(self.penalty))) } else { None }
    }
}

/// `RaceNow::player` of a race that somebody only watches.
pub const NOBODY: usize = usize::MAX;

/// What the rules have to say to the player. With the rules off, and to whoever only watches, that is nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulesNow {
    pub flag: Flag,
    pub is_wrong_way: bool,
    /// Nobody can touch the player's car.
    pub is_see_through: bool,
    /// Its ticks count as `RaceNow::time` does.
    pub outing: Outing,
    /// The last one about the player.
    pub ruling: Option<Ruling>,
    /// Time gained costs seconds.
    pub has_penalties: bool,
    /// What the player got points for last.
    pub charge: Option<Charge>,
    /// So many points are too many, or 0 if none are counted.
    pub limit: u32,
    /// The player has the black flag, and is still on the road.
    pub has_black_flag: bool,
}

impl RulesNow {
    pub const NONE: RulesNow = RulesNow {
        flag: Flag::None,
        is_wrong_way: false,
        is_see_through: false,
        outing: Outing::None,
        ruling: None,
        has_penalties: false,
        charge: None,
        limit: 0,
        has_black_flag: false,
    };

    fn of(field: &Field, level: Level, player: usize) -> RulesNow {
        let (Some(stewards), Some(runner)) = (field.stewards(), field.runners().get(player)) else { return RulesNow::NONE };
        let is_racing = runner.fate() == Fate::Racing;
        let is_disqualified = matches!(runner.fate(), Fate::Disqualified { .. });
        RulesNow {
            flag: if is_racing { stewards.flag(player) } else { Flag::None },
            is_wrong_way: is_racing && stewards.is_wrong_way(player),
            is_see_through: runner.is_on_road() && field.is_see_through(player),
            outing: if is_racing { stewards.outing(player) } else { Outing::None },
            // After the black flag, nothing costs seconds any more.
            ruling: last_about(stewards.rulings(), player).filter(|_| !is_disqualified),
            has_penalties: level == Level::Penalties,
            charge: field.points().and_then(|points| points.last(player)).copied(),
            limit: field.points().map_or(0, |points| points.limit()),
            has_black_flag: runner.is_on_road() && is_disqualified,
        }
    }
}

pub(super) fn last_about(rulings: &[Ruling], player: usize) -> Option<Ruling> {
    rulings.iter().rev().find(|ruling| ruling.car == player).copied()
}

/// How solid a see-through car is, far from `eye` and next to it, and the distances in m where that begins and ends to change.
const SEE_THROUGH: (f64, f64) = (0.5, 0.2);
const NEAR: (f64, f64) = (6.0, 20.0);

/// How solid to draw a car. One that others drive through is half clear, and even clearer next to the player's car.
pub(super) fn solidity(field: &Field, number: usize, from: Option<Vec3>) -> f64 {
    if !field.is_see_through(number) {
        return 1.0;
    }
    let place = field.runners()[number].snapshot().body.position;
    let far = from.map_or(1.0, |from| smooth_step(NEAR.0, NEAR.1, (place - from).length()));
    math::blend(SEE_THROUGH.1, SEE_THROUGH.0, far)
}

/// How the race is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceNow {
    pub phase: Phase,
    /// Since the lights went out, in ticks.
    pub time: u64,
    /// How many the race has.
    pub laps: u32,
    /// The player's number, or `NOBODY`.
    pub player: usize,
    /// From 3 s after the player finished or was out. A driver has the car then, if it finished.
    pub are_results_open: bool,
    /// The player has finished, and somebody on the way can still get ahead, since the player's penalties count.
    pub can_be_passed: bool,
    pub rules: RulesNow,
    /// From the first car to the last.
    pub(super) order: [Option<Standing>; MOST_CARS],
}

impl RaceNow {
    pub(super) fn of(contest: &Contest, player: usize) -> RaceNow {
        let field = contest.field();
        let mut order = [None; MOST_CARS];
        for (row, &number) in order.iter_mut().zip(field.order()) {
            let runner = &field.runners()[number];
            *row = Some(Standing {
                number,
                fate: runner.fate(),
                metres: runner.progress().metres(),
                penalty: runner.penalty(),
                points: field.points().map_or(0, |points| points.of(number)),
            });
        }
        RaceNow {
            phase: field.phase(),
            time: field.time(),
            laps: contest.race().laps(),
            player,
            are_results_open: field.are_results_open(),
            can_be_passed: field.can_be_passed(player),
            rules: RulesNow::of(field, contest.race().level(), player),
            order,
        }
    }

    /// With these cars, from the first to the last.
    pub fn new(phase: Phase, time: u64, laps: u32, player: usize, cars: &[Standing]) -> RaceNow {
        let mut order = [None; MOST_CARS];
        for (row, car) in order.iter_mut().zip(cars) {
            *row = Some(*car);
        }
        RaceNow { phase, time, laps, player, are_results_open: false, can_be_passed: false, rules: RulesNow::NONE, order }
    }

    /// All cars from the first to the last.
    pub fn standings(&self) -> impl Iterator<Item = &Standing> {
        self.order.iter().flatten()
    }

    /// From 1 on.
    pub fn place(&self) -> usize {
        self.standings().take_while(|car| car.number != self.player).count() + 1
    }

    /// The player's.
    pub fn fate(&self) -> Fate {
        self.standings().find(|car| car.number == self.player).map_or(Fate::Empty, |car| car.fate)
    }

    /// The player's.
    pub fn points(&self) -> u32 {
        self.standings().find(|car| car.number == self.player).map_or(0, |car| car.points)
    }
}

pub(super) struct Racer<T> {
    pub(super) contest: Contest,
    pub(super) player: usize,
    pub(super) tape: T,
    hands: Hands,
    /// The player's car's.
    steering: Steering,
    pub(super) clock: Clock,
    /// The player's.
    timer: Timer,
    laps: LapTimes,
    details: Details,
    latest: Snapshot,
    last_jump: Jump,
    /// The next tick has to know.
    wants_back: bool,
    /// The last turn found the race paused or at its end. It begins like that, so that no shift from before counts.
    is_held: bool,
    is_finished: bool,
    /// The player's car had a fault and isn't back on the road yet.
    has_failed: bool,
    /// Stays empty.
    no_notes: Vec<Note>,
    steps: u64,
    faults: u64,
}

impl<T: RaceTape> Racer<T> {
    /// For a race that hasn't begun yet. `None` if there is no person in it, or if it is on a track without laps.
    pub(super) fn new(contest: Contest, tape: T, now: u64) -> Option<Racer<T>> {
        let player = *contest.people().first()?;
        let car = contest.race().car(player)?;
        let (hands, steering) = (Hands::new(&sim::info_in(car, contest.race().track().weather())), steering_of(car));
        let latest = *contest.field().runners()[player].snapshot();
        let mut timer = Timer::new(contest.race().track().info());
        let laps = timer.after(&latest);
        Some(Racer {
            player,
            tape,
            hands,
            steering,
            clock: Clock::new(now),
            details: timer.details(),
            timer,
            laps,
            latest,
            last_jump: Jump::Start,
            wants_back: false,
            is_held: true,
            is_finished: false,
            has_failed: false,
            no_notes: Vec::new(),
            steps: 0,
            faults: 0,
            contest,
        })
    }

    fn is_over(&self) -> bool {
        self.contest.field().phase() == Phase::Ended
    }

    pub(super) fn news(&self, at: u64) -> News {
        let field = self.contest.field();
        let is_there = field.runners()[self.player].is_on_road();
        News {
            snapshot: self.latest,
            at,
            is_faulted: false,
            laps: Some(self.laps),
            details: self.details,
            last_jump: self.last_jump,
            reloads: 0,
            has_rolled_over: is_there && sim::has_rolled_over(&field.states()[self.player]),
            has_car: is_there,
            race: Some(RaceNow::of(&self.contest, self.player)),
            practice: PracticeNow::Off,
            has_no_pause: false,
        }
    }

    fn tick(&mut self, raw: &RawInput) {
        let input = self.hands.control(raw, &self.latest);
        let wish = if std::mem::take(&mut self.wants_back) { Wish::PutBack } else { Wish::None };
        let orders = [Order { input, wish }];
        self.contest.step(&orders);
        self.tape.tick(&orders, &self.contest);
        self.steps += 1;
        let field = self.contest.field();
        self.follow(*field.runners()[self.player].snapshot(), field.together().results()[self.player].is_err());
    }

    /// Sees what has become of the player's car in a tick.
    pub(super) fn follow(&mut self, latest: Snapshot, is_faulty: bool) {
        if is_faulty {
            self.faults += 1;
            self.has_failed = true;
        }
        if latest.epoch != self.latest.epoch {
            self.last_jump = if std::mem::take(&mut self.has_failed) { Jump::Fault } else { Jump::Recovery };
            // Its shifts go on counting, since the race goes on.
            self.hands.let_go();
        }
        self.latest = latest;
        self.laps = self.timer.after(&latest);
        self.details = self.timer.details();
    }
}

impl<T: RaceTape> Engine for Racer<T> {
    /// A race has no reset and no other car: whoever wants one starts another race.
    fn turn(&mut self, now: u64, orders: Orders) -> Option<News> {
        self.wants_back |= orders.wants_recovery;
        if self.is_over() {
            self.finish();
        }
        if orders.is_paused || self.is_over() {
            self.is_held = true;
            return None;
        }
        if self.is_held {
            self.is_held = false;
            self.clock.restart(now);
            self.hands.ignore_shifts(&orders.raw);
        }
        let at = self.clock.take(now)?;
        self.tick(&orders.raw);
        Some(self.news(at))
    }

    fn next_turn(&self, now: u64) -> u64 {
        if self.is_held { now + IDLE } else { self.clock.due() }
    }

    fn finish(&mut self) {
        if !self.is_finished {
            self.is_finished = true;
            self.tape.finish(&self.contest);
        }
    }

    /// None, as said at the top.
    fn fresh_notes(&mut self) -> &mut Vec<Note> {
        &mut self.no_notes
    }

    fn see_others(&self, others: &mut Vec<Seen>) {
        others.clear();
        let field = self.contest.field();
        let own = self.latest.body.position;
        for (number, runner) in field.runners().iter().enumerate() {
            if number != self.player {
                let snapshot = *runner.snapshot();
                others.push(Seen { number, is_there: runner.is_on_road(), snapshot, solid: solidity(field, number, Some(own)), laps: None, details: None });
            }
        }
    }

    /// Nobody drives a car that waits beside the road or is out, and after the race a driver has the player's.
    fn car(&self) -> CarNow {
        let field = self.contest.field();
        let runner = &field.runners()[self.player];
        let is_there = match runner.fate() {
            Fate::Held | Fate::Racing | Fate::Finished(_) => true,
            Fate::Disqualified { .. } => runner.is_on_road(),
            Fate::Empty | Fate::Waiting { .. } | Fate::Out => false,
        };
        let is_driven = is_there && !field.are_results_open() && !self.is_over();
        let Snapshot { epoch, rack_force, .. } = self.latest;
        let feel = if is_driven { Some(Feel { rack_force, speed: speed_of(&self.latest) }) } else { None };
        CarNow { steering: self.steering, epoch, feel }
    }

    fn timing(&self) -> Timing {
        Timing { steps: self.steps, dropped: self.clock.dropped, faults: self.faults, longest_step_us: 0 }
    }
}
