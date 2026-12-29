//! What became of a plan, for the agent.

use tb_text::{read, Reader, TextError, Writer};

use super::plan::MOST_EXERCISES;
use super::checked;

/// Of results. The first one had no sets, goals or changing starts.
const VERSION: f64 = 2.0;

/// Of each exercise the last ones are told.
pub const MOST_ATTEMPTS: usize = 200;
/// And so many of its starts.
pub const MOST_FIRSTS: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub state: State,
    /// Why it was refused, or what else there is to say of it.
    pub reason: Option<String>,
    /// The last one. `None` before the first.
    pub review: Option<Review>,
    /// In the order of the plan.
    pub parts: Vec<Part>,
}

/// The game has stopped the car and shown the player how an attempt went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Review {
    /// How many there were, with this one.
    pub count: u32,
    /// The number of the attempt.
    pub attempt: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The game works the start out, or the player hasn't begun it yet.
    Waiting,
    Running,
    /// The player or the next exercise has ended it.
    Over,
    Refused,
    /// A newer plan came before it could begin.
    Replaced,
    /// It was written while nobody read it, or the player left before it could begin.
    Missed,
    /// Its message was shown, and it had no exercise.
    Shown,
}

impl State {
    pub const ALL: [State; 7] =
        [State::Waiting, State::Running, State::Over, State::Refused, State::Replaced, State::Missed, State::Shown];
    const NAMES: [&str; 7] = ["waiting", "running", "over", "refused", "replaced", "missed", "shown"];

    pub fn name(self) -> &'static str {
        State::NAMES[self as usize]
    }

    /// Nothing more will become of it.
    pub fn is_final(self) -> bool {
        !matches!(self, State::Waiting | State::Running)
    }
}

/// One exercise.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Why it couldn't be driven, or no faster.
    pub reason: Option<String>,
    /// So many starts can be driven, of so many that the range was to have. Both 0 before it began.
    pub starts: u32,
    pub wished: u32,
    /// The number of the last attempt by which a goal was reached.
    pub reached: Option<u32>,
    /// It has several if its start has a range, or if it became faster.
    pub firsts: Vec<First>,
    pub attempts: Vec<Attempt>,
}

impl Part {
    pub fn new() -> Part {
        Part { reason: None, starts: 0, wished: 0, reached: None, firsts: Vec::new(), attempts: Vec::new() }
    }
}

/// A start, with the first drive from there to the end: the computer's, or the player's own of a kept lap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct First {
    /// From 1 on, through all exercises of the plan.
    pub number: u32,
    /// In s. `None` if that drive didn't get to the end as an attempt has to.
    pub time: Option<f64>,
    /// How the car is there: in m/s, in m to the left of the middle, and from 1 on.
    pub speed: f64,
    pub offset: f64,
    pub gear: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempt {
    /// From 1 on, through all exercises of the plan.
    pub number: u32,
    /// The number of the start that it had.
    pub first: u32,
    pub verdict: Verdict,
    /// It counts for the goal. False if there is none.
    pub meets_goal: bool,
    /// To the end, or as far as the car got, in s.
    pub time: f64,
    /// Where braking began, in m after the start. It is 0 if the pedal was down there already, and `None` without braking.
    pub braking: Option<f64>,
    /// In m/s.
    pub lowest_speed: f64,
    pub last_speed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Done,
    /// The player began anew.
    Restarted,
    OffTrack,
    Backwards,
    CameBack,
    TooSlow,
    TooLong,
    Fault,
}

impl Verdict {
    pub const ALL: [Verdict; 8] = [
        Verdict::Done,
        Verdict::Restarted,
        Verdict::OffTrack,
        Verdict::Backwards,
        Verdict::CameBack,
        Verdict::TooSlow,
        Verdict::TooLong,
        Verdict::Fault,
    ];

    /// For people and agents.
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Done => "done",
            Verdict::Restarted => "restarted by the player",
            Verdict::OffTrack => "off the track",
            Verdict::Backwards => "spun round",
            Verdict::CameBack => "went back",
            Verdict::TooSlow => "stopped",
            Verdict::TooLong => "took too long",
            Verdict::Fault => "the simulation failed",
        }
    }
}

const STARTS: [&str; 5] = ["number", "time", "speed", "offset", "gear"];
const COLUMNS: [&str; 8] = ["number", "start", "verdict", "goal", "time", "braking", "lowest_speed", "last_speed"];
/// In place of where braking began. No attempt brakes before its start.
const NO_BRAKING: f64 = -1.0;
/// In place of a time that there isn't.
const NO_TIME: f64 = -1.0;

impl Report {
    pub fn new(state: State, reason: Option<String>) -> Report {
        Report { state, reason, review: None, parts: Vec::new() }
    }

    pub fn text(&self) -> String {
        let mut to = Writer::new();
        to.number("result", "version", VERSION);
        to.words("result", "state", self.state.name());
        if let Some(reason) = &self.reason {
            to.words("result", "reason", reason);
        }
        if let Some(Review { count, attempt }) = self.review {
            to.number("result", "reviews", f64::from(count));
            to.number("result", "reviewed", f64::from(attempt));
        }
        for (at, part) in self.parts.iter().enumerate() {
            let section = format!("exercise {}", at + 1);
            // It says something of each one, or the reader would take the exercise for the end of the list.
            to.number(&section, "reached", part.reached.map_or(0.0, f64::from));
            to.number(&section, "starts", f64::from(part.starts));
            to.number(&section, "wished", f64::from(part.wished));
            if let Some(reason) = &part.reason {
                to.words(&section, "reason", reason);
            }
        }
        let mut text = to.finish("What became of an exercise, for the player's AI agent.");
        for (at, part) in self.parts.iter().enumerate() {
            text.push_str(&format!("\n[starts {}]\ncolumns = {}\n", at + 1, STARTS.join(", ")));
            for First { number, time, speed, offset, gear } in &part.firsts[part.firsts.len().saturating_sub(MOST_FIRSTS)..] {
                text.push_str(&format!("{number}, {:.3}, {speed:.3}, {offset:.3}, {gear}\n", time.unwrap_or(NO_TIME)));
            }
            text.push_str(&format!("\n[attempts {}]\ncolumns = {}\n", at + 1, COLUMNS.join(", ")));
            for attempt in &part.attempts[part.attempts.len().saturating_sub(MOST_ATTEMPTS)..] {
                let Attempt { number, first, verdict, meets_goal, time, braking, lowest_speed, last_speed } = attempt;
                let braking = braking.unwrap_or(NO_BRAKING);
                let (verdict, goal) = (*verdict as usize, u32::from(*meets_goal));
                text.push_str(&format!("{number}, {first}, {verdict}, {goal}, {time:.3}, {braking:.1}, {lowest_speed:.2}, {last_speed:.2}\n"));
            }
        }
        text
    }

    /// Takes any text.
    pub fn read(text: &str) -> Result<Report, TextError> {
        read(checked(text)?, take)
    }
}

fn take(from: &mut Reader<'_>) -> Report {
    if from.number("result", "version") != VERSION {
        from.refuse(from.line_of("result", "version"), String::from("this result is from another version of the game"));
    }
    let state = State::ALL[from.choice("result", "state", &State::NAMES)];
    let reason = from.words_if("result", "reason");
    let mut whole = |name: &str| from.number_or("result", name, 0.0, 0.0, 1e9) as u32;
    let review = Some(Review { count: whole("reviews"), attempt: whole("reviewed") }).filter(|review| review.count > 0);
    let mut parts = Vec::new();
    for number in 1..=MOST_EXERCISES {
        let section = format!("exercise {number}");
        if !from.has_section(&section) {
            break;
        }
        parts.push(Part {
            reason: from.words_if(&section, "reason"),
            starts: from.number(&section, "starts") as u32,
            wished: from.number(&section, "wished") as u32,
            reached: Some(from.number(&section, "reached") as u32).filter(|number| *number > 0),
            firsts: firsts(from, &format!("starts {number}")),
            attempts: attempts(from, &format!("attempts {number}")),
        });
    }
    Report { state, reason, review, parts }
}

fn firsts(from: &mut Reader<'_>, section: &str) -> Vec<First> {
    let rows = from.rows(section, STARTS);
    let first = |[number, time, speed, offset, gear]: [f64; 5]| {
        First { number: number as u32, time: Some(time).filter(|time| *time >= 0.0), speed, offset, gear: gear as i32 }
    };
    rows.iter().map(|row| first(row.values)).collect()
}

fn attempts(from: &mut Reader<'_>, section: &str) -> Vec<Attempt> {
    let mut attempts = Vec::new();
    for row in from.rows(section, COLUMNS) {
        let [number, first, verdict, goal, time, braking, lowest_speed, last_speed] = row.values;
        let Some(verdict) = Verdict::ALL.get(verdict as usize).copied().filter(|_| verdict >= 0.0) else {
            from.refuse(row.line, format!("there is no verdict {verdict}"));
            continue;
        };
        let braking = if braking < 0.0 { None } else { Some(braking) };
        attempts.push(Attempt { number: number as u32, first: first as u32, verdict, meets_goal: goal > 0.0, time, braking, lowest_speed, last_speed });
    }
    attempts
}
