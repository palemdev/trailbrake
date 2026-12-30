//! One exercise or a set of them, as the agent wants it.

use car_file::{Setup, Value};
use tb_text::{read, Reader, TextError, Writer};

use super::page::Page;
use super::{checked, VERSION};

pub const MOST_EXERCISES: usize = 20;
/// In characters.
const LONGEST_TITLE: usize = 60;
/// The display has room for so much, also in a narrow window.
const LONGEST_NOTE: usize = 240;
const LONGEST_NAME: usize = 64;
/// In m, and in m/s. No track is longer, and no car faster.
const FAR: f64 = 100_000.0;
const WIDE: f64 = 100.0;
const FAST: f64 = 200.0;
/// In s.
const LONG: f64 = 7200.0;
const MOST_GEARS: f64 = 12.0;
const MOST_TIMES: f64 = 200.0;

/// Of an exercise whose start has a range.
pub const MOST_STARTS: usize = 10;
/// The next start is so much further on in the range, and goes on from its beginning. Both are irrational, or nearly so,
/// which spreads any number of them evenly.
const SPEED_STEP: f64 = 0.618034;
const OFFSET_STEP: f64 = 0.754878;

const ON: [&str; 2] = ["off", "on"];
const TYRES: [&str; 2] = ["warm", "cold"];
const THEN: [&str; 3] = ["stay", "faster", "next"];

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Names of files, without the folder and the ending.
    pub track: String,
    pub car: String,
    /// For the player, also without an exercise.
    pub message: Option<String>,
    /// To look at while the car stands. It comes in a plan of its own.
    pub page: Option<Page>,
    pub exercises: Vec<Exercise>,
}

/// What is `None` is as the player has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Exercise {
    pub title: String,
    /// What the player reads before the first attempt.
    pub note: Option<String>,
    pub start: Start,
    pub tyres: Option<Tyres>,
    pub has_abs: Option<bool>,
    pub has_traction_control: Option<bool>,
    pub is_automatic: Option<bool>,
    /// Its values count, and those that it lacks are the player's. Without any it is the one of this name.
    pub setup: Option<Setup>,
    pub goal: Option<Goal>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// The computer's driver drives there first.
    Driven {
        /// Along the track in m, from the start line.
        place: f64,
        /// To the left of the middle in m, or on the driver's own line.
        offset: Option<Range>,
        /// In m/s, or as fast as the driver is there.
        speed: Option<Range>,
        /// From 1 on, or as the driver likes it.
        gear: Option<i32>,
        /// Along the track in m. It is behind the line if it is less than `place`.
        end: f64,
    },
    /// A piece of a kept lap, exactly as it was driven.
    Piece {
        /// Of its file, without the folder and the ending.
        lap: String,
        /// Since the lap began, in s.
        from: f64,
        to: f64,
    },
}

/// Each attempt gets a number from it. Both are the same if there is only one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub least: f64,
    pub most: f64,
}

impl Range {
    pub fn only(number: f64) -> Range {
        Range { least: number, most: number }
    }

    pub fn is_one(&self) -> bool {
        self.least == self.most
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tyres {
    /// New ones, as warm as the car's file says.
    Warm,
    /// New ones, as cold as the air.
    Cold,
}

/// It is reached by so many attempts in a row that are done and meet all that is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    pub times: u32,
    /// At most, in s.
    pub time: Option<f64>,
    /// The least speed in the piece is at least this, in m/s.
    pub lowest_speed: Option<f64>,
    /// At the end, at least, in m/s.
    pub last_speed: Option<f64>,
    /// Braking begins no sooner than so far after the start, in m.
    pub braking: Option<f64>,
    pub then: Then,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Stay,
    /// The same exercise, by so many m/s faster at the start.
    Faster(f64),
    /// The next one of the plan.
    Next,
}

impl Plan {
    /// Takes any text.
    pub fn read(text: &str) -> Result<Plan, TextError> {
        read(checked(text)?, take)
    }

    pub fn text(&self) -> String {
        let mut to = Writer::new();
        to.number("practice", "version", VERSION);
        to.words("practice", "track", &self.track);
        to.words("practice", "car", &self.car);
        words(&mut to, "practice", "message", &self.message);
        if let Some(page) = &self.page {
            page.write(&mut to);
        }
        for (at, exercise) in self.exercises.iter().enumerate() {
            exercise.write(&mut to, at + 1);
        }
        to.finish("Exercises for Trailbrake, by the player's AI agent.")
    }
}

impl Exercise {
    /// Where the attempts are to begin: to the left of the middle in m, and in m/s. `None` is the driver's own. With a range
    /// there are `MOST_STARTS`, spread over it in an order that nobody can learn soon.
    pub fn wishes(&self) -> Vec<(Option<f64>, Option<f64>)> {
        let Start::Driven { offset, speed, .. } = self.start else { return vec![(None, None)] };
        let is_range = [offset, speed].iter().flatten().any(|range| !range.is_one());
        let count = if is_range { MOST_STARTS } else { 1 };
        let at = |range: Option<Range>, step: f64, turn: usize| {
            range.map(|range| {
                let share = (0.5 + step * turn as f64).fract();
                if range.is_one() { range.least } else { range.least + share * (range.most - range.least) }
            })
        };
        (0..count).map(|turn| (at(offset, OFFSET_STEP, turn), at(speed, SPEED_STEP, turn))).collect()
    }

    fn write(&self, to: &mut Writer, number: usize) {
        let section = format!("exercise {number}");
        to.words(&section, "title", &self.title);
        words(to, &section, "note", &self.note);
        if let Some(tyres) = self.tyres {
            to.words(&section, "tyres", TYRES[tyres as usize]);
        }
        let switches = [("abs", self.has_abs), ("traction_control", self.has_traction_control), ("automatic_shifting", self.is_automatic)];
        for (name, is_on) in switches {
            if let Some(is_on) = is_on {
                to.words(&section, name, ON[is_on as usize]);
            }
        }
        let start = format!("start {number}");
        match &self.start {
            Start::Driven { place, offset, speed, gear, end } => {
                to.number(&start, "place", *place);
                range(to, &start, "offset", offset);
                range(to, &start, "speed", speed);
                number_if(to, &start, "gear", gear.map(f64::from));
                to.number(&format!("end {number}"), "place", *end);
            }
            Start::Piece { lap, from, to: until } => {
                to.words(&start, "lap", lap);
                to.number(&start, "from", *from);
                to.number(&start, "to", *until);
            }
        }
        if let Some(setup) = &self.setup {
            let section = format!("setup {number}");
            to.words(&section, "name", &setup.name);
            for value in Value::ALL {
                number_if(to, &section, &value.path(), setup.values[value as usize]);
            }
        }
        if let Some(goal) = &self.goal {
            let section = format!("goal {number}");
            to.number(&section, "times", f64::from(goal.times));
            number_if(to, &section, "time", goal.time);
            number_if(to, &section, "lowest_speed", goal.lowest_speed);
            number_if(to, &section, "last_speed", goal.last_speed);
            number_if(to, &section, "braking", goal.braking);
            let then = match goal.then {
                Then::Stay => 0,
                Then::Faster(by) => {
                    to.number(&section, "by", by);
                    1
                }
                Then::Next => 2,
            };
            to.words(&section, "then", THEN[then]);
        }
    }
}

fn words(to: &mut Writer, section: &str, name: &str, words: &Option<String>) {
    if let Some(words) = words {
        to.words(section, name, words);
    }
}

fn number_if(to: &mut Writer, section: &str, name: &str, number: Option<f64>) {
    if let Some(number) = number {
        to.number(section, name, number);
    }
}

fn range(to: &mut Writer, section: &str, name: &str, range: &Option<Range>) {
    match range {
        Some(range) if range.is_one() => to.number(section, name, range.least),
        Some(Range { least, most }) => to.words(section, name, &format!("{least}, {most}")),
        None => {}
    }
}

fn take(from: &mut Reader<'_>) -> Plan {
    let version = from.number("practice", "version");
    if version != VERSION {
        from.refuse(from.line_of("practice", "version"), format!("the version has to be {VERSION}"));
    }
    let track = text(from, "practice", "track", LONGEST_NAME);
    let car = text(from, "practice", "car", LONGEST_NAME);
    let message = text_if(from, "practice", "message", LONGEST_NOTE);
    let mut exercises = Vec::new();
    for number in 1..=MOST_EXERCISES {
        // A gap in the numbers leaves the sections after it unknown, which refuses them.
        if !from.has_section(&format!("exercise {number}")) {
            break;
        }
        exercises.push(exercise(from, number));
    }
    let page = Page::take(from);
    if exercises.is_empty() && message.is_none() && page.is_none() {
        from.refuse(0, String::from("there is neither [exercise 1] nor a `message` nor a [page]"));
    }
    if page.is_some() && !(exercises.is_empty() && message.is_none()) {
        from.refuse(from.line_of("page", "title"), String::from("a [page] comes alone, without exercises and without a `message`"));
    }
    Plan { track, car, message, page, exercises }
}

fn exercise(from: &mut Reader<'_>, number: usize) -> Exercise {
    let section = format!("exercise {number}");
    if from.line_of(&format!("start {number}"), "lap") > 0 {
        for name in ["tyres", "abs", "traction_control", "automatic_shifting"] {
            let line = from.line_of(&section, name);
            if line > 0 {
                from.refuse(line, format!("a piece of a lap has the tyres and aids of that lap, so leave `{name}` out"));
            }
        }
        if from.has_section(&format!("setup {number}")) {
            from.refuse(from.line_of(&format!("start {number}"), "lap"), format!("a piece of a lap has the setup of that lap, so leave [setup {number}] out"));
        }
    }
    Exercise {
        title: text(from, &section, "title", LONGEST_TITLE),
        note: text_if(from, &section, "note", LONGEST_NOTE),
        start: start(from, number),
        tyres: choice_if(from, &section, "tyres", &TYRES).map(|at| if at == 0 { Tyres::Warm } else { Tyres::Cold }),
        has_abs: choice_if(from, &section, "abs", &ON).map(|at| at == 1),
        has_traction_control: choice_if(from, &section, "traction_control", &ON).map(|at| at == 1),
        is_automatic: choice_if(from, &section, "automatic_shifting", &ON).map(|at| at == 1),
        setup: setup(from, number),
        goal: goal(from, number),
    }
}

fn start(from: &mut Reader<'_>, number: usize) -> Start {
    let section = format!("start {number}");
    if from.line_of(&section, "lap") > 0 {
        let lap = text(from, &section, "lap", LONGEST_NAME);
        let begin = within(from, &section, "from", 0.0, LONG);
        let until = within(from, &section, "to", 0.0, LONG);
        if until <= begin {
            from.refuse(from.line_of(&section, "to"), String::from("`to` has to be later than `from`"));
        }
        return Start::Piece { lap, from: begin, to: until };
    }
    let place = within(from, &section, "place", 0.0, FAR);
    let offset = range_if(from, &section, "offset", -WIDE, WIDE);
    let speed = range_if(from, &section, "speed", 0.0, FAST);
    let gear = whole_if(from, &section, "gear", MOST_GEARS).map(|gear| gear as i32);
    let end = within(from, &format!("end {number}"), "place", 0.0, FAR);
    Start::Driven { place, offset, speed, gear, end }
}

fn setup(from: &mut Reader<'_>, number: usize) -> Option<Setup> {
    let section = format!("setup {number}");
    if !from.has_section(&section) {
        return None;
    }
    let mut setup = Setup::new(&from.words_if(&section, "name").unwrap_or(String::from("From the agent")));
    for value in Value::ALL {
        setup.values[value as usize] = number_from(from, &section, &value.path(), f64::MIN, f64::MAX);
    }
    Some(setup)
}

fn goal(from: &mut Reader<'_>, number: usize) -> Option<Goal> {
    let section = format!("goal {number}");
    if !from.has_section(&section) {
        return None;
    }
    let times = whole_if(from, &section, "times", MOST_TIMES).unwrap_or(1.0) as u32;
    let time = number_from(from, &section, "time", 0.0, LONG);
    let lowest_speed = number_from(from, &section, "lowest_speed", 0.0, FAST);
    let last_speed = number_from(from, &section, "last_speed", 0.0, FAST);
    let braking = number_from(from, &section, "braking", 0.0, FAR);
    let then = match choice_if(from, &section, "then", &THEN) {
        Some(1) => Then::Faster(within(from, &section, "by", 0.1, FAST)),
        Some(2) => Then::Next,
        _ => Then::Stay,
    };
    Some(Goal { times, time, lowest_speed, last_speed, braking, then })
}

/// Words for people, on one line. What can't be shown is refused, and so is what is too long.
fn text(from: &mut Reader<'_>, section: &str, name: &str, most: usize) -> String {
    let words = from.words(section, name);
    proper(from, section, name, most, words)
}

fn text_if(from: &mut Reader<'_>, section: &str, name: &str, most: usize) -> Option<String> {
    let words = from.words_if(section, name)?;
    Some(proper(from, section, name, most, words))
}

fn proper(from: &mut Reader<'_>, section: &str, name: &str, most: usize, words: String) -> String {
    let line = from.line_of(section, name);
    if line > 0 && words.is_empty() {
        from.refuse(line, format!("`{name}` is empty"));
    }
    if words.chars().count() > most {
        from.refuse(line, format!("`{name}` has more than {most} characters"));
    }
    if words.chars().any(|sign| sign.is_control()) {
        from.refuse(line, format!("`{name}` has signs that can't be shown"));
    }
    words
}

fn within(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> f64 {
    let number = from.number(section, name);
    check(from, section, name, number, least, most);
    number
}

/// `None` without the field.
fn number_from(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> Option<f64> {
    if from.line_of(section, name) == 0 {
        return None;
    }
    Some(within(from, section, name, least, most))
}

/// From 1 to `most`.
fn whole_if(from: &mut Reader<'_>, section: &str, name: &str, most: f64) -> Option<f64> {
    let number = number_from(from, section, name, 1.0, most)?;
    if number.floor() != number {
        from.refuse(from.line_of(section, name), format!("`{name}` has to be a whole number"));
    }
    Some(number)
}

fn range_if(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> Option<Range> {
    let line = from.line_of(section, name);
    if line == 0 {
        return None;
    }
    let numbers = from.list(section, name);
    for number in &numbers {
        check(from, section, name, *number, least, most);
    }
    match numbers[..] {
        [number] => Some(Range::only(number)),
        [low, high] if low <= high => Some(Range { least: low, most: high }),
        _ => {
            from.refuse(line, format!("`{name}` has to be one number, or the least and the most of a range"));
            None
        }
    }
}

fn choice_if(from: &mut Reader<'_>, section: &str, name: &str, names: &[&str]) -> Option<usize> {
    if from.line_of(section, name) == 0 {
        return None;
    }
    Some(from.choice(section, name, names))
}

fn check(from: &mut Reader<'_>, section: &str, name: &str, number: f64, least: f64, most: f64) {
    if !(number >= least && number <= most) {
        let range = if least == f64::MIN { String::from("a number") } else { format!("from {least} to {most}") };
        from.refuse(from.line_of(section, name), format!("`{name}` has to be {range}, found {number}"));
    }
}
