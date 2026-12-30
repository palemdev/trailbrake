//! What comes next, with a program that has no track, so that nothing more can be made.

use coach::{Attempt, Course, Folder, Goal, Miss, Now, Page, Plan, State, Step, Verdict, Within};
use content::starts::{Ground, Usual};
use laps::{Laps, Stretch};
use telling::practice::Them;
use exercise::{Braking, End, Keys, Mark, Outcome, Stage};
use session::{Beginning, PracticeNote, ExerciseNow, Lesson, NoLesson, PracticeNow, Spot, Start};
use store::Store;
use tb_types::Aids;

use super::super::making::{Search, Task};
use super::{Taken, Told};
use super::super::{Briefing, Gaze, Why, Coming, Host, MadeFor, Next, Starts, Trainer};

#[derive(Default)]
struct Program {
    shown: Vec<String>,
    dropped: Vec<u32>,
    is_reviewing: bool,
    is_racing: bool,
    gaze: Gaze,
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
    fn corners(&self, _: f64, _: f64) -> Vec<Within> {
        vec![Within { name: String::from("Kanzel"), from: 20.0, to: 90.0 }]
    }
    fn stretches(&self, _: u32, borders: &[f64]) -> Option<(Vec<Stretch>, Vec<Stretch>)> {
        let stretch = |ticks: f64| vec![Stretch { ticks, slowest: 1.0 }; borders.len() - 1];
        Some((stretch(100.0), stretch(50.0)))
    }
    fn verdict(&self, _: Option<(&Goal, Option<Miss>)>, _: Them, corners: Vec<String>) -> Option<String> {
        Some(format!("Fastest so far at {}", corners.join(", ")))
    }
    fn is_reviewing(&self) -> bool {
        self.is_reviewing
    }
    fn gaze(&self) -> Gaze {
        self.gaze
    }
    fn sheets(&self, page: &Page) -> usize {
        page.blocks.len()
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
        self.is_racing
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
    let one = |n: usize| format!("[exercise {n}]\ntitle = a\n[start {n}]\nplace = 1\n[end {n}]\nplace = 90\n[goal {n}]\ntimes = {n}\nthen = {then}\n");
    Plan::read(&format!("[practice]\nversion = 1\ntrack = a\ncar = b\n{}{}{}", one(1), one(2), one(3))).unwrap()
}

/// The first of three exercises runs. Its goal is a clean attempt.
fn trainer(then: &str) -> Trainer {
    trainer_with(Folder::new(), then)
}

fn trainer_with(folder: Folder, then: &str) -> Trainer {
    let mut trainer = Trainer::new(folder);
    trainer.agent.running = Some((String::from("plan"), Course::new(plan(then))));
    let mark = Mark { ticks: 1, keys: Keys { braking: Braking::Never, lowest_speed: 1.0, last_speed: 1.0 } };
    trainer.now = PracticeNow::On(ExerciseNow {
        stage: Stage::LeadIn { left: 1 },
        number: 1,
        lead: 1,
        length: 100.0,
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
    let told = Told { name: String::from("newer"), message: None, made_for: MadeFor { car: (String::new(), 0), set: None }, page_before: 0, plan: plan("next") };
    trainer.coming.push((1, Coming::Agent { told, starts: Vec::new(), is_next: true }));
    let mut program = Program::default();
    trainer.faster(&mut program, 1.0);
    trainer.go_on(&mut program);
    assert!(trainer.next.is_none() && program.shown == ["Your coach's new exercise comes after this attempt"; 2], "{:?}", program.shown);
}

/// The goal is reached by the attempt in which the player has pressed "Next exercise".
#[test]
fn a_goal_says_what_really_comes_next() {
    let mut trainer = trainer("stay");
    trainer.coming.push((1, Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() }));
    let mut program = Program::default();
    trainer.go_on(&mut program);
    trainer.hear(&mut program, DONE);
    assert!(program.shown == ["The next exercise comes after this attempt"] && trainer.outlook == Some("The next exercise follows"), "{:?}", program.shown);
}

#[test]
fn a_goal_still_leads_on_if_the_players_own_wish_cant_be_done() {
    let mut trainer = trainer("next");
    let search = Search::new(0, |_| Err(NoLesson::NotThere));
    let step = Step { at: 0, faster: 1.0 };
    trainer.next = Some(Next { step, starts: Starts::Making(Task::Recorded(search)), is_wanted: true });
    let mut program = Program::default();
    trainer.hear(&mut program, DONE);
    assert!(program.shown.is_empty() && trainer.outlook == Some("First comes the start that you asked for"));
    trainer.take_next(&mut program);
    // The next one is wanted now, and not only got ready. Nothing can be made without a track, so both are left out.
    assert!(program.shown.iter().any(|text| text.starts_with("Exercise 2 can't be driven")), "{:?}", program.shown);
    assert!(reasons(&trainer) == [false, true, true], "{:?}", reasons(&trainer));
}

fn outcome(number: u32, end: End, ticks: u64) -> Outcome {
    let keys = Keys { braking: Braking::Never, lowest_speed: 1.0, last_speed: 1.0 };
    Outcome { number, end, mark: Mark { ticks, keys }, against: None, is_best: false }
}

/// The first drive, and attempts of so many ticks.
fn drives(trainer: &mut Trainer, program: &mut Program, ticks: &[u64]) {
    let now = trainer.now;
    for ticks in ticks {
        trainer.pass(program, [PracticeNote::Attempt(outcome(*ticks as u32, End::Done, *ticks))].iter(), &now);
    }
}

fn reviewed(trainer: &Trainer) -> Option<(u32, Why)> {
    trainer.review().map(|review| (review.attempt.number, review.why))
}

fn reported(trainer: &Trainer) -> Option<u32> {
    trainer.agents_present().unwrap().report().review.map(|review| review.attempt)
}

#[test]
fn each_attempt_has_its_review() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    // The goal of this plan is a clean attempt, so it is reached before.
    trainer.agent.running = None;
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    assert!(!trainer.has_review());
    for ticks in [300, 200] {
        drives(&mut trainer, &mut program, &[ticks]);
        assert!(reviewed(&trainer) == Some((ticks as u32, Why::Attempt)) && trainer.takes_review() && !trainer.takes_review());
    }
    let names: Vec<(String, Option<f64>)> = trainer.review().unwrap().parts.iter().map(|part| (part.name.clone(), part.lost())).collect();
    assert!(names == [(String::from("Kanzel"), Some(50.0))], "{names:?}");
    // Who begins anew wants to drive.
    let now = trainer.now;
    trainer.pass(&mut program, [PracticeNote::Attempt(outcome(9, End::Restarted, 1))].iter(), &now);
    assert!(!trainer.takes_review() && trainer.has_review());
    // The same again by the button.
    trainer.ask_for_review(&mut program);
    assert!(reviewed(&trainer) == Some((200, Why::Attempt)) && trainer.takes_review() && program.shown.is_empty());
}

#[test]
fn a_review_that_is_asked_for_waits_for_the_attempt() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.agent.running = None;
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    trainer.ask_for_review(&mut program);
    is_at(&mut trainer, Stage::Driving { ticks: 1 });
    trainer.ask_for_review(&mut program);
    assert!(program.shown == ["There is no attempt to look back at yet", "The review comes after this attempt"] && trainer.review().is_none());
    drives(&mut trainer, &mut program, &[300]);
    // Not while they drive.
    assert!(reviewed(&trainer) == Some((300, Why::Asked)) && !trainer.takes_review());
    is_at(&mut trainer, Stage::LeadIn { left: 1 });
    assert!(trainer.takes_review());
    // Who gives an attempt up to get there sooner gets the one before it.
    is_at(&mut trainer, Stage::Driving { ticks: 1 });
    trainer.ask_for_review(&mut program);
    let now = trainer.now;
    trainer.pass(&mut program, [PracticeNote::Attempt(outcome(5, End::Restarted, 1))].iter(), &now);
    is_at(&mut trainer, Stage::LeadIn { left: 1 });
    assert!(reviewed(&trainer) == Some((300, Why::Asked)) && trainer.takes_review());
    // It ends with the exercise.
    let now = trainer.now;
    trainer.pass(&mut program, [PracticeNote::Ended].iter(), &now);
    assert!(trainer.review().is_none() && !trainer.has_review());
}

/// The review before each attempt pauses the lead-in, and a pause leads on to what waits.
#[test]
fn another_start_waits_until_this_one_is_driven() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    let now = trainer.now;
    trainer.is_to_vary = true;
    trainer.pass(&mut program, [].iter(), &now);
    assert!(trainer.is_to_vary);
    is_at(&mut trainer, Stage::Driving { ticks: 1 });
    let now = trainer.now;
    trainer.pass(&mut program, [].iter(), &now);
    assert!(!trainer.is_to_vary);
    // As one begins, the reading may still show the end of the attempt before it.
    is_at(&mut trainer, Stage::Over { left: 1 });
    let now = trainer.now;
    trainer.coming.push((1, Coming::Variant));
    let made = [PracticeNote::Made(outcome(0, End::Done, 90), Beginning { lesson: 1, start: Start::NONE, is_variant: true })];
    trainer.pass(&mut program, made.iter(), &now);
    assert!(trainer.is_to_vary);
}

/// The button says what comes.
#[test]
fn a_new_exercise_follows_the_review() {
    let mut trainer = trainer("stay");
    let mut follows = |coming: Coming| {
        trainer.coming = vec![(1, coming)];
        trainer.follows()
    };
    assert!(follows(Coming::Variant) == "Next attempt" && follows(Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() }) == "Next exercise");
    let told = Told { name: String::from("newer"), message: None, made_for: MadeFor { car: (String::new(), 0), set: None }, page_before: 0, plan: plan("next") };
    assert!(follows(Coming::Agent { told, starts: Vec::new(), is_next: true }) == "Go to your coach's new exercise");
    // Out of a pause in the middle of an attempt, that one goes on, whatever waits.
    is_at(&mut trainer, Stage::Driving { ticks: 1 });
    assert!(trainer.follows() == "Go on with this attempt" && !trainer.waits_in_review(&Program { is_reviewing: true, ..Program::default() }));
}

/// The one behind the review may have begun already.
#[test]
fn the_same_exercise_faster_is_no_next_one() {
    for (at, says) in [(0, "Next attempt"), (1, "Next exercise")] {
        let (mut trainer, mut program) = (trainer("stay"), Program::default());
        trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
        drives(&mut trainer, &mut program, &[300]);
        trainer.coming.push((4, Coming::Step { step: Step { at, faster: 1.0 }, starts: Vec::new() }));
        let made = [PracticeNote::Made(outcome(0, End::Done, 90), Beginning { lesson: 4, start: Start::NONE, is_variant: false })];
        let now = trainer.now;
        trainer.pass(&mut program, made.iter(), &now);
        assert!(trainer.follows() == says && trainer.is_review_past(), "{at}: {}", trainer.follows());
    }
}

fn is_at(trainer: &mut Trainer, stage: Stage) {
    let PracticeNow::On(now) = &mut trainer.now else { unreachable!() };
    now.stage = stage;
}

/// The agent hears of it, and the player reads what the next exercise is about before it begins.
#[test]
fn a_goal_brings_a_review_and_then_what_to_do_next() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    drives(&mut trainer, &mut program, &[300]);
    assert!(reviewed(&trainer) == Some((300, Why::Goal)) && reported(&trainer) == Some(300));
    // The page says all of it, and no notice does that would be gone at once.
    let review = trainer.review().unwrap();
    assert!(review.outlook == Some("It goes on as before") && review.standing.is_some_and(|standing| standing.is_reached_now) && review.verdict.as_deref() == Some("Fastest so far at Kanzel"));
    assert!(program.shown.is_empty(), "{:?}", program.shown);
    trainer.coming.push((4, Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() }));
    let made = [PracticeNote::Made(outcome(0, End::Done, 90), Beginning { lesson: 4, start: Start::NONE, is_variant: false })];
    let now = trainer.now;
    trainer.pass(&mut program, made.iter(), &now);
    // The page is still about the one before.
    assert!(trainer.goal().map(|(goal, _)| *goal) != trainer.review().unwrap().goal && trainer.review().unwrap().goal.is_some());
    // The review comes first, and what is known of the car is still from before.
    assert!(trainer.take_briefing(&mut program).is_none() && trainer.takes_review() && trainer.take_briefing(&mut program).is_none());
    let PracticeNow::On(now) = &mut trainer.now else { unreachable!() };
    now.lesson = 4;
    let briefing = trainer.take_briefing(&mut program).unwrap();
    assert!(briefing.title == "a" && briefing.place == (2, 3) && briefing.goal.is_some() && !briefing.has_page);
    assert!(briefing.parts[0].name == "Kanzel" && trainer.take_briefing(&mut program).is_none());
    // On the way to the start it is there once more.
    program.shown.clear();
    trainer.close_briefing(&mut program);
    assert!(program.shown.len() == 1 && program.shown[0].starts_with("2 of 3: a"), "{:?}", program.shown);
    // The attempts are still those of the next one, if the player looks at the review again.
    assert!(trainer.is_review_past() && trainer.them() == Them::Computer);
}

/// Another start of the same exercise explains nothing again, and neither does one of the player's own.
#[test]
fn only_a_new_exercise_of_the_coachs_is_explained() {
    for coming in [Some(Coming::Variant), Some(Coming::Step { step: Step { at: 0, faster: 1.0 }, starts: Vec::new() }), Some(Coming::Found(None)), None] {
        let (mut trainer, mut program) = (trainer("stay"), Program::default());
        let is_variant = matches!(coming, Some(Coming::Variant));
        let lesson = if coming.is_some() { 4 } else { 0 };
        trainer.coming.extend(coming.map(|coming| (4, coming)));
        let PracticeNow::On(now) = &mut trainer.now else { unreachable!() };
        now.lesson = lesson;
        let made = [PracticeNote::Made(outcome(0, End::Done, 90), Beginning { lesson, start: Start::NONE, is_variant })];
        let now = trainer.now;
        trainer.pass(&mut program, made.iter(), &now);
        assert!(trainer.take_briefing(&mut program).is_none());
    }
}

/// An agent takes a while to answer, and the player may drive on meanwhile.
#[test]
fn words_that_come_during_an_attempt_are_in_its_review() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    trainer.agent.words = Some((String::from("say"), String::from("Brake later.")));
    drives(&mut trainer, &mut program, &[300]);
    assert!(trainer.review().unwrap().words.as_deref() == Some("Brake later."));
    drives(&mut trainer, &mut program, &[200]);
    assert!(trainer.review().unwrap().words.is_none());
}

fn page() -> Plan {
    Plan::read("[practice]\nversion = 1\ntrack = other\ncar = other\n[page]\ntitle = Look\n[block 1]\nkind = text\ntext_1 = Later.\n").unwrap()
}

/// The coach's exercise `at` of its set begins, and the player is to read what to do.
fn begins(trainer: &mut Trainer, program: &mut Program, coming: Coming) -> Option<Briefing> {
    trainer.coming.push((4, coming));
    let PracticeNow::On(now) = &mut trainer.now else { unreachable!() };
    now.lesson = 4;
    let now = trainer.now;
    let made = [PracticeNote::Made(outcome(0, End::Done, 90), Beginning { lesson: 4, start: Start::NONE, is_variant: false })];
    trainer.pass(program, made.iter(), &now);
    trainer.reviewer.is_due = false;
    trainer.take_briefing(program)
}

fn told(page_before: u32) -> Coming {
    let told = Told { name: String::from("newer"), message: None, made_for: MadeFor { car: (String::new(), 0), set: None }, page_before, plan: plan("next") };
    Coming::Agent { told, starts: Vec::new(), is_next: true }
}

/// One that came after its plan, also if the player has read it beside the review, but none about the attempt before it.
#[test]
fn a_page_that_explains_an_exercise_is_beside_it() {
    let now = Now::read("");
    // How many pages there were as the plan came, of the one that comes in the review.
    for (page_before, is_beside) in [(0, true), (1, false)] {
        let (mut trainer, mut program) = (trainer("stay"), Program { is_reviewing: true, ..Program::default() });
        trainer.agent.is_on = true;
        trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
        drives(&mut trainer, &mut program, &[300]);
        trainer.agent.take_plan(&mut program, String::from("page"), page(), &now);
        trainer.read_page(&mut program, 1);
        let briefing = begins(&mut trainer, &mut program, told(page_before)).unwrap();
        assert!(briefing.has_page == is_beside, "{page_before}");
    }
    // The next exercise of the same set doesn't have it once more.
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.agent.is_on = true;
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    trainer.agent.take_plan(&mut program, String::from("page"), page(), &now);
    drives(&mut trainer, &mut program, &[300]);
    let next = Coming::Step { step: Step { at: 1, faster: 0.0 }, starts: Vec::new() };
    assert!(!begins(&mut trainer, &mut program, next).unwrap().has_page);
}

/// The folder keeps its pages for the next track.
#[test]
fn a_page_of_another_track_explains_nothing() {
    let mut program = Program::default();
    let mut folder = Folder::new();
    folder.keep_page("old", page().page.unwrap(), 1);
    let mut trainer = trainer_with(folder, "stay");
    trainer.agent.is_on = true;
    assert!(!begins(&mut trainer, &mut program, told(1)).unwrap().has_page);
}

/// What is refused isn't said later, and what was said with no exercise about isn't there before the next one.
#[test]
fn words_go_with_what_they_were_about() {
    let words = |car: &str| Plan::read(&format!("[practice]\nversion = 1\ntrack = a\ncar = {car}\nmessage = Well done.\n")).unwrap();
    let now = Now::read("");
    let say = |trainer: &mut Trainer, program: &mut Program| trainer.take_up(program, String::from("say"), words("b"), &now);
    let (mut one, mut program) = (trainer("stay"), Program { is_racing: true, ..Program::default() });
    say(&mut one, &mut program);
    assert!(one.agent.words.is_none() && program.shown.is_empty());
    assert!(one.agent.take_plan(&mut program, String::from("page"), page(), &now) == Taken::Refused);
    program.is_racing = false;
    say(&mut one, &mut program);
    assert!(one.agent.words.is_some() && program.shown == ["Well done."]);
    // The page "From your coach" hasn't got it, and a review has.
    assert!(one.take_told(false).is_none() && one.take_told(true).as_deref() == Some("Well done."));
    one.pass(&mut program, [PracticeNote::Ended].iter(), &PracticeNow::Off);
    assert!(one.agent.words.is_none());
    say(&mut one, &mut program);
    assert!(one.agent.words.is_none() && one.take_told(true).is_none() && program.shown.len() == 2);
}

/// Also if it has waited for its button, and was made once more for another car.
#[test]
fn words_go_with_a_plan_that_comes_to_nothing() {
    for (state, is_kept) in [(State::Refused, false), (State::Replaced, false), (State::Missed, false), (State::Waiting, true)] {
        let (mut trainer, mut program) = (trainer("stay"), Program::default());
        trainer.agent.words = Some((String::from("one"), String::from("Brake later.")));
        trainer.agent.say(&mut program, "other", State::Refused, None);
        trainer.agent.say(&mut program, "one", state, None);
        assert!(trainer.agent.words.is_some() == is_kept, "{}", state.name());
    }
}

/// It opens in a moment, and a notice of what is on it would only flash.
#[test]
fn what_comes_just_before_a_review_is_in_it() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.agent.is_on = true;
    trainer.reviewer.begin(&outcome(0, End::Done, 100), false);
    drives(&mut trainer, &mut program, &[300]);
    let words = Plan::read("[practice]\nversion = 1\ntrack = a\ncar = b\nmessage = Brake later.\n").unwrap();
    trainer.take_up(&mut program, String::from("say"), words, &Now::read(""));
    trainer.take_up(&mut program, String::from("page"), page(), &Now::read(""));
    assert!(program.shown.is_empty() && trainer.review().unwrap().words.as_deref() == Some("Brake later.") && trainer.agent.newest_page() == 1);
    // One more before anybody has seen the first.
    let words = Plan::read("[practice]\nversion = 1\ntrack = a\ncar = b\nmessage = Much later.\n").unwrap();
    trainer.take_up(&mut program, String::from("more"), words, &Now::read(""));
    assert!(trainer.review().unwrap().words.as_deref() == Some("Brake later. Much later."));
    let long = Plan::read(&format!("[practice]\nversion = 1\ntrack = a\ncar = b\nmessage = {}\n", "a".repeat(240))).unwrap();
    for _ in 0..3 {
        trainer.take_up(&mut program, String::from("long"), long.clone(), &Now::read(""));
        assert!(trainer.review().unwrap().words.as_ref().is_some_and(|words| words.chars().count() <= 481));
    }
    // An exercise that can't be made takes its words along.
    trainer.reviewer.review.as_mut().unwrap().words = Some(String::from("Then this one."));
    let told = Told { name: String::from("one"), message: Some(String::from("Then this one.")), made_for: MadeFor { car: (String::new(), 0), set: None }, page_before: 0, plan: plan("next") };
    trainer.agent.job = Some((told, Task::Recorded(Search::new(0, |_| Err(NoLesson::NotThere)))));
    for _ in 0..200 {
        trainer.take_job(&mut program);
        if trainer.agent.job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(trainer.agent.job.is_none() && trainer.review().unwrap().words.is_none());
}

/// The player hears of it, unless they look at a review, where it opens by itself. The agent hears once that they opened it.
#[test]
fn a_page_waits_until_it_is_opened() {
    let (mut trainer, mut program) = (trainer("stay"), Program::default());
    trainer.agent.is_on = true;
    let now = Now::read("");
    trainer.agent.take_plan(&mut program, String::from("one"), page(), &now);
    program.is_reviewing = true;
    trainer.agent.take_plan(&mut program, String::from("two"), page(), &now);
    assert!(program.shown == ["New from your coach: Look. Pause to look at it."], "{:?}", program.shown);
    // Whoever is in the pause already has the button there.
    (program.is_reviewing, program.gaze) = (false, Gaze::Menu);
    trainer.agent.take_plan(&mut program, String::from("three"), page(), &now);
    assert!(program.shown[1..] == ["New from your coach: Look."], "{:?}", program.shown);
    // And on the coach's page it shows by itself.
    program.gaze = Gaze::Coach;
    trainer.agent.take_plan(&mut program, String::from("four"), page(), &now);
    assert!(program.shown.len() == 2);
    let is_read = |trainer: &Trainer| trainer.shelf().unwrap().pages().map(|kept| kept.is_read).collect::<Vec<bool>>();
    assert!(is_read(&trainer) == [false; 4]);
    trainer.read_page(&mut program, 1);
    assert!(is_read(&trainer) == [false, false, false, true]);
    // The exercise goes on.
    assert!(trainer.agents_present().is_some());
    trainer.agent.is_on = false;
    assert!(trainer.shelf().is_none());
}
