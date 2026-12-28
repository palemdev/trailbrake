//! A race of the computer's drivers alone, on the car's thread, for somebody to watch.
//!
//! No car is anybody's, so all of them are among the others. The reading's own snapshot is that of the first place, and only
//! its ticks mean something.

use race::Phase;
use racecraft::Contest;
use tb_types::Snapshot;
use timing::{Details, Timer};
use wheel::Steering;

use super::clock::Clock;
use super::cockpit::CarNow;
use super::engine::{Engine, News, Orders, IDLE};
use super::notes::Note;
use super::others::Seen;
use super::practice::PracticeNow;
use super::racer::{solidity, RaceNow, NOBODY};
use super::runner::steering_of;
use super::tape::Jump;
use super::Timing;

pub(super) struct Show {
    contest: Contest,
    steering: Steering,
    clock: Clock,
    /// One for each place.
    timers: Vec<Timer>,
    /// The last turn found it paused or at its end.
    is_held: bool,
    /// Stays empty.
    no_notes: Vec<Note>,
    steps: u64,
    faults: u64,
}

impl Show {
    /// `None` without any car, or if there is a person in it, who would never drive.
    pub(super) fn new(contest: Contest, now: u64) -> Option<Show> {
        let race = contest.race();
        if !contest.people().is_empty() {
            return None;
        }
        let steering = steering_of(race.car(0)?);
        let mut timers: Vec<Timer> = (0..race.count()).map(|_| Timer::new(race.track().info())).collect();
        for (timer, runner) in timers.iter_mut().zip(contest.field().runners()) {
            timer.after(runner.snapshot());
        }
        Some(Show {
            contest,
            steering,
            clock: Clock::new(now),
            timers,
            is_held: true,
            no_notes: Vec::new(),
            steps: 0,
            faults: 0,
        })
    }

    fn is_over(&self) -> bool {
        self.contest.field().phase() == Phase::Ended
    }

    pub(super) fn news(&self, at: u64) -> News {
        // There is one, since `new` found a car there. It never jumps, whatever its car does.
        let first = &self.contest.field().runners()[0];
        let snapshot = Snapshot { epoch: 0, ..*first.snapshot() };
        News {
            snapshot,
            at,
            is_faulted: false,
            laps: None,
            details: Details::NONE,
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
            has_car: first.is_on_road(),
            race: Some(RaceNow::of(&self.contest, NOBODY)),
            practice: PracticeNow::Off,
            has_no_pause: false,
        }
    }

    fn tick(&mut self) {
        self.contest.step(&[]);
        self.steps += 1;
        let field = self.contest.field();
        self.faults += field.together().results().iter().filter(|result| result.is_err()).count() as u64;
        for (timer, runner) in self.timers.iter_mut().zip(field.runners()) {
            timer.after(runner.snapshot());
        }
    }
}

impl Engine for Show {
    fn turn(&mut self, now: u64, orders: Orders) -> Option<News> {
        if orders.is_paused || self.is_over() {
            self.is_held = true;
            return None;
        }
        if std::mem::take(&mut self.is_held) {
            self.clock.restart(now);
        }
        let at = self.clock.take(now)?;
        self.tick();
        Some(self.news(at))
    }

    fn next_turn(&self, now: u64) -> u64 {
        if self.is_held { now + IDLE } else { self.clock.due() }
    }

    fn finish(&mut self) {}

    /// None, since no lap is the player's.
    fn fresh_notes(&mut self) -> &mut Vec<Note> {
        &mut self.no_notes
    }

    fn see_others(&self, others: &mut Vec<Seen>) {
        others.clear();
        let field = self.contest.field();
        for (number, (runner, timer)) in field.runners().iter().zip(&self.timers).enumerate() {
            others.push(Seen {
                number,
                is_there: runner.is_on_road(),
                snapshot: *runner.snapshot(),
                solid: solidity(field, number, None),
                laps: Some(timer.times()),
                details: Some(timer.details()),
            });
        }
    }

    /// A steering wheel feels nothing of it.
    fn car(&self) -> CarNow {
        CarNow { steering: self.steering, epoch: 0, feel: None }
    }

    fn timing(&self) -> Timing {
        Timing { steps: self.steps, dropped: self.clock.dropped, faults: self.faults, longest_step_us: 0 }
    }
}
