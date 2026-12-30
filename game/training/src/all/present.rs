//! The exercise that runs, and what comes after it.

use coach::{Attempt, Goal, Miss, Then};
use exercise::{Outcome, Stage};
use session::{Beginning, Follows, Lesson, PracticeNow};
use telling::notice::LONG;
use telling::practice::{self, Them};

use super::agent::reading_time;
use super::making::{Passed, Task, WhyNot, BUSY};
use super::{Coming, Host, Next, Present, Starts, State, Step, Trainer, LEAST_START};

const OTHER: &str = "The player went on with another exercise.";

const NEXT_COMES: &str = "The next exercise comes after this attempt";
const AGENTS_NEXT: &str = "Your coach's new exercise comes after this attempt";

impl Trainer {
    /// An exercise begins, or the present one goes on from another start.
    pub(super) fn begin(&mut self, host: &mut impl Host, first: &Outcome, now: &Beginning) {
        host.log(&format!("The start is at {:.1} m/s", now.start.speed));
        let begun = self.coming.iter().position(|(number, _)| *number == now.lesson).map(|at| self.coming.remove(at).1);
        // The numbers rise, and one that was given earlier doesn't come any more.
        self.drop_coming(host, |number, _| number <= now.lesson, State::Replaced, "A newer one began.");
        let (mut is_news, mut is_other) = (false, false);
        let begun_by_the_player = matches!(begun, None | Some(Coming::Found(_)));
        match begun {
            Some(Coming::Agent { told, starts, .. }) => {
                self.agent.end(host, OTHER);
                self.agent.start(host, told);
                (self.present, self.next, self.standing) = (Present::of(Step::FIRST, starts), None, None);
                self.reviewer.them = Some(self.agent.driver());
                is_news = true;
            }
            Some(Coming::Step { step, starts }) => {
                if step.at == self.present.step.at {
                    (self.present.step, self.present.starts, self.present.turn) = (step, starts, 0);
                    // The computer has driven there for the other speed.
                    self.reviewer.them = Some(Them::Computer);
                } else {
                    self.present = Present::of(step, starts);
                    is_news = true;
                    is_other = true;
                }
                // A wish of the player's that came after it still holds.
                self.next.take_if(|next| !next.is_wanted);
                self.standing = None;
            }
            Some(Coming::Variant) => {}
            Some(Coming::Found(car)) => {
                self.agent.end(host, OTHER);
                (self.present, self.next, self.standing) = (Present { car, ..Present::NONE }, None, None);
                self.reviewer.them = None;
            }
            // By the player's button.
            None if now.lesson == 0 => {
                self.agent.end(host, OTHER);
                (self.present, self.next, self.standing) = (Present::NONE, None, None);
                self.reviewer.them = None;
            }
            None => return,
        }
        if !self.present.starts.is_empty() {
            self.agent.count_starts(self.present.step, self.present.starts.len());
        }
        self.agent.begin(self.present.step, first, now);
        if is_other {
            // Another exercise of the set, which the agent has only just gone on to.
            self.reviewer.them = Some(self.agent.driver());
        }
        if is_news || begun_by_the_player {
            self.reviewer.is_other = true;
        }
        if !now.is_variant {
            self.untold = is_news.then_some(now.lesson);
        }
        self.is_to_vary = true;
        self.prepare(host, false);
    }

    /// What the agent's exercise is about, to have in mind on the way to its start.
    pub(super) fn introduce(&mut self, host: &mut impl Host) {
        if let Some(text) = self.agent.text(host.is_mph()) {
            let seconds = reading_time(&text);
            self.tell(host, text, seconds);
        }
    }

    /// The next attempt gets another start, if there are several and nothing else is to come. Only once this one is being
    /// driven: a pause in the lead-in, as for a review, leads to what waits, and this start would be left out.
    pub(super) fn vary(&mut self, host: &mut impl Host) {
        let is_driven = matches!(&self.now, PracticeNow::On(now) if !matches!(now.stage, Stage::LeadIn { .. }));
        if !is_driven || !std::mem::take(&mut self.is_to_vary) {
            return;
        }
        if self.present.starts.len() < 2 || !self.coming.is_empty() {
            return;
        }
        let turn = (self.present.turn + 1) % self.present.starts.len();
        let Some(lesson) = self.present.starts.get(turn).cloned() else { return };
        self.present.turn = turn;
        let lesson = self.number(lesson.following(Follows::Varies), Coming::Variant);
        host.practise_next(lesson);
    }

    pub(super) fn hear(&mut self, host: &mut impl Host, attempt: Attempt) {
        self.standing = self.agent.hear(attempt);
        if !self.standing.is_some_and(|standing| standing.is_reached_now) {
            return;
        }
        let next = self.agent.after_goal();
        let then = self.agent.exercise().and_then(|exercise| exercise.goal).map(|goal| goal.then);
        // Something that the player has asked for just before comes first.
        let wanted = self.wanted();
        let is_free = wanted == self.present.step;
        let more = match (next, then) {
            _ if wanted.at != self.present.step.at => "The next exercise follows",
            _ if !is_free => "First comes the start that you asked for",
            (Some(step), _) if step.at != self.present.step.at => "The next exercise follows",
            (Some(_), _) => "Now it gets faster",
            (None, Some(Then::Faster(_))) => "The computer's driver can't begin it any faster, so it stays as it is",
            (None, Some(Then::Next)) => "That was the last one of the set",
            (None, _) => "It goes on as before",
        };
        self.outlook = Some(more);
        self.tell(host, format!("Goal reached. {more}"), LONG);
        if let (Some(step), true) = (next, is_free) {
            self.want(host, step);
        }
    }

    /// The step that will hold once all has come that the player or a goal has asked for.
    fn wanted(&self) -> Step {
        if let Some(next) = self.next.as_ref().filter(|next| next.is_wanted) {
            return next.step;
        }
        let coming = self.coming.iter().rev().find_map(|(_, coming)| if let Coming::Step { step, .. } = coming { Some(*step) } else { None });
        coming.unwrap_or(self.present.step)
    }

    fn task_of(&self, host: &mut impl Host, step: Step) -> Result<Task, String> {
        if step.at == self.present.step.at {
            return Task::faster(host, &self.present, step.faster).ok_or_else(|| String::from("There is no track."));
        }
        match self.agent.exercise_at(step.at) {
            Some(exercise) => Task::of(host, exercise),
            None => Err(String::from("There is no such exercise.")),
        }
    }

    /// Makes what is likely to come next, so that it is there once it is wanted. What can't be made is left out.
    fn prepare(&mut self, host: &mut impl Host, is_wanted: bool) {
        while self.next.is_none() {
            let Some(step) = self.agent.to_prepare() else { return };
            match self.task_of(host, step) {
                // A goal that can't lead to more speed doesn't lead to another exercise in its place.
                Ok(task) => self.next = Some(Next { step, starts: Starts::Making(task), is_wanted: is_wanted && step.at != self.present.step.at }),
                Err(why) => self.agent.refuse(host, step, why),
            }
        }
    }

    /// It begins after the present attempt, or as soon as it is made.
    fn want(&mut self, host: &mut impl Host, step: Step) {
        if let Some(next) = self.next.as_mut().filter(|next| next.step == step) {
            next.is_wanted = true;
            return;
        }
        match self.task_of(host, step) {
            Ok(task) => self.next = Some(Next { step, starts: Starts::Making(task), is_wanted: true }),
            Err(why) => self.fail(host, step, true, WhyNot::Told(why)),
        }
    }

    /// The exercise is to begin faster by so many m/s. The computer's driver drives there first, while the player goes on.
    pub fn faster(&mut self, host: &mut impl Host, by: f64) {
        let PracticeNow::On(now) = self.now else { return };
        if self.is_replaced() {
            return host.show(String::from(AGENTS_NEXT), LONG);
        }
        if self.present.slowest.is_empty() {
            self.present.slowest.push(now);
        }
        let from = self.wanted();
        if from.at != self.present.step.at {
            return host.show(String::from(NEXT_COMES), LONG);
        }
        let least = self.present.slowest.iter().map(|now| now.start.speed).fold(f64::INFINITY, f64::min);
        let step = Step { faster: (from.faster + by).max(LEAST_START - least), ..from };
        self.want(host, step);
    }

    /// Goes on to the next exercise of the set.
    pub fn go_on(&mut self, host: &mut impl Host) {
        if self.is_replaced() {
            return host.show(String::from(AGENTS_NEXT), LONG);
        }
        let Some(step) = self.agent.next() else {
            let text = if self.agent.present().is_some() { "This is the last exercise of the set" } else { "There is no other exercise" };
            return host.show(String::from(text), LONG);
        };
        // If it can't be made, that is said in place of this.
        host.show(String::from(NEXT_COMES), LONG);
        if self.wanted().at == self.present.step.at {
            self.want(host, step);
        }
    }

    /// A new plan of the agent's that waits already takes the place of all that would follow this exercise.
    pub(super) fn is_replaced(&self) -> bool {
        self.coming.iter().any(|(_, coming)| matches!(coming, Coming::Agent { .. }))
    }

    /// Gives the session what is wanted and made.
    pub(super) fn take_next(&mut self, host: &mut impl Host) {
        if self.is_replaced() || !matches!(self.now, PracticeNow::On(_)) {
            return;
        }
        let Some(Next { step, starts, is_wanted }) = self.next.take() else { return };
        let starts: Vec<Lesson> = match starts {
            Starts::Made(starts) => starts,
            // A fast drive would else have it at another time each time.
            Starts::Making(task) => match task.pass(host, is_wanted && host.is_fast()) {
                Passed::Still(task) => {
                    self.next = Some(Next { step, starts: Starts::Making(task), is_wanted });
                    return;
                }
                Passed::Done(Ok(starts)) => starts,
                Passed::Done(Err(why)) => return self.fail(host, step, is_wanted, why),
            },
        };
        if !is_wanted {
            self.next = Some(Next { step, starts: Starts::Made(starts), is_wanted });
            return;
        }
        let Some(lesson) = starts.first().cloned() else { return };
        // The attempts of a plan have numbers of their own, by which the agent knows them.
        let follows = if self.agent.present().is_some() { Follows::CountsOn } else { Follows::Anew };
        let lesson = self.number(lesson.following(follows), Coming::Step { step, starts });
        host.practise_next(lesson);
    }

    /// This step can't be made.
    fn fail(&mut self, host: &mut impl Host, step: Step, is_wanted: bool, why: WhyNot) {
        let is_other = step.at != self.present.step.at;
        let is_mph = host.is_mph();
        let text = match why {
            // It may go well the next time, so nothing is left out.
            WhyNot::Busy => {
                if is_wanted {
                    host.show(format!("{BUSY} Ask for the next exercise again"), LONG);
                }
                return;
            }
            WhyNot::Told(why) => why,
            WhyNot::Faster(why, by) => {
                host.log(&format!("Exercise: no other start, {why:?}"));
                let speed = self.present.slowest.first().map_or(0.0, |now| now.start.speed) + by;
                practice::why_no_start(&why, speed, |speed| practice::speed_text(speed, is_mph))
            }
        };
        if is_wanted {
            host.show(if is_other { format!("Exercise {} can't be driven, so it is left out", step.at + 1) } else { text.clone() }, LONG);
        }
        // The agent hears of what its plan led to, and not of the player's own wishes.
        if self.agent.to_prepare() == Some(step) || is_other {
            self.agent.refuse(host, step, text);
        }
        // The goal was reached while this was being made, so what it leads to has waited.
        if let Some(next) = self.agent.after_goal().filter(|next| is_wanted && !is_other && *next != step && self.agent.is_reached()) {
            return self.want(host, next);
        }
        self.prepare(host, is_wanted && is_other);
    }

    /// The speed at the start of the present attempt, and the one that the player or a goal has asked for, in m/s.
    pub fn start_speeds(&self) -> Option<(f64, Option<f64>)> {
        let PracticeNow::On(now) = &self.now else { return None };
        let (step, present) = (self.wanted(), self.present.step);
        let is_other_speed = step.at == present.at && step.faster != present.faster;
        Some((now.start.speed, is_other_speed.then(|| now.start.speed + step.faster - present.faster)))
    }

    /// The goal of the present exercise, and what the last attempt lacked for it.
    pub fn goal(&self) -> Option<(&Goal, Option<Miss>)> {
        let goal = self.agent.exercise()?.goal.as_ref()?;
        Some((goal, self.standing.as_ref().and_then(|standing| standing.miss)))
    }

    /// How far the goal is, for the display after an attempt.
    pub fn goal_line(&self) -> Option<String> {
        self.standing.as_ref().map(practice::standing_line)
    }
}
