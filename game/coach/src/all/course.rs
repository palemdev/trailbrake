//! How a plan goes on while the player drives: which of its exercises is on, whether its goal is reached, and what comes
//! then. It keeps the report on it as well.

use super::plan::{Exercise, Goal, Plan, Then};
use super::report::{Attempt, First, Part, Report, Review, State, Verdict, MOST_ATTEMPTS, MOST_FIRSTS};

/// One of the exercises that a plan leads to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Its place in the plan, from 0 on.
    pub at: usize,
    /// By so much faster it begins than the plan says, in m/s.
    pub faster: f64,
}

impl Step {
    pub const FIRST: Step = Step { at: 0, faster: 0.0 };
}

/// What an attempt lacks for the goal. Of several, the one that comes first here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// It didn't get to the end.
    Undone,
    Braking,
    LowestSpeed,
    LastSpeed,
    Time,
}

impl Goal {
    /// `None` if the attempt meets it.
    pub fn miss(&self, attempt: &Attempt) -> Option<Miss> {
        let is_below = |least: Option<f64>, value: f64| least.is_some_and(|least| value < least);
        if attempt.verdict != Verdict::Done {
            Some(Miss::Undone)
        } else if attempt.braking.is_some_and(|braking| is_below(self.braking, braking)) {
            Some(Miss::Braking)
        } else if is_below(self.lowest_speed, attempt.lowest_speed) {
            Some(Miss::LowestSpeed)
        } else if is_below(self.last_speed, attempt.last_speed) {
            Some(Miss::LastSpeed)
        } else if self.time.is_some_and(|most| attempt.time > most) {
            Some(Miss::Time)
        } else {
            None
        }
    }
}

/// How the goal stands after an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub miss: Option<Miss>,
    /// So many in a row have met it, of so many.
    pub in_a_row: u32,
    pub of: u32,
    /// By this attempt, and not before.
    pub is_reached_now: bool,
}

/// A plan whose exercises run, one after the other.
#[derive(Clone)]
pub struct Course {
    plan: Plan,
    now: Step,
    in_a_row: u32,
    is_reached: bool,
    /// The computer's driver can't begin it any faster.
    is_fastest: bool,
    /// The number of the start that the present attempt has.
    first: u32,
    /// How many starts there were.
    count: u32,
    report: Report,
}

impl Course {
    /// The plan has to have an exercise.
    pub fn new(plan: Plan) -> Course {
        Course {
            plan,
            now: Step::FIRST,
            in_a_row: 0,
            is_reached: false,
            is_fastest: false,
            first: 0,
            count: 0,
            report: Report::new(State::Running, None),
        }
    }

    pub fn now(&self) -> Step {
        self.now
    }

    pub fn exercise(&self) -> Option<&Exercise> {
        self.exercise_at(self.now.at)
    }

    pub fn exercise_at(&self, at: usize) -> Option<&Exercise> {
        self.plan.exercises.get(at)
    }

    pub fn length(&self) -> usize {
        self.plan.exercises.len()
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    fn part(&mut self, at: usize) -> Option<&mut Part> {
        while self.report.parts.len() <= at {
            self.report.parts.push(Part::new());
        }
        self.report.parts.get_mut(at)
    }

    /// The attempts to come begin so, as a part of `step`. Gives the number of this start, which is the one of before if there
    /// was the same already. The number of `first` doesn't matter.
    pub fn begin(&mut self, step: Step, first: First) -> u32 {
        let is_other = step != self.now;
        if is_other {
            (self.now, self.in_a_row, self.is_reached, self.is_fastest) = (step, 0, false, false);
        }
        let next = self.count.saturating_add(1);
        let Some(part) = self.part(step.at) else { return self.first };
        // Another start has been found, so the reason why there was none is no longer true.
        if is_other {
            part.reason = None;
        }
        let known = part.firsts.iter().find(|known| First { number: known.number, ..first } == **known).map(|known| known.number);
        let number = known.unwrap_or(next);
        if known.is_none() {
            part.firsts.push(First { number, ..first });
            let too_many = part.firsts.len().saturating_sub(MOST_FIRSTS);
            part.firsts.drain(..too_many);
            self.count = next;
        }
        self.first = number;
        number
    }

    /// So many of the starts that `step` wishes for can be driven.
    pub fn count_starts(&mut self, step: Step, starts: usize) {
        let wished = self.exercise_at(step.at).map_or(1, |exercise| exercise.wishes().len());
        if let Some(part) = self.part(step.at) {
            (part.starts, part.wished) = (starts as u32, wished as u32);
        }
    }

    /// How an attempt went. `None` if there is no goal.
    pub fn hear(&mut self, attempt: Attempt) -> Option<Standing> {
        let goal = self.exercise().and_then(|exercise| exercise.goal);
        let miss = goal.as_ref().and_then(|goal| goal.miss(&attempt));
        let meets_goal = goal.is_some() && miss.is_none();
        let first = self.first;
        if let Some(part) = self.part(self.now.at) {
            part.attempts.push(Attempt { first, meets_goal, ..attempt });
            let too_many = part.attempts.len().saturating_sub(MOST_ATTEMPTS);
            part.attempts.drain(..too_many);
        }
        let goal = goal?;
        self.in_a_row = if meets_goal { self.in_a_row.saturating_add(1) } else { 0 };
        let is_reached_now = !self.is_reached && self.in_a_row >= goal.times;
        if is_reached_now {
            self.is_reached = true;
            if let Some(part) = self.part(self.now.at) {
                part.reached = Some(attempt.number);
            }
        }
        Some(Standing { miss, in_a_row: self.in_a_row, of: goal.times, is_reached_now })
    }

    /// The game shows the player a review of this attempt.
    pub fn review(&mut self, attempt: u32) {
        let count = self.report.review.map_or(0, |review| review.count);
        self.report.review = Some(Review { count: count.saturating_add(1), attempt });
    }

    pub fn in_a_row(&self) -> u32 {
        self.in_a_row
    }

    pub fn is_reached(&self) -> bool {
        self.is_reached
    }

    /// `step` can't be driven, for this reason.
    pub fn refuse(&mut self, step: Step, reason: String) {
        if step.at == self.now.at {
            self.is_fastest = true;
        }
        if let Some(part) = self.part(step.at) {
            part.reason = Some(reason);
        }
    }

    /// The next one of the set that nobody has found impossible.
    pub fn next(&self) -> Option<Step> {
        let is_open = |at: &usize| self.report.parts.get(*at).is_none_or(|part| part.reason.is_none());
        (self.now.at.saturating_add(1)..self.length()).find(is_open).map(|at| Step { at, faster: 0.0 })
    }

    /// What comes once the goal is reached. `None` if the present one stays.
    pub fn after_goal(&self) -> Option<Step> {
        match self.exercise()?.goal.as_ref()?.then {
            Then::Stay => None,
            Then::Faster(_) if self.is_fastest => None,
            Then::Faster(by) => Some(Step { faster: self.now.faster + by, ..self.now }),
            Then::Next => self.next(),
        }
    }

    /// What to get ready while the player drives.
    pub fn to_prepare(&self) -> Option<Step> {
        self.after_goal().or_else(|| self.next())
    }
}
