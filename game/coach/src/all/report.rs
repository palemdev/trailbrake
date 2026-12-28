//! What became of a plan, for the agent.

use tb_text::{read, Reader, TextError, Writer};

use super::plan::MOST_EXERCISES;
use super::{checked, VERSION};

/// Of each exercise the last ones are told.
pub const MOST_ATTEMPTS: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub state: State,
    /// Why it was refused, or what else there is to say of it.
    pub reason: Option<String>,
    /// In the order of the plan.
    pub parts: Vec<Part>,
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
    /// The first drive through it, in s: the computer's, or the player's own of a kept lap. `None` if that didn't get to the
    /// end as an attempt has to.
    pub first_time: Option<f64>,
    /// How the car is at the start: in m/s, in m to the left of the middle, and from 1 on.
    pub speed: f64,
    pub offset: f64,
    pub gear: i32,
    pub attempts: Vec<Attempt>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempt {
    /// From 1 on.
    pub number: u32,
    pub verdict: Verdict,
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

const COLUMNS: [&str; 6] = ["number", "verdict", "time", "braking", "lowest_speed", "last_speed"];
/// In place of where braking began. No attempt brakes before its start.
const NO_BRAKING: f64 = -1.0;

impl Report {
    pub fn new(state: State, reason: Option<String>) -> Report {
        Report { state, reason, parts: Vec::new() }
    }

    pub fn text(&self) -> String {
        let mut to = Writer::new();
        to.number("result", "version", VERSION);
        to.words("result", "state", self.state.name());
        if let Some(reason) = &self.reason {
            to.words("result", "reason", reason);
        }
        for (at, part) in self.parts.iter().enumerate() {
            let section = format!("exercise {}", at + 1);
            if let Some(time) = part.first_time {
                to.number(&section, "first_time", time);
            }
            to.number(&section, "speed", part.speed);
            to.number(&section, "offset", part.offset);
            to.number(&section, "gear", f64::from(part.gear));
        }
        let mut text = to.finish("What became of an exercise, for the player's AI agent.");
        for (at, part) in self.parts.iter().enumerate() {
            text.push_str(&format!("\n[attempts {}]\ncolumns = {}\n", at + 1, COLUMNS.join(", ")));
            for attempt in &part.attempts[part.attempts.len().saturating_sub(MOST_ATTEMPTS)..] {
                let Attempt { number, verdict, time, braking, lowest_speed, last_speed } = attempt;
                let braking = braking.unwrap_or(NO_BRAKING);
                let verdict = *verdict as usize;
                text.push_str(&format!("{number}, {verdict}, {time:.3}, {braking:.1}, {lowest_speed:.2}, {last_speed:.2}\n"));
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
    let mut parts = Vec::new();
    for number in 1..=MOST_EXERCISES {
        let section = format!("exercise {number}");
        if !from.has_section(&section) {
            break;
        }
        parts.push(Part {
            first_time: if from.line_of(&section, "first_time") > 0 { Some(from.number(&section, "first_time")) } else { None },
            speed: from.number(&section, "speed"),
            offset: from.number(&section, "offset"),
            gear: from.number(&section, "gear") as i32,
            attempts: attempts(from, &format!("attempts {number}")),
        });
    }
    Report { state, reason, parts }
}

fn attempts(from: &mut Reader<'_>, section: &str) -> Vec<Attempt> {
    let mut attempts = Vec::new();
    for row in from.rows(section, COLUMNS) {
        let [number, verdict, time, braking, lowest_speed, last_speed] = row.values;
        let Some(verdict) = Verdict::ALL.get(verdict as usize).copied().filter(|_| verdict >= 0.0) else {
            from.refuse(row.line, format!("there is no verdict {verdict}"));
            continue;
        };
        let braking = if braking < 0.0 { None } else { Some(braking) };
        attempts.push(Attempt { number: number as u32, verdict, time, braking, lowest_speed, last_speed });
    }
    attempts
}
