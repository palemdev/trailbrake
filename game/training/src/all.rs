//! Which exercise comes next: those of the player's own AI agent, with their sets, goals and changing starts, and the same one
//! faster or slower. `coach` has the rules of a plan, `content::starts` makes the starts, and the session drives them.
//! docs/PRACTICE-AGENT.md has the reasons.
//!
//! Every start is made while the player drives on, on a thread of its own. The program implements `Host`, which is all that
//! this package knows of it.

mod agent;
mod briefing;
mod making;
mod present;
mod review;

pub use agent::{reading_time, Told};
pub use briefing::Briefing;
pub use making::{Search, Wished};
pub use review::{Part, Review, Why};

use coach::{Folder, Goal, Miss, Page, Shelf, Standing, State, Step, Within};
use content::starts::{Ground, Usual};
use laps::{Laps, Stretch};
use replay::CarFile;
use session::{Beginning, ExerciseNow, Lesson, PracticeNote, PracticeNow, Spot};
use store::Store;
use telling::practice::{self, Them};

use agent::Agent;
use making::Task;
use review::Reviewer;

/// What the player has now, which a plan may leave as it is.
#[derive(Clone, PartialEq)]
pub struct MadeFor {
    /// The car's name, and its number, which changes with its file.
    pub car: (String, u64),
    /// The setup, the aids, automatic shifting and cold tyres. `None` for a piece of a lap, which has all of that itself.
    pub set: Option<(car_file::Setup, tb_types::Aids, bool, bool)>,
}

/// Where the player looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gaze {
    #[default]
    Road,
    /// A page of the menu, such as the pause or the start screen.
    Menu,
    /// A review or the page "From your coach", where all that comes shows by itself.
    Coach,
}

/// What the program does for it.
pub trait Host {
    /// Begins at once.
    fn practise(&mut self, lesson: Lesson);
    /// Begins after the present attempt.
    fn practise_next(&mut self, lesson: Lesson);
    fn drop_next(&mut self, number: u32);
    /// The player reads it for so many seconds.
    fn show(&mut self, text: String, seconds: f64);
    fn log(&mut self, text: &str);
    fn laps(&mut self) -> (&mut Laps, &Store);
    /// The corners of a piece of the track, which begins at `start` and is so long, both in m.
    fn corners(&self, start: f64, length: f64) -> Vec<Within>;
    /// See `Laps::stretches`.
    fn stretches(&self, attempt: u32, borders: &[f64]) -> Option<(Vec<Stretch>, Vec<Stretch>)>;
    /// The last attempt in a sentence, against those before it. The goal has what it lacked for it.
    fn verdict(&self, goal: Option<(&Goal, Option<Miss>)>, them: Them) -> Option<String>;
    /// The player looks at a review.
    fn is_reviewing(&self) -> bool;
    fn gaze(&self) -> Gaze;
    /// How many sheets the display makes of a page.
    fn sheets(&self, page: &Page) -> usize;
    /// Looks for a piece of a kept lap in its recording. `None` without a track.
    fn search_for(&self, lap: &str, from: Spot, to: Spot) -> Option<Search>;
    /// The track and the car as it is now. `None` without a track.
    fn ground(&self) -> Option<Ground>;
    fn usual(&self) -> Usual;
    fn made_for(&self, is_set: bool) -> MadeFor;
    /// The car or the track is on its way.
    fn is_changing(&self) -> bool;
    /// The player is in a race, past the practice of a race weekend, or online.
    fn has_no_exercises(&self) -> bool;
    fn is_mph(&self) -> bool;
    /// Nobody watches, and the drive has to go the same each time.
    fn is_fast(&self) -> bool;
}

/// No exercise begins slower, in m/s.
const LEAST_START: f64 = 5.0;

/// An exercise that the session was given.
enum Coming {
    /// Out of a recording, by the player.
    Found(Option<CarFile>),
    /// The first one of a plan. `is_next` if it waits for the end of an attempt.
    Agent { told: Told, starts: Vec<Lesson>, is_next: bool },
    /// The present one faster, or another one of its plan.
    Step { step: Step, starts: Vec<Lesson> },
    /// The present one from another of its starts.
    Variant,
}

impl Coming {
    /// It goes if the exercise ends before it can begin.
    fn is_next(&self) -> bool {
        !matches!(self, Coming::Found(_) | Coming::Agent { is_next: false, .. })
    }
}

/// What may follow the present exercise.
struct Next {
    step: Step,
    starts: Starts,
    /// It begins as soon as it can. Without this it waits for the goal or the player's button.
    is_wanted: bool,
}

enum Starts {
    Making(Task),
    Made(Vec<Lesson>),
}

/// The exercise that runs, whoever made it.
struct Present {
    step: Step,
    /// If there are several, each attempt gets the next one.
    starts: Vec<Lesson>,
    turn: usize,
    /// The starts before anybody made them faster. Each other one is made from these, or the small misses of the computer's
    /// driver would add up. Empty until somebody needs them, if the player made the exercise.
    slowest: Vec<ExerciseNow>,
    /// The car's file, if it isn't the player's present one.
    car: Option<CarFile>,
}

impl Present {
    const NONE: Present = Present { step: Step::FIRST, starts: Vec::new(), turn: 0, slowest: Vec::new(), car: None };

    fn of(step: Step, starts: Vec<Lesson>) -> Present {
        let slowest = starts.iter().filter_map(|lesson| lesson.now()).collect();
        let car = starts.first().and_then(|lesson| lesson.file().cloned());
        Present { step, starts, turn: 0, slowest, car }
    }
}

pub struct Trainer {
    agent: Agent,
    present: Present,
    next: Option<Next>,
    /// What the session hasn't begun yet, by `ExerciseNow::lesson`, the latest at the end.
    coming: Vec<(u32, Coming)>,
    lessons: u32,
    now: PracticeNow,
    standing: Option<Standing>,
    /// The attempt after this one may get another start.
    is_to_vary: bool,
    reviewer: Reviewer,
    /// The coach's exercise that the player hasn't been told about yet, by `ExerciseNow::lesson`.
    untold: Option<u32>,
    /// The newest of the coach's pages when the last attempt was over. A later one may be about what comes.
    last_page: u32,
    /// The last notice that a page says too: what the exercise is about, what the coach has sent, and that something waits.
    told: Option<String>,
    /// What the coach has said since the last review, which the next page has to have.
    words: Option<String>,
    /// What follows a goal, for the review of its attempt.
    outlook: Option<&'static str>,
}

impl Trainer {
    pub fn new(folder: Folder) -> Trainer {
        let agent = Agent::new(folder);
        // The pages stay in the folder, and those of a drive before this one explain nothing here.
        let last_page = agent.newest_page();
        Trainer { agent, present: Present::NONE, next: None, coming: Vec::new(), lessons: 0, now: PracticeNow::Off, standing: None, is_to_vary: false, reviewer: Reviewer::default(), untold: None, last_page, told: None, words: None, outlook: None }
    }

    /// Once per frame: what the session has said of exercises since the last time, and how the exercise stands.
    pub fn pass<'a>(&mut self, host: &mut impl Host, notes: impl Iterator<Item = &'a PracticeNote>, now: &PracticeNow) {
        self.now = *now;
        let mut has_begun = false;
        let mut dropped = Vec::new();
        for note in notes {
            match note {
                // `now` may still be the one before it.
                PracticeNote::Made(first, now) => {
                    has_begun = true;
                    self.reviewer.begin(first, now.is_variant);
                    self.begin(host, first, now);
                }
                PracticeNote::Ended | PracticeNote::Broke => {
                    self.agent.end(host, "The player ended it.");
                    (self.present, self.next, self.standing) = (Present::NONE, None, None);
                    self.reviewer.end();
                    self.untold = None;
                    self.last_page = self.newest_page();
                    self.drop_words();
                    self.drop_coming(host, |_, coming| coming.is_next(), State::Missed, "The player ended the exercise before it began.");
                }
                PracticeNote::Attempt(outcome) => {
                    self.hear(host, practice::attempt_of(outcome));
                    self.look_back(host, outcome);
                }
                PracticeNote::Dropped(number) => dropped.push(*number),
                _ => {}
            }
        }
        for number in dropped {
            self.hear_dropped(host, number);
        }
        if !has_begun {
            self.vary(host);
        }
        self.take_next(host);
    }

    /// An exercise has been made of a recording by the player, and begins at once.
    pub fn begin_found(&mut self, host: &mut impl Host, lesson: Lesson) {
        let car = lesson.file().cloned();
        let lesson = self.number(lesson, Coming::Found(car));
        host.practise(lesson);
    }

    /// Shows what a page says too.
    fn tell(&mut self, host: &mut impl Host, text: String, seconds: f64) {
        self.told = Some(text.clone());
        host.show(text, seconds);
    }

    /// The notice that isn't needed any more once a page is open. What the coach has said is only on a review and a briefing.
    pub fn take_told(&mut self, has_words: bool) -> Option<String> {
        self.told.take_if(|told| has_words || self.words.as_ref() != Some(told))
    }

    /// The pages that the agent has made. `None` while it is switched off.
    pub fn shelf(&self) -> Option<&Shelf> {
        self.agent.shelf()
    }

    /// The player sees this page.
    pub fn read_page(&mut self, host: &mut impl Host, number: u32) {
        self.agent.read_page(host, number);
    }

    /// Of what the session has, the first that fits goes with a word to the agent.
    fn drop_coming(&mut self, host: &mut impl Host, is_gone: impl Fn(u32, &Coming) -> bool, state: State, reason: &str) {
        while let Some(at) = self.coming.iter().position(|(number, coming)| is_gone(*number, coming)) {
            if let (_, Coming::Agent { told, .. }) = self.coming.remove(at) {
                self.agent.say(host, told.plan(), state, Some(String::from(reason)));
            }
        }
    }

    /// One that waited for the end of an attempt, and all that waited before it.
    fn hear_dropped(&mut self, host: &mut impl Host, number: u32) {
        let last = self.coming.last().map_or(0, |(number, _)| *number);
        let is_gone = |other: u32, coming: &Coming| other <= number && coming.is_next();
        // Something newer took the place of all but the last one.
        self.drop_coming(host, |other, coming| is_gone(other, coming) && other < last, State::Replaced, agent::NEWER);
        let (state, reason) =
            if self.agent.is_on { (State::Missed, "The player ended the exercise before it began.") } else { (State::Refused, agent::OFF) };
        self.drop_coming(host, is_gone, state, reason);
    }

    /// Gives the lesson its number.
    fn number(&mut self, lesson: Lesson, coming: Coming) -> Lesson {
        self.lessons = self.lessons.wrapping_add(1);
        self.coming.push((self.lessons, coming));
        lesson.numbered(self.lessons)
    }

    /// Before this game ends. The program goes on if `is_for_track`, on another track.
    pub fn leave(mut self, host: &mut impl Host, is_for_track: bool) -> Folder {
        let why = if is_for_track { "The player has gone to another track or weather." } else { "The player closed the game." };
        self.agent.end(host, why);
        self.drop_coming(host, |_, _| true, State::Missed, why);
        self.agent.leave(host, why)
    }
}
