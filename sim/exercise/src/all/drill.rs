//! The attempts, one after the other.

use tb_types::Snapshot;

use super::maker::Made;
use super::run::{Mark, Reason, Run};

/// So many ticks the driver keeps the car after an attempt.
pub const DONE: u32 = 1500;
pub const FAILED: u32 = 2000;
/// An attempt may take so many times as long as the first drive through, and so many ticks more.
const MOST_TIMES: u64 = 3;
const MOST_MORE: u64 = 10_000;
/// A steering wheel's force waits for so many ticks after the driver has the car, and it is let go so many before the car is
/// put back, which is how long the limiter takes for that.
pub const NO_FORCE_YET: u64 = 300;
const LETS_GO: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// So many ticks are left, at least 1.
    LeadIn { left: u32 },
    /// So many ticks the driver has had the car.
    Driving { ticks: u64 },
    Over { left: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Failed(Reason),
    /// The driver gave up.
    Restarted,
}

/// How an attempt went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// From 1 on. The drive that the exercise was made from is 0.
    pub number: u32,
    pub end: End,
    /// To the end point, or to the furthest place that the car got to.
    pub mark: Mark,
    /// The best one before it.
    pub against: Option<Mark>,
    /// The next ones are compared with it.
    pub is_best: bool,
}

/// What whoever drives the car has to do after a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// Go on.
    Nothing,
    /// The driver has the car from the next tick on.
    HandOver,
    /// The attempt is over, and the driver keeps the car.
    Over(Outcome),
    /// Put the car to the beginning of the lead-in.
    Again,
    /// The lead-in itself fails, and would do so each time. The exercise is over.
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct Drill {
    made: Made,
    /// Of the lead-in in ticks, at least 1.
    lead: u32,
    stage: Stage,
    run: Option<Run>,
    /// How many attempts have begun.
    count: u32,
    /// The number of the best one and what it did.
    best: Option<(u32, Mark)>,
    /// The first drive stays the best one until an attempt is quicker.
    keeps_first: bool,
    /// So many ticks more the driver keeps the car after an attempt.
    rests: u32,
    last: Outcome,
    /// The simulation has failed, and the car can't move.
    is_stuck: bool,
    /// So many ticks the driver has had the car since the last lead-in, whatever became of the attempt.
    held: u64,
}

impl Drill {
    /// It begins as an attempt that has just ended.
    pub fn new(made: Made, lead: u32) -> Drill {
        let end = made.wrong.map_or(End::Done, End::Failed);
        Drill {
            made,
            lead: lead.max(1),
            stage: Stage::Over { left: DONE },
            run: None,
            count: 0,
            best: if end == End::Done { Some((0, made.first)) } else { None },
            keeps_first: false,
            rests: 0,
            last: Outcome { number: 0, end, mark: made.first, against: None, is_best: end == End::Done },
            is_stuck: false,
            held: NO_FORCE_YET,
        }
    }

    /// For a first drive that isn't the driver's own, but shows a way to do it.
    pub fn with_first_to_beat(self) -> Drill {
        Drill { keeps_first: true, ..self }
    }

    /// With so many ticks more after each attempt, for whoever has something to read there.
    pub fn resting(self, ticks: u32) -> Drill {
        Drill { rests: ticks, ..self }
    }

    /// It goes on from the attempts of another one: the numbers go on, and with `has_result` its last result stays until the
    /// next one.
    pub fn going_on(self, before: &Drill, has_result: bool) -> Drill {
        Drill { count: before.count, last: if has_result { before.last } else { self.last }, ..self }
    }

    /// After each tick that went well, with the car at its end.
    pub fn after(&mut self, seen: &Snapshot) -> Next {
        self.held = self.held.saturating_add(1);
        match self.stage {
            Stage::LeadIn { left } if left > 1 => {
                self.stage = Stage::LeadIn { left: left - 1 };
                Next::Nothing
            }
            Stage::LeadIn { .. } => {
                // The start of a piece has a place, and the lead-in leads there.
                let place = seen.place.map_or(0.0, |place| place.distance);
                self.run = Some(Run::new(self.made.length, place, seen));
                self.count = self.count.saturating_add(1);
                self.stage = Stage::Driving { ticks: 0 };
                self.held = 0;
                Next::HandOver
            }
            Stage::Driving { .. } => self.drive(seen),
            Stage::Over { .. } => self.wait(),
        }
    }

    fn drive(&mut self, seen: &Snapshot) -> Next {
        let Some(run) = &mut self.run else { return Next::Nothing };
        let wrong = run.after(seen);
        let ticks = run.ticks;
        let is_there = run.furthest >= self.made.end;
        self.stage = Stage::Driving { ticks };
        let most = self.made.first.ticks.saturating_mul(MOST_TIMES).saturating_add(MOST_MORE);
        match wrong {
            Some(reason) => self.end(End::Failed(reason)),
            None if is_there => self.end(End::Done),
            None if ticks >= most => self.end(End::Failed(Reason::TooLong)),
            None => Next::Nothing,
        }
    }

    fn end(&mut self, end: End) -> Next {
        let mark = self.run.map_or(self.made.first, |run| run.mark);
        // The first attempt that is done takes the place of the drive that the exercise was made from, if that was the
        // driver's own.
        let gives_way = |number: u32| number == 0 && !self.keeps_first;
        let is_better = self.best.is_none_or(|(number, best)| gives_way(number) || mark.ticks < best.ticks);
        let is_best = end == End::Done && is_better;
        self.last = Outcome { number: self.count, end, mark, against: self.best(), is_best };
        self.stage = Stage::Over { left: self.rests + if end == End::Done { DONE } else { FAILED } };
        if is_best {
            self.best = Some((self.count, mark));
        }
        Next::Over(self.last)
    }

    /// In place of `after` while `is_stuck`.
    pub fn wait(&mut self) -> Next {
        match self.stage {
            Stage::Over { left } if left > 1 => {
                self.stage = Stage::Over { left: left - 1 };
                Next::Nothing
            }
            _ => Next::Again,
        }
    }

    /// The simulation failed in this tick, in place of `after`.
    pub fn fault(&mut self) -> Next {
        match self.stage {
            Stage::LeadIn { .. } => Next::Quit,
            Stage::Driving { .. } => {
                self.is_stuck = true;
                self.end(End::Failed(Reason::Fault))
            }
            Stage::Over { .. } => Next::Again,
        }
    }

    /// The car is at the beginning of the lead-in, whoever wanted that. If it ends an attempt, this is how.
    pub fn again(&mut self) -> Option<Outcome> {
        let given_up = if matches!(self.stage, Stage::Driving { .. }) {
            self.end(End::Restarted);
            Some(self.last)
        } else {
            None
        };
        self.stage = Stage::LeadIn { left: self.lead };
        self.is_stuck = false;
        given_up
    }

    /// Whether a pause that ends now leads back to the lead-in. Nobody should come out of a menu into its last moment.
    pub fn begins_again_after_a_pause(&self) -> bool {
        match self.stage {
            Stage::LeadIn { left } => left < self.lead,
            Stage::Driving { .. } => false,
            Stage::Over { .. } => true,
        }
    }

    /// Whether a steering wheel may have a force.
    pub fn has_force(&self) -> bool {
        match self.stage {
            Stage::LeadIn { .. } => false,
            Stage::Driving { .. } => self.held >= NO_FORCE_YET,
            Stage::Over { left } => self.held >= NO_FORCE_YET && left > LETS_GO && !self.is_stuck,
        }
    }

    /// For how many ticks the driver has had the car, also after the attempt. It means nothing in a lead-in.
    pub fn held(&self) -> u64 {
        self.held
    }

    pub fn is_stuck(&self) -> bool {
        self.is_stuck
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// How many attempts have begun.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// What the next attempt is compared with: the best one, or before there is one the first drive through, if that was
    /// clean.
    pub fn best(&self) -> Option<Mark> {
        self.best.map(|(_, mark)| mark)
    }

    pub fn last(&self) -> &Outcome {
        &self.last
    }

    /// From the start to the end point along the track, in m.
    pub fn length(&self) -> f64 {
        self.made.end
    }

    /// From the start along the track in m, or 0 in the lead-in.
    pub fn progress(&self) -> f64 {
        match (self.stage, &self.run) {
            (Stage::Driving { .. }, Some(run)) => run.progress,
            (Stage::Over { .. }, _) => self.made.end.min(self.run.map_or(self.made.end, |run| run.furthest)),
            _ => 0.0,
        }
    }
}
