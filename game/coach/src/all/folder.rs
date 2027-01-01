//! The game's side of the folder: finds new plans, and writes what became of them and what the game is doing.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use store::{Answer, Outcome, Problem, Store, Ticket};

use super::{name_of_first, name_of_path, Now, Page, Plan, Report, Shelf, State, FOLDER, MOST_PATHS, MOST_PLANS_WITH_PATHS, NOW, NOW_NAME, PATH, PLAN, REPORT};

/// It looks for new plans so often, in s.
const LOOKS_EVERY: f64 = 1.0;
/// And writes what the game is doing so often, if nothing changes.
const TELLS_EVERY: f64 = 10.0;
/// More plans than this aren't kept.
const MOST_PLANS: usize = 100;
/// More aren't deleted at once, or the store would be too busy for anything else.
const MOST_DELETED: usize = 8;

/// So many of the last exercises may still get the path of an attempt.
const MOST_BEGUN: usize = 4;

/// The answers that it waits for.
struct Look {
    plans: Ticket,
    reports: Ticket,
    /// Only if there may be too many of them.
    paths: Option<Ticket>,
    found: Option<Outcome>,
}

/// Which plan is new, and what the game has said of each.
pub struct Folder {
    is_on: bool,
    /// Until the next look and the next note, in s.
    look_in: f64,
    tell_in: f64,
    look: Option<Look>,
    /// Plans that were there at the first look were written while nobody read them.
    has_looked: bool,
    /// Plans of earlier games whose results may lack a last word. `None` before the first look of all.
    old: Option<Vec<String>>,
    reading_old: Option<(String, Ticket)>,
    /// New plans that are still to be read, the oldest first.
    unread: VecDeque<String>,
    reading: Option<(String, Ticket)>,
    /// What isn't a page waits until those after it are read, since a newer one may take its place.
    held: Option<(String, Plan)>,
    /// Plans that need no more reading, by name.
    known: Vec<String>,
    /// Paths of older plans may be there.
    may_have_old_paths: bool,
    told: Option<Now>,
    /// Reports that aren't written yet, one for each plan.
    waiting: VecDeque<(String, Report)>,
    /// The last exercises that began: the number of the lesson, the name of the plan and the number of its start. The path of an attempt comes a
    /// frame after its result, and then another one may run. None while the agent is off.
    begun: Vec<(u32, String, u32)>,
    writing: Option<(String, Ticket)>,
    failed: Option<String>,
    shelf: Shelf,
}

impl Folder {
    pub fn new() -> Folder {
        Folder {
            is_on: false,
            look_in: 0.0,
            tell_in: 0.0,
            look: None,
            has_looked: false,
            old: None,
            reading_old: None,
            unread: VecDeque::new(),
            reading: None,
            held: None,
            known: Vec::new(),
            may_have_old_paths: true,
            told: None,
            waiting: VecDeque::new(),
            begun: Vec::new(),
            writing: None,
            failed: None,
            shelf: Shelf::default(),
        }
    }

    /// Once per frame, `seconds` after the last. Gives a plan that is new and good, by the name under which to report on it.
    /// While `now` says that the agent is off, nothing is read, and what comes meanwhile is missed.
    pub fn pass(&mut self, store: &Store, seconds: f64, now: &Now) -> Option<(String, Plan)> {
        if !store.has_folder() {
            return None;
        }
        self.tell(store, seconds, now);
        self.write(store);
        if now.is_agent_on != self.is_on {
            self.is_on = now.is_agent_on;
            (self.look, self.has_looked, self.look_in) = (None, false, 0.0);
            // Nobody has said anything of these yet.
            self.unread.clear();
            let (reading, held) = (self.reading.take().map(|(name, _)| name), self.held.take().map(|(name, _)| name));
            self.known.retain(|known| reading.as_ref() != Some(known) && held.as_ref() != Some(known));
        }
        if !self.is_on {
            self.begun.clear();
            return None;
        }
        self.look_in -= seconds;
        if self.look.is_none() && self.reading.is_none() && self.unread.is_empty() && self.look_in <= 0.0 {
            self.look_in = LOOKS_EVERY;
            let paths = self.may_have_old_paths.then(|| store.list(&PATH, FOLDER));
            self.look = Some(Look { plans: store.list(&PLAN, FOLDER), reports: store.list(&REPORT, FOLDER), paths, found: None });
        }
        self.take_look(store);
        self.end_old(store);
        self.take_plan(store)
    }

    /// What became of a plan. The last word of each counts.
    pub fn report(&mut self, name: &str, report: Report) {
        match self.waiting.iter_mut().find(|(other, _)| other == name) {
            Some((_, waiting)) => *waiting = report,
            None => self.waiting.push_back((String::from(name), report)),
        }
    }

    /// An exercise of the plan begins as the lesson of this number, from the start `first` of its report.
    pub fn begin(&mut self, lesson: u32, name: &str, first: u32) {
        self.begun.push((lesson, String::from(name), first));
        self.begun.drain(..self.begun.len().saturating_sub(MOST_BEGUN));
    }

    /// On the next track, the numbers of the lessons begin anew.
    pub fn forget_lessons(&mut self) {
        self.begun.clear();
    }

    /// The name of the plan that a lesson is of. `None` if it isn't the agent's, or if the agent has been switched off since.
    pub fn plan_of(&self, lesson: u32) -> Option<&str> {
        self.begun.iter().find(|(begun, _, _)| *begun == lesson).map(|(_, name, _)| name.as_str())
    }

    /// How an attempt of the lesson was driven, as a file. 0 is the first drive from its start.
    pub fn keep_path(&self, store: &Store, lesson: u32, attempt: u32, bytes: Vec<u8>) {
        let Some((_, name, first)) = self.begun.iter().find(|(begun, _, _)| *begun == lesson) else { return };
        let (name_of, number): (fn(&str, u32) -> String, u32) = if attempt == 0 { (name_of_first, *first) } else { (name_of_path, attempt) };
        // An agent can do without it, so nobody hears of it if that fails.
        let _ = store.write(&PATH, &path(&name_of(name, number)), bytes);
        if number > MOST_PATHS {
            let _ = store.delete(&PATH, &path(&name_of(name, number - MOST_PATHS)));
        }
    }

    /// The player may look at it from now on.
    pub fn keep_page(&mut self, name: &str, page: Page, sheets: usize) {
        let reason = format!("{} The player hasn't opened it yet.", taking(sheets));
        for gone in self.shelf.put(name, page, sheets).into_iter().filter(|kept| !kept.is_read) {
            self.report(&gone.plan, Report::new(State::Missed, Some(String::from("Newer pages took its place before the player opened it."))));
        }
        self.report(name, Report::new(State::Waiting, Some(reason)));
    }

    /// The player sees this page, which the agent hears once. True if it is the first time.
    pub fn read_page(&mut self, number: u32) -> bool {
        let Some(kept) = self.shelf.read(number) else { return false };
        let (name, reason) = (kept.plan.clone(), format!("{} The player has opened it.", taking(kept.sheets)));
        self.report(&name, Report::new(State::Shown, Some(reason)));
        true
    }

    pub fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    /// Why a result can't be written, once.
    pub fn failed(&mut self) -> Option<String> {
        self.failed.take()
    }

    /// Before the store ends: all that is still to be said, and that the game is closed.
    pub fn close(&mut self, store: &Store) {
        let unread: Vec<String> = self.shelf.pages().filter(|kept| !kept.is_read).map(|kept| kept.plan.clone()).collect();
        for name in unread {
            self.report(&name, Report::new(State::Missed, Some(String::from("The player closed the game without opening it."))));
        }
        for (name, report) in std::mem::take(&mut self.waiting) {
            let _ = store.write(&REPORT, &path(&name), report.text().into_bytes());
        }
        if self.told.is_some() {
            let _ = store.delete(&NOW, NOW_NAME);
        }
    }

    /// Without the agent, no file is made. Once it is switched off, the last note says so.
    fn tell(&mut self, store: &Store, seconds: f64, now: &Now) {
        self.tell_in -= seconds;
        let is_news = match &self.told {
            None => now.is_agent_on,
            Some(told) => Now { time: told.time, ..now.clone() } != *told || (now.is_agent_on && self.tell_in <= 0.0),
        };
        if is_news {
            self.tell_in = TELLS_EVERY;
            self.told = Some(now.clone());
            let _ = store.write(&NOW, NOW_NAME, now.text().into_bytes());
        }
    }

    fn write(&mut self, store: &Store) {
        if let Some((name, ticket)) = &self.writing {
            let Some(outcome) = ticket.take() else { return };
            if let Err(problem) = outcome {
                self.failed = Some(format!("The result of the agent's exercise {name} isn't saved: {problem:?}"));
            }
            self.writing = None;
        }
        if let Some((name, report)) = self.waiting.pop_front() {
            let ticket = store.write(&REPORT, &path(&name), report.text().into_bytes());
            self.writing = Some((name, ticket));
        }
    }

    fn take_look(&mut self, store: &Store) {
        let Some(look) = &mut self.look else { return };
        if look.found.is_none() {
            look.found = look.plans.take();
        }
        if look.found.is_none() {
            return;
        }
        let Some(reports) = look.reports.take() else { return };
        // Asked for first, so it is there by now.
        let paths = look.paths.take().and_then(|ticket| ticket.take());
        let plans = look.found.take();
        self.look = None;
        // Without both lists nobody knows what is new. The next look may have them.
        let (Some(Ok(Answer::Files(plans))), Ok(Answer::Files(reports))) = (plans, reports) else { return };
        // The time stands at the beginning of the names, so the last one is the newest.
        let mut plans: Vec<String> = plans.into_iter().map(|entry| entry.name).collect();
        self.known.retain(|name| plans.contains(name));
        self.tidy(store, &mut plans);
        if let Some(Ok(Answer::Files(paths))) = paths {
            let names: Vec<String> = paths.into_iter().map(|entry| entry.name).collect();
            let plan_of = |name: &str| name.rsplit_once('-').map(|(plan, _)| String::from(plan));
            // Words and refused ones have none, and don't count.
            let mut with_paths: Vec<&String> = plans.iter().filter(|plan| names.iter().any(|name| plan_of(name).as_ref() == Some(plan))).collect();
            with_paths.drain(..with_paths.len().saturating_sub(MOST_PLANS_WITH_PATHS));
            let old: Vec<&String> = names.iter().filter(|name| !plan_of(name).is_some_and(|plan| with_paths.contains(&&plan))).collect();
            self.may_have_old_paths = old.len() > MOST_DELETED;
            for name in old.into_iter().take(MOST_DELETED) {
                let _ = store.delete(&PATH, &path(name));
            }
        }
        let mut new: Vec<String> = plans.into_iter().filter(|name| !self.known.contains(name)).collect();
        new.retain(|name| {
            let is_answered = reports.iter().any(|report| report.name == *name);
            if is_answered {
                self.known.push(name.clone());
            }
            !is_answered
        });
        if self.old.is_none() {
            self.old = Some(self.known.clone());
        }
        if self.has_looked {
            self.unread = new.into();
            return;
        }
        self.has_looked = true;
        for name in new {
            self.report(&name, Report::new(State::Missed, None));
            self.known.push(name);
        }
    }

    /// Gives the last word on what an earlier game has left open, such as one that crashed.
    fn end_old(&mut self, store: &Store) {
        if let Some((name, ticket)) = &self.reading_old {
            let Some(outcome) = ticket.take() else { return };
            let text = if let Ok(Answer::Bytes(bytes)) = outcome { String::from_utf8(bytes).ok() } else { None };
            if let Some(mut report) = text.and_then(|text| Report::read(&text).ok()).filter(|report| !report.state.is_final()) {
                report.state = if report.state == State::Running { State::Over } else { State::Missed };
                report.reason = Some(String::from("The game ended without saving what became of it."));
                let name = name.clone();
                self.report(&name, report);
            }
            self.reading_old = None;
        }
        if let Some(name) = self.old.as_mut().and_then(|old| old.pop()) {
            let ticket = store.read(&REPORT, &path(&name));
            self.reading_old = Some((name, ticket));
        }
    }

    /// The oldest go first, each with its result. Each word and page of the agent's is one too, so a long session has many,
    /// and the exercise that they are about stays.
    fn tidy(&mut self, store: &Store, plans: &mut Vec<String>) {
        let too_many = plans.len().saturating_sub(MOST_PLANS).min(MOST_DELETED);
        let is_begun = |name: &String| self.begun.iter().any(|(_, begun, _)| begun == name);
        let old: Vec<String> = plans.iter().filter(|name| !is_begun(name)).take(too_many).cloned().collect();
        plans.retain(|name| !old.contains(name));
        for name in old {
            let _ = store.delete(&PLAN, &path(&name));
            let _ = store.delete(&REPORT, &path(&name));
        }
    }

    /// Every page comes, and of the others the newest. An exercise only makes way for another one, and never for words.
    fn take_plan(&mut self, store: &Store) -> Option<(String, Plan)> {
        if let Some((_, ticket)) = &self.reading {
            let outcome = ticket.take()?;
            let (name, _) = self.reading.take()?;
            let plan = self.read_plan(&name, outcome);
            match plan {
                Some(plan) if plan.page.is_some() => return Some((name, plan)),
                Some(plan) => {
                    let has_exercise = !plan.exercises.is_empty();
                    match self.held.replace((name, plan)) {
                        Some(older) if !has_exercise && !older.1.exercises.is_empty() => return Some(older),
                        Some((older, _)) => self.report(&older, Report::new(State::Replaced, None)),
                        None => {}
                    }
                }
                None => {}
            }
        }
        let Some(name) = self.unread.pop_front() else { return self.held.take() };
        self.may_have_old_paths = true;
        let ticket = store.read(&PLAN, &path(&name));
        self.known.push(name.clone());
        self.reading = Some((name, ticket));
        None
    }

    /// `None` for one that is refused.
    fn read_plan(&mut self, name: &str, outcome: Outcome) -> Option<Plan> {
        let read = match outcome {
            Ok(Answer::Bytes(bytes)) => match String::from_utf8(bytes) {
                Ok(text) => Plan::read(&text).map_err(|error| error.to_string()),
                Err(_) => Err(String::from("this isn't a text in UTF-8")),
            },
            Err(Problem::TooLarge) => Err(format!("it is larger than {} KB", PLAN.most_bytes / 1024)),
            Ok(_) | Err(_) => Err(String::from("the file can't be read")),
        };
        match read {
            Ok(plan) => Some(plan),
            Err(reason) => {
                self.report(name, Report::new(State::Refused, Some(reason)));
                None
            }
        }
    }
}

fn taking(sheets: usize) -> String {
    if sheets == 1 { String::from("It takes one sheet.") } else { format!("It takes {sheets} sheets, which the player turns.") }
}

fn path(name: &str) -> String {
    format!("{FOLDER}/{name}")
}
