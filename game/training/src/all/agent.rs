//! Exercises from the player's own AI agent, which come as files. `coach` has their form.
//!
//! A plan's first start is worked out while the player drives on. During an exercise it then begins after the present
//! attempt, and at any other time it waits for the player's button.

#[cfg(test)]
mod tests;

use coach::{Attempt, Course, Exercise, First, Folder, Now, Page, Plan, Report, Shelf, Standing, Start, State, Step};
use exercise::{End, Outcome};
use session::{Beginning, Lesson, PracticeNow};
use tb_types::DT;
use telling::notice::LONG;
use telling::practice::{self, Them};

use super::making::{Passed, Task, WhyNot, BUSY};
use super::{Coming, Host, MadeFor, Gaze, Trainer};

pub(super) const OFF: &str = "The player has switched the agent off.";
pub(super) const NEWER: &str = "A newer one took its place.";
const RACES: &str = "The player is in a race, in a race weekend but not in its practice, online, or on their first drive, where there are no exercises.";
/// The display has room for so much, in characters.
const ROOM: usize = 240;

/// So long a notice stays, in s.
pub fn reading_time(text: &str) -> f64 {
    LONG.max(0.07 * text.chars().count() as f64)
}

/// What became of a plan as it came.
#[derive(Debug, PartialEq)]
pub(super) enum Taken {
    Refused,
    /// With the notice of a page, if there was one.
    Yes(Option<String>),
}

/// A plan of the agent's, which has an exercise.
#[derive(Clone)]
pub struct Told {
    /// The plan's name, for the report.
    name: String,
    /// It shows at once, and again with what is said next.
    message: Option<String>,
    made_for: MadeFor,
    /// The newest page as it came. A later one may explain it.
    page_before: u32,
    /// Without its message, for when `made_for` holds no more.
    plan: Plan,
}

impl Told {
    pub(super) fn plan(&self) -> &str {
        &self.name
    }

    pub fn title(&self) -> &str {
        self.plan.exercises.first().map_or("", |exercise| exercise.title.as_str())
    }

    /// How many exercises it has.
    pub fn length(&self) -> usize {
        self.plan.exercises.len()
    }
}

fn text_of(exercise: &Exercise, is_mph: bool) -> String {
    let note = exercise.note.as_ref().map_or(String::new(), |note| format!(". {}", note.trim_end_matches('.')));
    let text = format!("{}{note}", exercise.title);
    // The pause has the goal in any case.
    let goal = exercise.goal.as_ref().map(|goal| format!("{text}. Goal: {}", practice::goal_text(goal, is_mph)));
    goal.filter(|whole| whole.chars().count() <= ROOM).unwrap_or(text)
}

pub(super) struct Agent {
    folder: Folder,
    pub(super) is_on: bool,
    /// They wait until the car and the track are there, the oldest first.
    plans: Vec<(String, Plan)>,
    job: Option<(Told, Task)>,
    /// It waits for the player.
    ready: Option<(Told, Vec<Lesson>)>,
    running: Option<(String, Course)>,
    /// `Told::page_before` of the plan that runs.
    pub(super) page_before: u32,
    /// A review opens in a moment, so nothing needs a notice that would be gone at once.
    is_review_due: bool,
    /// What the coach has said since the last review, which the next page has to have, after the name of its plan.
    pub(super) words: Option<(String, String)>,
}

impl Agent {
    pub(super) fn new(folder: Folder) -> Agent {
        Agent { folder, is_on: false, plans: Vec::new(), job: None, ready: None, running: None, page_before: 0, is_review_due: false, words: None }
    }

    pub(super) fn say(&mut self, host: &mut impl Host, plan: &str, state: State, reason: Option<String>) {
        host.log(&format!("Agent: {plan} is {}{}", state.name(), reason.as_ref().map_or(String::new(), |reason| format!(": {reason}"))));
        // What came with a plan that comes to nothing goes with it.
        if matches!(state, State::Refused | State::Replaced | State::Missed) {
            self.words.take_if(|(of, _)| of == plan);
        }
        self.folder.report(plan, Report::new(state, reason));
    }

    /// The exercise that runs is over, if it is one of the agent's.
    pub(super) fn end(&mut self, host: &mut impl Host, reason: &str) {
        if let Some((name, course)) = self.running.take() {
            host.log(&format!("Agent: {name} is over"));
            self.folder.report(&name, Report { state: State::Over, reason: Some(String::from(reason)), ..course.report().clone() });
        }
    }

    /// The first exercise of this plan begins, and `begin` says how.
    pub(super) fn start(&mut self, host: &mut impl Host, told: Told) {
        host.log(&format!("Agent: {} is running", told.name));
        self.page_before = told.page_before;
        self.running = Some((told.name, Course::new(told.plan)));
    }

    /// So many of the starts that this step wishes for can be driven.
    pub(super) fn count_starts(&mut self, step: Step, starts: usize) {
        if let Some((_, course)) = &mut self.running {
            course.count_starts(step, starts);
        }
    }

    /// The attempts to come begin so. Nothing happens if the exercise isn't the agent's.
    pub(super) fn begin(&mut self, step: Step, first: &Outcome, now: &Beginning) {
        let Some((name, course)) = &mut self.running else { return };
        let number = course.begin(
            step,
            First {
                number: 0,
                time: (first.end == End::Done).then_some(first.mark.ticks as f64 * DT),
                speed: now.start.speed,
                offset: now.start.place.offset,
                gear: now.start.gear,
            },
        );
        self.folder.begin(now.lesson, name, number);
        self.folder.report(name, course.report().clone());
    }

    pub(super) fn hear(&mut self, attempt: Attempt) -> Option<Standing> {
        let (name, course) = self.running.as_mut()?;
        let standing = course.hear(attempt);
        self.folder.report(name, course.report().clone());
        standing
    }

    /// The player looks back at this attempt.
    pub(super) fn review(&mut self, attempt: u32) {
        let Some((name, course)) = &mut self.running else { return };
        course.review(attempt);
        self.folder.report(name, course.report().clone());
    }

    pub(super) fn refuse(&mut self, host: &mut impl Host, step: Step, why: String) {
        let Some((name, course)) = &mut self.running else { return };
        host.log(&format!("Agent: exercise {} of {name} can't be made: {why}", step.at + 1));
        course.refuse(step, why);
        self.folder.report(name, course.report().clone());
    }

    /// The plan whose exercise runs.
    pub(super) fn present(&self) -> Option<&Course> {
        self.running.as_ref().map(|(_, course)| course)
    }

    /// Who drives an exercise first, at the speed that the agent wished for.
    pub(super) fn driver(&self) -> Them {
        match self.exercise().map(|exercise| &exercise.start) {
            Some(Start::Driven { .. }) => Them::Computer,
            _ => Them::FirstDrive,
        }
    }

    pub(super) fn exercise(&self) -> Option<&Exercise> {
        self.present()?.exercise()
    }

    pub(super) fn exercise_at(&self, at: usize) -> Option<&Exercise> {
        self.present()?.exercise_at(at)
    }

    pub(super) fn is_reached(&self) -> bool {
        self.present().is_some_and(|course| course.is_reached())
    }

    pub(super) fn after_goal(&self) -> Option<Step> {
        self.present()?.after_goal()
    }

    pub(super) fn next(&self) -> Option<Step> {
        self.present()?.next()
    }

    pub(super) fn to_prepare(&self) -> Option<Step> {
        self.present()?.to_prepare()
    }

    /// What the player reads as the exercise begins.
    pub(super) fn text(&self, is_mph: bool) -> Option<String> {
        let (course, exercise) = (self.present()?, self.exercise()?);
        let place = if course.length() > 1 { format!("{} of {}: ", course.now().at + 1, course.length()) } else { String::new() };
        Some(format!("{place}{}", text_of(exercise, is_mph)))
    }

    /// What hasn't begun and what the session hasn't got yet comes to nothing.
    fn forget(&mut self, host: &mut impl Host, state: State, reason: &str) {
        for (name, _) in std::mem::take(&mut self.plans) {
            self.say(host, &name, state, Some(String::from(reason)));
        }
        for told in self.take_made() {
            self.say(host, &told.name, state, Some(String::from(reason)));
        }
    }

    /// What is being made, and what waits for the player, the newest first.
    fn take_made(&mut self) -> Vec<Told> {
        let (job, ready) = (self.job.take().map(|(told, _)| told), self.ready.take().map(|(told, _)| told));
        job.into_iter().chain(ready).collect()
    }

    pub(super) fn leave(mut self, host: &mut impl Host, why: &str) -> Folder {
        self.folder.forget_lessons();
        self.forget(host, State::Missed, why);
        self.folder
    }

    pub(super) fn shelf(&self) -> Option<&Shelf> {
        self.is_on.then(|| self.folder.shelf())
    }

    /// By its number, also while the agent is switched off.
    pub(super) fn newest_page(&self) -> u32 {
        self.folder.shelf().pages().next().map_or(0, |kept| kept.number)
    }

    /// Whether an exercise is being made or waits for the player.
    fn has_waiting(&self) -> bool {
        self.job.is_some() || self.ready.is_some() || !self.plans.is_empty()
    }

    pub(super) fn read_page(&mut self, host: &mut impl Host, number: u32) {
        if self.folder.read_page(number) {
            host.log(&format!("Agent: the player has opened page {number}"));
        }
    }

    /// Beside a review it opens by itself. At any other time the player opens it, so they hear where it is.
    fn keep_page(&mut self, host: &mut impl Host, name: &str, page: Page) -> Option<String> {
        let sheets = host.sheets(&page);
        let mut told = None;
        if !(host.is_reviewing() || self.is_review_due) && host.gaze() != Gaze::Coach {
            let text = format!("New from your coach: {}{}", page.title.trim_end_matches('.'), way_to("look at it", host));
            let seconds = reading_time(&text);
            told = Some(text.clone());
            host.show(text, seconds);
        }
        host.log(&format!("Agent: {name} is a page of {} blocks on {sheets} sheets", page.blocks.len()));
        self.folder.keep_page(name, page, sheets);
        told
    }

    fn take_plan(&mut self, host: &mut impl Host, name: String, mut plan: Plan, now: &Now) -> Taken {
        let is_for_now = (&plan.track, &plan.car) == (&now.track, &now.car);
        let refused = if host.has_no_exercises() {
            Some(String::from(RACES))
        } else if !plan.exercises.is_empty() && !is_for_now {
            Some(format!("The player has {} on {} now. They can change it on the start screen.", now.car, now.track))
        } else {
            None
        };
        if refused.is_some() {
            self.say(host, &name, State::Refused, refused);
            return Taken::Refused;
        }
        if let Some(page) = plan.page.take() {
            return Taken::Yes(self.keep_page(host, &name, page));
        }
        let message = plan.message.take();
        // On the page of a review it stands there.
        let is_review_due = self.is_review_due;
        let show = |host: &mut _| show_message(host, message.as_deref().filter(|_| !is_review_due));
        let Some(exercise) = plan.exercises.first() else {
            show(host);
            self.say(host, &name, State::Shown, None);
            return Taken::Yes(None);
        };
        let task = match Task::of(host, exercise) {
            Ok(task) => task,
            Err(why) => {
                self.say(host, &name, State::Refused, Some(why));
                return Taken::Refused;
            }
        };
        show(host);
        let made_for = host.made_for(matches!(exercise.start, Start::Driven { .. }));
        self.say(host, &name, State::Waiting, None);
        // Only one is made at a time. What is ready stays until this one is.
        if let Some((older, _)) = self.job.replace((Told { name, message, made_for, page_before: self.newest_page(), plan }, task)) {
            self.say(host, &older.name, State::Replaced, Some(String::from(NEWER)));
        }
        Taken::Yes(None)
    }
}

fn show_message(host: &mut impl Host, message: Option<&str>) {
    if let Some(message) = message.filter(|_| !host.is_reviewing()) {
        host.show(String::from(message), reading_time(message));
    }
}

/// Its button is in the pause and on the start screen. Whoever is there already needn't pause.
fn way_to(what: &str, host: &impl Host) -> String {
    if host.gaze() == Gaze::Menu { String::from(".") } else { format!(". Pause to {what}.") }
}

impl Trainer {
    /// Once per frame, `seconds` after the last: takes up new plans. `now` needn't say what runs.
    pub fn follow(&mut self, host: &mut impl Host, seconds: f64, now: Now) {
        let number = |course: &Course| (course.now().at as u32).saturating_add(1);
        let running = self.agent.running.as_ref().map(|(name, course)| (name.clone(), number(course)));
        let now = Now { running, ..now };
        self.agent.is_on = now.is_agent_on;
        // What waits already still counts until an exercise of this one can begin.
        let plan = self.agent.folder.pass(host.laps().1, seconds, &now);
        self.agent.plans.extend(plan);
        if let Some(message) = self.agent.folder.failed() {
            content::complain(&message);
        }
        if !now.is_agent_on {
            self.agent.forget(host, State::Refused, OFF);
            self.agent.end(host, OFF);
            self.agent.words = None;
            self.next.take_if(|next| !next.is_wanted || next.step.at != self.present.step.at);
            for (number, coming) in &self.coming {
                let is_agents = match coming {
                    Coming::Agent { is_next, .. } => *is_next,
                    Coming::Step { step, .. } => step.at != self.present.step.at,
                    _ => false,
                };
                if is_agents {
                    host.drop_next(*number);
                }
            }
        }
        let (laps, store) = host.laps();
        for (lesson, number, bytes) in laps.take_attempts(|lesson| self.agent.folder.plan_of(lesson).is_some()) {
            self.agent.folder.keep_path(store, lesson, number, bytes);
        }
        if !host.is_changing() {
            self.renew(host);
            for (name, plan) in std::mem::take(&mut self.agent.plans) {
                self.take_up(host, name, plan, &now);
            }
        }
        self.take_job(host);
    }

    fn take_up(&mut self, host: &mut impl Host, name: String, plan: Plan, now: &Now) {
        let message = plan.message.clone();
        self.agent.is_review_due = self.reviewer.is_due;
        let Taken::Yes(notice) = self.agent.take_plan(host, name.clone(), plan, now) else { return };
        if let Some(message) = message {
            match &mut self.reviewer.review {
                Some(review) if host.is_reviewing() => review.words = Some(message),
                // What is there already may not have been seen yet. Two of the longest messages have room.
                Some(review) if self.reviewer.is_due => {
                    let both = review.words.take().map(|words| format!("{words} {message}"));
                    review.words = both.filter(|both| both.chars().count() <= 2 * ROOM + 1).or(Some(message));
                }
                // They read it as a notice now, and once more on the page that comes next, if there is an exercise for it.
                _ if self.agent.has_waiting() || matches!(self.now, PracticeNow::On(_)) => (self.agent.words, self.told) = (Some((name, message.clone())), Some(message)),
                _ => {}
            }
        }
        self.told = notice.or(self.told.take());
    }

    /// The exercise is over. The words may still be about one that waits.
    pub(super) fn drop_words(&mut self) {
        if !self.agent.has_waiting() {
            self.agent.words = None;
        }
    }

    /// What was made for another car or setup is made once more, for what the player has now. If that can't be, it is refused
    /// with the reason. After a race the player may have what they had before it.
    fn renew(&mut self, host: &mut impl Host) {
        let made = self.agent.job.as_ref().map(|(told, _)| told).into_iter().chain(self.agents_exercise());
        if host.has_no_exercises() || !made.into_iter().any(|told| told.made_for != host.made_for(told.made_for.set.is_some())) {
            return;
        }
        for told in self.agent.take_made() {
            self.agent.plans.insert(0, (told.name, told.plan));
        }
    }

    /// Goes on with what is being made, and gives it to the session or to the player once it is there.
    fn take_job(&mut self, host: &mut impl Host) {
        let Some((told, task)) = self.agent.job.take() else { return };
        let starts = match task.pass(host, false) {
            Passed::Still(task) => {
                self.agent.job = Some((told, task));
                return;
            }
            Passed::Done(Ok(starts)) => starts,
            Passed::Done(Err(why)) => {
                let why = match why {
                    WhyNot::Told(why) => why,
                    WhyNot::Busy => format!("{BUSY} Try it again."),
                    WhyNot::Faster(..) => String::from("That start can't be made."),
                };
                // An open review has them already.
                if let Some(review) = &mut self.reviewer.review {
                    review.words.take_if(|words| told.message.as_ref() == Some(words));
                }
                return self.agent.say(host, &told.name, State::Refused, Some(why));
            }
        };
        let Some(first) = starts.first().cloned() else { return };
        if let Some((older, _)) = self.agent.ready.take() {
            self.agent.say(host, &older.name, State::Replaced, Some(String::from(NEWER)));
        }
        let wishes = told.plan.exercises.first().map_or(1, |exercise| exercise.wishes().len());
        let some = if starts.len() < wishes { format!(" Of {wishes} starts in that range, {} can be driven.", starts.len()) } else { String::new() };
        if matches!(self.now, PracticeNow::On(_)) {
            let when = if self.waits_in_review(host) {
                "as soon as the player goes on from the review"
            } else if !self.is_driving() && host.gaze() == Gaze::Coach {
                "as soon as the player goes on from the page that they read now"
            } else {
                "after the present attempt"
            };
            self.agent.say(host, &told.name, State::Waiting, Some(format!("It is ready, and begins {when}.{some}")));
            let lesson = self.number(first, Coming::Agent { told, starts, is_next: true });
            host.practise_next(lesson);
            return;
        }
        let how = format!("It is ready. The player begins it with a button, in the pause or on the start screen.{some}");
        self.agent.say(host, &told.name, State::Waiting, Some(how));
        // In a race it waits until that is over, without a word.
        if !host.has_no_exercises() && host.gaze() != Gaze::Coach {
            let what = if told.length() > 1 { format!("{} exercises", told.length()) } else { String::from("an exercise") };
            let text = format!("Your coach has {what} for you: {}{}", told.title().trim_end_matches('.'), way_to("start it", host));
            let text = told.message.as_ref().map_or(text.clone(), |message| format!("{text} {message}"));
            let seconds = reading_time(&text);
            self.tell(host, text, seconds);
        }
        self.agent.ready = Some((told, starts));
    }

    /// The exercise that waits for the player's button.
    pub fn agents_exercise(&self) -> Option<&Told> {
        self.agent.ready.as_ref().map(|(told, _)| told)
    }

    /// Whether one is on its way there.
    pub fn is_making_agents(&self) -> bool {
        self.agent.job.is_some() || !self.agent.plans.is_empty()
    }

    /// The agent's plan that runs.
    pub fn agents_present(&self) -> Option<&Course> {
        self.agent.present()
    }

    /// The player's button. False if there is none now, and then a notice says so.
    pub fn begin_agents(&mut self, host: &mut impl Host) -> bool {
        // The car or its setup may be another one since the last frame. `follow` then sees to it in the next.
        let is_for_now = |told: &Told| !host.is_changing() && told.made_for == host.made_for(told.made_for.set.is_some());
        if !self.agents_exercise().is_some_and(is_for_now) {
            let is_coming = self.agent.ready.is_some() || self.agent.job.is_some() || !self.agent.plans.is_empty();
            let text = if is_coming { "Your coach's exercise isn't ready for this car yet" } else { "Your coach's exercise was for another car" };
            host.show(String::from(text), LONG);
            return false;
        }
        let Some((told, starts)) = self.agent.ready.take() else { return false };
        let Some(first) = starts.first().cloned() else { return false };
        let lesson = self.number(first, Coming::Agent { told, starts, is_next: false });
        host.practise(lesson);
        true
    }
}
