//! Exercises from the player's own AI agent, which come as files. `coach` has their form, and docs/PRACTICE-AGENT.md the
//! reasons.
//!
//! A plan's start is worked out while the player drives on. During an exercise it then begins after the present attempt, and
//! at any other time it waits for the player's button.

use super::{new_tyres, Coming, Game, Search, Wished};
use crate::files::{making, stem, Making};
use crate::notice::LONG;
use crate::practice;
use crate::recording;
use crate::starts::{Ground, Usual};
use crate::{complain, say};
use coach::{Exercise, Folder, Now, Part, Plan, Report, Start, State};
use car_file::Setup;
use exercise::{End, Outcome};
use laps::{Film, Opening, Playing};
use pages::Wanted;
use session::{Beginning, Lesson, NewTyres, NoLesson, PracticeNow, Spot};
use settings::Setting;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tb_types::{Aids, DT};

const OFF: &str = "The player has switched the agent off.";
const NEWER: &str = "A newer one took its place.";
const RACES: &str = "The player is in a race, a race weekend or online, where there are no exercises.";

/// What the player reads of an exercise.
#[derive(Clone)]
pub struct Told {
    /// The name of the plan, for the report.
    plan: String,
    pub title: String,
    pub note: Option<String>,
    /// It shows at once, and again with what is said next.
    message: Option<String>,
    made_for: MadeFor,
    /// The plan again, but without its message, for when `made_for` holds no more.
    wanted: Plan,
}

#[derive(Clone, PartialEq)]
struct MadeFor {
    /// Its name, and its number, which changes with its file.
    car: (String, u64),
    /// What the player has set, which a plan may leave as it is. A piece of a lap has all of that itself.
    set: Option<(Setup, Aids, bool, bool)>,
}

impl Told {
    pub fn text(&self) -> String {
        self.note.as_ref().map_or(self.title.clone(), |note| format!("{}. {note}", self.title))
    }
}

/// So long a notice stays, in s.
pub(super) fn reading_time(text: &str) -> f64 {
    LONG.max(0.07 * text.chars().count() as f64)
}

enum Task {
    /// The lap is on its way from the disk, and the times are those of the piece in s.
    Opening { opening: Opening, lap: String, from: f64, to: f64 },
    Recorded(Search),
    Driven { making: Making<Result<Lesson, String>>, _wish: Wished },
}

pub(super) struct Agent {
    pub(super) folder: Folder,
    /// They wait until the car and the track are there, the oldest first.
    plans: Vec<(String, Plan)>,
    job: Option<(Told, Task)>,
    /// It waits for the player.
    ready: Option<(Told, Lesson)>,
    running: Option<(Told, Report)>,
}

impl Agent {
    pub(super) fn new(folder: Folder) -> Agent {
        Agent { folder, plans: Vec::new(), job: None, ready: None, running: None }
    }

    fn say(&mut self, plan: &str, state: State, reason: Option<String>) {
        say(&format!("Agent: {plan} is {}{}", state.name(), reason.as_ref().map_or(String::new(), |reason| format!(": {reason}"))));
        self.folder.report(plan, Report::new(state, reason));
    }

    /// The exercise that runs is over, if it is one of the agent's.
    pub(super) fn end(&mut self, reason: &str) {
        if let Some((told, mut report)) = self.running.take() {
            say(&format!("Agent: {} is over", told.plan));
            (report.state, report.reason) = (State::Over, Some(String::from(reason)));
            self.folder.report(&told.plan, report);
        }
    }

    pub(super) fn begin(&mut self, told: Told, first: &Outcome, now: &Beginning) {
        say(&format!("Agent: {} is running", told.plan));
        let part = Part {
            first_time: (first.end == End::Done).then_some(first.mark.ticks as f64 * DT),
            speed: now.start.speed,
            offset: now.start.place.offset,
            gear: now.start.gear,
            attempts: Vec::new(),
        };
        let report = Report { state: State::Running, reason: None, parts: vec![part] };
        self.folder.report(&told.plan, report.clone());
        self.folder.begin(now.lesson, &told.plan);
        self.running = Some((told, report));
    }

    pub(super) fn hear(&mut self, outcome: &Outcome) {
        let Some((told, report)) = &mut self.running else { return };
        let Some(part) = report.parts.last_mut() else { return };
        part.attempts.push(practice::attempt_of(outcome));
        if part.attempts.len() > coach::MOST_ATTEMPTS {
            part.attempts.remove(0);
        }
        self.folder.report(&told.plan, report.clone());
    }

    /// What hasn't begun and what the session hasn't got yet comes to nothing.
    fn forget(&mut self, state: State, reason: &str) {
        for (name, _) in std::mem::take(&mut self.plans) {
            self.say(&name, state, Some(String::from(reason)));
        }
        for told in self.take_made() {
            self.say(&told.plan, state, Some(String::from(reason)));
        }
    }

    /// What is being made, and what waits for the player, the newest first.
    fn take_made(&mut self) -> Vec<Told> {
        let (job, ready) = (self.job.take().map(|(told, _)| told), self.ready.take().map(|(told, _)| told));
        job.into_iter().chain(ready).collect()
    }

    /// The session had it, and won't begin it any more.
    pub(super) fn drop_coming(&mut self, coming: Coming, state: State, reason: &str) {
        if let Coming::Agent { told, .. } = coming {
            self.say(&told.plan, state, Some(String::from(reason)));
        }
    }
}

impl Game<'_> {
    /// Once per frame, after the notes.
    pub(super) fn follow_agent(&mut self, seconds: f64) {
        let now = Now {
            time: recording::seconds_since_1970(),
            program: self.label.program.clone(),
            track: self.label.track_name.clone(),
            car: self.car_name(),
            weather: self.options.weather,
            is_agent_on: self.settings.present().is_on(Setting::Agent),
            running: self.agent.running.as_ref().map(|(told, _)| (told.plan.clone(), 1)),
        };
        // What waits already still counts until an exercise of this one can begin.
        let plan = self.agent.folder.pass(&self.store, seconds, &now);
        self.agent.plans.extend(plan);
        if let Some(message) = self.agent.folder.failed() {
            complain(&message);
        }
        if !now.is_agent_on {
            self.agent.forget(State::Refused, OFF);
            self.agent.end(OFF);
            for (number, coming) in &self.coming {
                if matches!(coming, Coming::Agent { is_next: true, .. }) {
                    self.session.drop_next(*number);
                }
            }
        }
        for (lesson, number, bytes) in self.laps.take_attempts(|lesson| self.agent.folder.plan_of(lesson).is_some()) {
            self.agent.folder.keep_path(&self.store, lesson, number, bytes);
        }
        if !self.is_changing() {
            let made = self.agent.job.as_ref().map(|(told, _)| told).into_iter().chain(self.agents_exercise());
            // After a race the player may have what they had before it.
            if !self.has_no_exercises() && made.into_iter().any(|told| told.made_for != self.made_for(told.made_for.set.is_some())) {
                // Once more, for what the player has now. If that can't be, it is refused with the reason.
                for told in self.agent.take_made() {
                    self.agent.plans.insert(0, (told.plan, told.wanted));
                }
            }
            for (name, plan) in std::mem::take(&mut self.agent.plans) {
                self.take_plan(name, plan, &now);
            }
        }
        self.take_job();
    }

    fn car_name(&self) -> String {
        String::from(stem(self.options.garage.path(self.car)))
    }

    /// The present car, and what the player has set for it if `is_set`.
    fn made_for(&self, is_set: bool) -> MadeFor {
        let set = is_set.then(|| {
            let settings = self.settings.present();
            (self.setups.on().clone(), self.aids(), settings.is_on(Setting::Automatic), new_tyres(settings) == NewTyres::Cold)
        });
        MadeFor { car: (self.car_name(), self.laps.last_car().number), set }
    }

    fn has_no_exercises(&self) -> bool {
        self.is_race || self.is_show || self.is_online || self.weekend.is_some()
    }

    fn take_plan(&mut self, name: String, plan: Plan, now: &Now) {
        let is_for_now = (&plan.track, &plan.car) == (&now.track, &now.car);
        let refused = if self.has_no_exercises() {
            Some(String::from(RACES))
        } else if !plan.exercises.is_empty() && !is_for_now {
            Some(format!("The player has {} on {} now. They can change it on the start screen.", now.car, now.track))
        } else {
            plan.not_yet().map(String::from)
        };
        if refused.is_some() {
            return self.agent.say(&name, State::Refused, refused);
        }
        let Some(exercise) = plan.exercises.first() else {
            self.notice_long(plan.message.unwrap_or_default());
            return self.agent.say(&name, State::Shown, None);
        };
        let task = match self.task_of(exercise) {
            Ok(task) => task,
            Err(why) => return self.agent.say(&name, State::Refused, Some(why)),
        };
        let made_for = self.made_for(matches!(exercise.start, Start::Driven { .. }));
        let wanted = Plan { message: None, ..plan.clone() };
        let told = Told { plan: name, title: exercise.title.clone(), note: exercise.note.clone(), message: plan.message.clone(), made_for, wanted };
        if let Some(message) = plan.message {
            self.notice_long(message);
        }
        self.agent.say(&told.plan, State::Waiting, None);
        // Only one is made at a time. What is ready stays until this one is.
        if let Some((older, _)) = self.agent.job.replace((told, task)) {
            self.agent.say(&older.plan, State::Replaced, Some(String::from(NEWER)));
        }
    }

    fn task_of(&mut self, exercise: &Exercise) -> Result<Task, String> {
        if let Start::Piece { lap, from, to } = &exercise.start {
            match self.laps.list().lines.iter().find(|line| line.name == *lap) {
                None => return Err(format!("There is no lap {lap} of this track and car.")),
                Some(line) if !line.is_current => {
                    return Err(String::from("The driving, the car or the track has changed since that lap. Set a start by its place."))
                }
                Some(_) => {}
            }
            return match self.laps.film(&self.store, lap) {
                Ok(film) => self.piece_of(film, lap, *from, *to),
                Err(opening) => Ok(Task::Opening { opening, lap: lap.clone(), from: *from, to: *to }),
            };
        }
        let (Some(track), Some(track_path)) = (self.painter.track().clone(), self.options.track.clone()) else {
            return Err(String::from("There is no track."));
        };
        let dressed = self.setups.dressed();
        let ground = Ground { track, track_path, car_path: String::from(self.options.garage.path(self.car)), car: dressed.text };
        let usual = Usual {
            bare_car: dressed.own,
            setup: self.setups.on().clone(),
            setups: self.setups.all(),
            aids: self.aids(),
            is_automatic: self.settings.present().is_on(Setting::Automatic),
            has_cold_tyres: new_tyres(self.settings.present()) == NewTyres::Cold,
        };
        let (is_wanted, exercise) = (Arc::new(AtomicBool::new(true)), exercise.clone());
        let _wish = Wished(is_wanted.clone());
        let making = making(move || ground.of_plan(&exercise, &usual, || is_wanted.load(Ordering::Relaxed)));
        Ok(Task::Driven { making, _wish })
    }

    fn piece_of(&self, film: Film, lap: &str, from: f64, to: f64) -> Result<Task, String> {
        let mut playing = Playing::new(film);
        let length = playing.length() * DT;
        if to > length {
            return Err(format!("That lap is only {length:.3} s long."));
        }
        let mut spot = |seconds: f64| {
            playing.leap((seconds / DT).round());
            let seen = playing.around().1;
            Spot { snapshot: seen.snapshot, is_automatic: seen.is_automatic }
        };
        let wanted = Wanted { lap: Some(String::from(lap)), from: spot(from), to: spot(to) };
        self.search_for(wanted).map(Task::Recorded).ok_or_else(|| String::from("There is no track."))
    }

    /// Goes on with what is being made, and gives it to the session or to the player once it is there.
    fn take_job(&mut self) {
        let Some((told, task)) = self.agent.job.take() else { return };
        let made = match task {
            Task::Opening { mut opening, lap, from, to } => match opening.take() {
                None if opening.put_off().is_some() => Err(String::from("The disk is busy. Try it again.")),
                None => {
                    self.agent.job = Some((told, Task::Opening { opening, lap, from, to }));
                    return;
                }
                Some(Err(why)) => Err(format!("That lap can't be read: {why}")),
                Some(Ok(film)) => match self.piece_of(film, &lap, from, to) {
                    Ok(task) => {
                        self.agent.job = Some((told, task));
                        return;
                    }
                    Err(why) => Err(why),
                },
            },
            Task::Recorded(search) if !search.making.is_done() => {
                self.agent.job = Some((told, Task::Recorded(search)));
                return;
            }
            Task::Recorded(search) => search.making.take().and_then(|found| {
                found.map_err(|why| match why {
                    NoLesson::NotThere => String::from("The recording of that lap is gone. Set a start by its place."),
                    why => format!("{} ({why:?})", practice::why_not(why)),
                })
            }),
            Task::Driven { making, _wish } if !making.is_done() => {
                self.agent.job = Some((told, Task::Driven { making, _wish }));
                return;
            }
            Task::Driven { making, .. } => making.take().and_then(|made| made),
        };
        if let (Ok(_), Some((older, _))) = (&made, self.agent.ready.take_if(|_| made.is_ok())) {
            self.agent.say(&older.plan, State::Replaced, Some(String::from(NEWER)));
        }
        match made {
            Ok(lesson) if matches!(self.practice, PracticeNow::On(_)) => {
                let car = lesson.file().cloned();
                self.agent.say(&told.plan, State::Waiting, Some(String::from("It is ready, and begins after the present attempt.")));
                let lesson = self.number(lesson, Coming::Agent { told, car, is_next: true });
                self.session.practise_next(lesson);
            }
            Ok(lesson) => {
                let how = "It is ready. The player begins it with a button, in the pause or on the start screen.";
                self.agent.say(&told.plan, State::Waiting, Some(String::from(how)));
                // In a race it waits until that is over, without a word.
                if !self.has_no_exercises() {
                    let text = format!("Your agent has an exercise for you, in the pause and on the start screen: {}.", told.title);
                    self.notice_long(told.message.as_ref().map_or(text.clone(), |message| format!("{text} {message}")));
                }
                self.agent.ready = Some((told, lesson));
            }
            Err(why) => self.agent.say(&told.plan, State::Refused, Some(why)),
        }
    }

    /// The exercise that waits for the player's button.
    pub fn agents_exercise(&self) -> Option<&Told> {
        self.agent.ready.as_ref().map(|(told, _)| told)
    }

    /// The agent's exercise that runs.
    pub fn agents_present(&self) -> Option<&Told> {
        self.agent.running.as_ref().map(|(told, _)| told)
    }

    /// The player's button. False if there is none now, and then a notice says so.
    pub fn begin_agents_exercise(&mut self) -> bool {
        // The car or its setup may be another one since the last frame. `follow_agent` then sees to it in the next.
        let is_for_now = |told: &Told| !self.is_changing() && told.made_for == self.made_for(told.made_for.set.is_some());
        if !self.agents_exercise().is_some_and(is_for_now) {
            let is_coming = self.agent.ready.is_some() || self.agent.job.is_some() || !self.agent.plans.is_empty();
            let text = if is_coming { "Your agent's exercise isn't ready for this car yet" } else { "Your agent's exercise was for another car" };
            self.notice.show(self.painter.hud(), String::from(text), LONG);
            return false;
        }
        let Some((told, lesson)) = self.agent.ready.take() else { return false };
        let car = lesson.file().cloned();
        let lesson = self.number(lesson, Coming::Agent { told, car, is_next: false });
        self.session.practise_lesson(lesson);
        true
    }

    /// One that waited for the end of an attempt, and that the session has dropped.
    pub(super) fn hear_dropped(&mut self, number: u32) {
        let is_gone = |(other, coming): &(u32, Coming)| {
            *other <= number && matches!(coming, Coming::Start(_) | Coming::Agent { is_next: true, .. })
        };
        while let Some(at) = self.coming.iter().position(is_gone) {
            let (gone, coming) = self.coming.remove(at);
            if self.coming.iter().any(|(other, _)| *other > gone) {
                self.agent.drop_coming(coming, State::Replaced, NEWER);
            } else if self.settings.present().is_on(Setting::Agent) {
                self.agent.drop_coming(coming, State::Missed, "The player ended the exercise before it began.");
            } else {
                self.agent.drop_coming(coming, State::Refused, OFF);
            }
        }
        if self.nearing.is_none() {
            self.next_speed = self.coming_speed();
        }
    }

    /// Before this game ends. The program goes on if `is_for_track`, on another track.
    pub(super) fn leave_agent(&mut self, is_for_track: bool) {
        let why = if is_for_track { "The player has gone to another track." } else { "The player closed the game." };
        self.agent.end(why);
        self.agent.folder.forget_lessons();
        for (_, coming) in std::mem::take(&mut self.coming) {
            self.agent.drop_coming(coming, State::Missed, why);
        }
        self.agent.forget(State::Missed, why);
    }

    /// It stays long enough to be read.
    pub(super) fn notice_long(&mut self, text: String) {
        let seconds = reading_time(&text);
        self.notice.show(self.painter.hud(), text, seconds);
    }
}
