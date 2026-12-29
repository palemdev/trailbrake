//! What comes next, with a program that has no track, so that nothing more can be made.

use coach::{Attempt, Course, Folder, Plan, Step, Verdict};
use content::starts::{Ground, Usual};
use laps::Laps;
use exercise::{Braking, End, Keys, Mark, Outcome, Stage};
use session::{ExerciseNow, Lesson, NoLesson, PracticeNow, Spot, Start};
use store::Store;
use tb_types::Aids;

use super::super::making::{Search, Task};
use super::Told;
use super::super::{Coming, Host, MadeFor, Next, Starts, Trainer};

#[derive(Default)]
struct Program {
    shown: Vec<String>,
    dropped: Vec<u32>,
}

impl Host for Program {
    fn practise(&mut self, _: Lesson) {}
    fn practise_next(&mut self, _: Lesson) {}
    fn drop_next(&mut self, number: u32) {
        self.dropped.push(number);
    }
    fn show(&mut self, text: String, _: f64) {
        self.shown.push(text);
    }
    fn log(&mut self, _: &str) {}
    fn laps(&mut self) -> (&mut Laps, &Store) {
        unreachable!()
    }
    fn search_for(&self, _: &str, _: Spot, _: Spot) -> Option<Search> {
        None
    }
    fn ground(&self) -> Option<Ground> {
        None
    }
    fn usual(&self) -> Usual {
        unreachable!()
    }
    fn made_for(&self, _: bool) -> MadeFor {
        MadeFor { car: (String::new(), 0), set: None }
    }
    fn is_changing(&self) -> bool {
        false
    }
    fn has_no_exercises(&self) -> bool {
        false
    }
    fn is_mph(&self) -> bool {
        false
    }
    /// So it waits for what is being made.
    fn is_fast(&self) -> bool {
        true
    }
}

fn plan(then: &str) -> Plan {
    let one = |n: usize| format!("[exercise {n}]\ntitle = a\n[start {n}]\nplace = 1\n[end {n}]\nplace = 90\n[goal {n}]\nthen = {then}\n");
    Plan::read(&format!("[practice]\nversion = 1\ntrack = a\ncar = b\n{}{}{}", one(1), one(2), one(3))).unwrap()
}

/// The first of three exercises runs. Its goal is a clean attempt.
fn trainer(then: &str) -> Trainer {
    let mut trainer = Trainer::new(Folder::new());
    trainer.agent.running = Some((String::from("plan"), Course::new(plan(then))));
    let mark = Mark { ticks: 1, keys: Keys { braking: Braking::Never, lowest_speed: 1.0, last_speed: 1.0 } };
    trainer.now = PracticeNow::On(ExerciseNow {
        stage: Stage::LeadIn { left: 1 },
        number: 1,
        lead: 1,
        length: 1.0,
        progress: 0.0,
        best: None,
        last: Outcome { number: 1, end: End::Done, mark, against: None, is_best: true },
        own: None,
        has_other_hands: false,
        held: 0,
        aids: Aids::NONE,
        is_automatic: false,
        start: Start::NONE,
        lesson: 0,
    });
    trainer
}

const DONE: Attempt = Attempt { number: 1, first: 1, verdict: Verdict::Done, meets_goal: false, time: 5.0, braking: None, lowest_speed: 1.0, last_speed: 1.0 };

fn reasons(trainer: &Trainer) -> Vec<bool> {
    trainer.agents_present().unwrap().report().parts.iter().map(|part| part.reason.is_some()).collect()
}

/// It would else come after the first attempt of the next one, and lead back.
#[test]
fn nothing_gets_faster_once_the_next_one_waits() {
    let mut trainer = trainer("next");
    trainer.coming.push((1, Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() }));
    let mut program = Program::default();
    trainer.faster(&mut program, 1.0);
    assert!(trainer.next.is_none() && reasons(&trainer).is_empty() && program.shown == ["The next exercise comes after this attempt"]);
}

/// A wish would be lost with this exercise, though the player had read that it comes.
#[test]
fn a_wish_is_refused_once_a_new_plan_waits() {
    let mut trainer = trainer("next");
    let told = Told { name: String::from("newer"), message: None, made_for: MadeFor { car: (String::new(), 0), set: None }, plan: plan("next") };
    trainer.coming.push((1, Coming::Agent { told, starts: Vec::new(), is_next: true }));
    let mut program = Program::default();
    trainer.faster(&mut program, 1.0);
    trainer.go_on(&mut program);
    assert!(trainer.next.is_none() && program.shown == ["Your agent's new exercise comes after this attempt"; 2], "{:?}", program.shown);
}

/// The goal is reached by the attempt in which the player has pressed "Next exercise".
#[test]
fn a_goal_says_what_really_comes_next() {
    let mut trainer = trainer("stay");
    trainer.coming.push((1, Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() }));
    let mut program = Program::default();
    trainer.go_on(&mut program);
    trainer.hear(&mut program, DONE);
    assert!(program.shown == ["The next exercise comes after this attempt", "Goal reached. The next exercise follows"], "{:?}", program.shown);
}

#[test]
fn a_goal_still_leads_on_if_the_players_own_wish_cant_be_done() {
    let mut trainer = trainer("next");
    let search = Search::new(0, |_| Err(NoLesson::NotThere));
    let step = Step { at: 0, faster: 1.0 };
    trainer.next = Some(Next { step, starts: Starts::Making(Task::Recorded(search)), is_wanted: true });
    let mut program = Program::default();
    trainer.hear(&mut program, DONE);
    assert!(program.shown == ["Goal reached. First comes the start that you asked for"]);
    trainer.take_next(&mut program);
    // The next one is wanted now, and not only got ready. Nothing can be made without a track, so both are left out.
    assert!(program.shown.iter().any(|text| text.starts_with("Exercise 2 can't be driven")), "{:?}", program.shown);
    assert!(reasons(&trainer) == [false, true, true], "{:?}", reasons(&trainer));
}
