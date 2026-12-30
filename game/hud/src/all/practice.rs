//! An exercise, in place of the lap times: the clock and what tells the attempt apart from the best one at the top left,
//! the attempts below it, and at the top in the middle what happens next or how it went.

use super::gauges::{self, share, AMBER, CORNER, GREEN, INK, LABEL, MARGIN, PAD, PANEL, QUIET, RED, TRACK};
use super::{laps, race};
use super::race_view::{between, between_for};
use canvas::{clock, difference, fixed, wrapped, Align, Canvas, Colour, Grid, NO_TIME};
use tb_types::ControlInput;

/// Everything to show of an exercise.
#[derive(Clone, Debug, PartialEq)]
pub struct Practice {
    pub stage: PracticeStage,
    /// Of the present attempt, or of the last one until the next begins.
    pub number: u32,
    /// By how many ticks the driver is behind the ghost, and below 0 ahead. It has room once the lamps are gone.
    pub gap: Option<f64>,
    /// What the present or the next attempt is compared with.
    pub best: Option<Passage>,
    pub last: Attempt,
    /// In the lead-in, what the car would get from the driver.
    pub own: Option<ControlInput>,
    /// How far the goal is after the last attempt, in capitals.
    pub goal: Option<String>,
    /// Where the piece begins and how long it is, as shares of the track.
    pub piece: Option<(f64, f64)>,
    /// Its corners in the order of driving, beside the map.
    pub corners: Vec<String>,
    /// Large in the lead-in, for whoever drives the piece for the first time.
    pub headline: Option<String>,
    /// The last attempt in a sentence. It stays until the driver has the car again.
    pub words: Option<String>,
    /// The newest one first. Only the first `MOST_ATTEMPTS` have room, and without any there is no list.
    pub attempts: Vec<Attempt>,
    /// For a new player: this in the middle, and nothing else but the lamps and the gap.
    pub quiet: Option<Quiet>,
}

impl Practice {
    /// For a new player who isn't in an exercise.
    pub fn of_a_drive(quiet: Quiet) -> Practice {
        let nothing = Passage { ticks: 0, braked: Braked::Never, lowest_speed: 0.0, last_speed: 0.0 };
        Practice {
            stage: PracticeStage::Driving { ticks: GREEN_FOR },
            number: 0,
            gap: None,
            best: None,
            last: Attempt { number: 0, failure: None, passage: nothing, against: None },
            own: None,
            goal: None,
            piece: None,
            corners: Vec::new(),
            headline: None,
            words: None,
            attempts: Vec::new(),
            quiet: Some(quiet),
        }
    }
}

/// What a new player reads while driving. Without a title there is nothing to say now.
#[derive(Clone, Debug, PartialEq)]
pub struct Quiet {
    /// Small, above the title.
    pub label: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeStage {
    /// The car drives by itself, for `left` more of `of` ticks.
    LeadIn { left: u32, of: u32 },
    /// The driver has had the car for so many ticks.
    Driving { ticks: u64 },
    /// The driver still has the car, but the attempt has ended.
    Over,
}

/// One that is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempt {
    /// From 1 on, or 0 for the drive that the exercise was made from.
    pub number: u32,
    /// Why it has no time.
    pub failure: Option<&'static str>,
    pub passage: Passage,
    /// The best one before it.
    pub against: Option<Passage>,
}

/// How the car got through the piece. Speeds are in m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub ticks: u64,
    pub braked: Braked,
    pub lowest_speed: f64,
    pub last_speed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Braked {
    Never,
    /// Before the piece began.
    AtTheStart,
    /// So many m after its start.
    After(f64),
}

pub const MOST_ATTEMPTS: usize = 8;

const HEIGHT: f64 = 220.0;
const TIME: f64 = 44.0;
const VALUE: f64 = 16.0;
const CHANGE: f64 = 13.0;
/// Where the values end, and to the right of that is what they differ by.
const VALUES: f64 = 212.0;

const LIST: f64 = MARGIN + HEIGHT + 8.0;
const ROW: f64 = 23.0;
const LIST_PAD: f64 = 8.0;

const LAMPS: u32 = 3;
const LAMPS_HEIGHT: f64 = 52.0;
const LEAD_HEIGHT: f64 = 142.0;
const RESULT_HEIGHT: f64 = 96.0;
/// Below that, the corners' names or the words.
const HEADLINE_HEIGHT: f64 = 40.0;
const HEADLINE: f64 = 22.0;
const WORDS: f64 = 14.0;
const WORDS_ROW: f64 = 22.0;
const WORDS_LINES: usize = 3;
/// So many ticks the lamps stay green after the driver has got the car.
const GREEN_FOR: u64 = 600;

/// Of a new player's words, below the lamps if they are there.
const QUIET_HEIGHT: f64 = 104.0;
const QUIET_TITLE: f64 = 24.0;
const QUIET_TEXT: f64 = 16.0;
/// On each side of the longest line.
const QUIET_PAD: f64 = 20.0;

/// How far down it reaches in the middle and on the left, in units of the design. 0 if nothing is there.
pub(super) fn middle_bottom(practice: &Practice) -> f64 {
    if let Some(quiet) = &practice.quiet {
        let lamps = if lamps_of(practice.stage).is_some() { LAMPS_HEIGHT } else { 0.0 };
        return match (quiet.title.is_empty(), lamps > 0.0) {
            (false, _) => MARGIN + lamps + QUIET_HEIGHT,
            (true, true) => MARGIN + lamps,
            (true, false) => practice.gap.filter(|_| is_driving(practice)).map_or(0.0, |_| MARGIN + race::GAP_HEIGHT),
        };
    }
    match practice.stage {
        PracticeStage::LeadIn { .. } => MARGIN + LEAD_HEIGHT + below_height(practice),
        PracticeStage::Driving { ticks } if ticks < GREEN_FOR => MARGIN + LAMPS_HEIGHT,
        PracticeStage::Driving { .. } => practice.gap.map_or(0.0, |_| MARGIN + race::GAP_HEIGHT),
        PracticeStage::Over => MARGIN + RESULT_HEIGHT + below_height(practice),
    }
}

/// What the names or the words take. How many lines there will be depends on the window, so there is room for all.
fn below_height(practice: &Practice) -> f64 {
    let is_leading_in = matches!(practice.stage, PracticeStage::LeadIn { .. });
    match (&practice.headline, &practice.words) {
        (Some(_), _) if is_leading_in => HEADLINE_HEIGHT,
        (_, Some(_)) => WORDS_ROW * WORDS_LINES as f64 + 6.0,
        _ => 0.0,
    }
}

/// `top` is where the rest of the panel ends.
fn below(canvas: &mut Canvas<'_>, practice: &Practice, grid: &Grid, width: f64, top: f64) {
    let (middle, room, scale) = (grid.across(0.5 * width), grid.scale * (width - 28.0), grid.scale);
    let is_leading_in = matches!(practice.stage, PracticeStage::LeadIn { .. });
    match (&practice.headline, &practice.words) {
        (Some(names), _) if is_leading_in => {
            let capital = canvas.fitting(names, scale * HEADLINE, room);
            canvas.text(middle, grid.down(top + 24.0), Align::Centre, capital, names, AMBER);
        }
        (_, Some(words)) => {
            for (i, line) in wrapped(canvas, words, scale * WORDS, room, WORDS_LINES).iter().enumerate() {
                canvas.text(middle, grid.down(top + 14.0 + WORDS_ROW * i as f64), Align::Centre, scale * WORDS, line, INK);
            }
        }
        _ => {}
    }
}

pub(super) fn left_bottom(practice: &Practice) -> f64 {
    if practice.quiet.is_some() {
        return 0.0;
    }
    match practice.attempts.len().min(MOST_ATTEMPTS) {
        0 => MARGIN + HEIGHT,
        count => LIST + ROW * count as f64 + 2.0 * LIST_PAD,
    }
}

/// The times and the list of attempts below them.
pub(super) fn times(canvas: &mut Canvas<'_>, practice: &Practice, is_mph: bool, grid: Grid) {
    if grid.scale > 0.0 && practice.quiet.is_none() {
        panel(canvas, practice, is_mph, grid);
        list(canvas, practice, grid);
    }
}

/// What is in the middle.
pub(super) fn draw(canvas: &mut Canvas<'_>, practice: &Practice, car: &ControlInput, scale: f64) {
    if !(scale > 0.0) {
        return;
    }
    if let Some(quiet) = &practice.quiet {
        return draw_quiet(canvas, practice, quiet, scale);
    }
    match practice.stage {
        PracticeStage::LeadIn { left, of } => lead_in(canvas, practice, left, of, car, scale),
        PracticeStage::Driving { ticks } if ticks < GREEN_FOR => {
            let (grid, width) = between(canvas, LAMPS_HEIGHT, scale);
            lamps(canvas, &grid, width, LAMPS, GREEN);
        }
        PracticeStage::Driving { .. } => {
            if let Some(gap) = practice.gap {
                race::draw_gap(canvas, &race::compared(gap), scale);
            }
        }
        PracticeStage::Over => result(canvas, practice, scale),
    }
}

fn is_driving(practice: &Practice) -> bool {
    matches!(practice.stage, PracticeStage::Driving { .. })
}

/// How many are lit and in which colour, while there are lamps.
fn lamps_of(stage: PracticeStage) -> Option<(u32, Colour)> {
    match stage {
        PracticeStage::LeadIn { left, of } => Some((lit(left, of), RED)),
        PracticeStage::Driving { ticks } if ticks < GREEN_FOR => Some((LAMPS, GREEN)),
        _ => None,
    }
}

/// The lamps, and below them what there is to say. Otherwise the gap has the room.
fn draw_quiet(canvas: &mut Canvas<'_>, practice: &Practice, quiet: &Quiet, scale: f64) {
    let lit = lamps_of(practice.stage);
    let top = if lit.is_some() { LAMPS_HEIGHT } else { 0.0 };
    let has_words = !quiet.title.is_empty();
    if lit.is_none() && !has_words {
        if let Some(gap) = practice.gap.filter(|_| is_driving(practice)) {
            race::draw_gap(canvas, &race::compared(gap), scale);
        }
        return;
    }
    // A whole sentence is to be read at a glance, so the panel grows with it instead of the letters getting small.
    let wanted = [(LABEL, &quiet.label), (QUIET_TITLE, &quiet.title), (QUIET_TEXT, &quiet.text)].map(|(capital, text)| canvas.measure(text, scale * capital) / scale);
    let wanted = if has_words { wanted.into_iter().fold(0.0, f64::max) + 2.0 * QUIET_PAD } else { 0.0 };
    let (grid, width) = between_for(canvas, top + if has_words { QUIET_HEIGHT } else { 0.0 }, scale, wanted);
    if let Some((lit, colour)) = lit {
        lamps(canvas, &grid, width, lit, colour);
    }
    if !has_words {
        return;
    }
    let (middle, room) = (grid.across(0.5 * width), scale * (width - QUIET_PAD));
    let mut line = |y: f64, capital: f64, text: &str, colour: Colour| {
        let capital = canvas.fitting(text, scale * capital, room);
        canvas.text(middle, grid.down(top + y), Align::Centre, capital, text, colour);
    };
    // Without a text, the title has the middle.
    let title = if quiet.text.is_empty() { 70.0 } else { 58.0 };
    line(24.0, LABEL, &quiet.label, QUIET);
    line(title, QUIET_TITLE, &quiet.title, INK);
    line(88.0, QUIET_TEXT, &quiet.text, AMBER);
}

/// How many are lit. The last one goes out as the driver gets the car.
pub(super) fn lit(left: u32, of: u32) -> u32 {
    (left as u64 * LAMPS as u64).div_ceil(of.max(1) as u64).min(LAMPS as u64) as u32
}

fn title(number: u32) -> String {
    if number == 0 { String::from("FIRST DRIVE") } else { format!("ATTEMPT {number}") }
}

/// By how much `value` is above `other`, in whole numbers.
fn change(value: f64, other: f64) -> String {
    let text = fixed(value.round() - other.round(), 0, 999.0);
    if value.round() > other.round() { format!("+{text}") } else { text }
}

pub(super) fn braked_text(braked: Braked) -> String {
    match braked {
        Braked::Never => String::from("-"),
        Braked::AtTheStart => String::from("AT START"),
        Braked::After(metres) => format!("{} m", fixed(metres, 0, 99999.0)),
    }
}

/// In the lead-in and after an attempt, the last one's. While driving, those of the best one, which are to be beaten.
fn panel(canvas: &mut Canvas<'_>, practice: &Practice, is_mph: bool, grid: Grid) {
    let scale = grid.scale;
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, HEIGHT), scale * CORNER, PANEL);
    let (left, right) = (grid.across(PAD), grid.across(laps::WIDTH - PAD));
    let last = &practice.last;
    let (number, ticks, colour, shown, against) = match practice.stage {
        PracticeStage::Driving { ticks } => (practice.number, ticks, INK, practice.best, None),
        _ => {
            let colour = if last.failure.is_some() { QUIET } else { INK };
            (last.number, last.passage.ticks, colour, Some(last.passage), last.against)
        }
    };
    canvas.text(left, grid.down(33.0), Align::Left, scale * LABEL, &title(number), QUIET);
    if let (Some(failure), false) = (last.failure, matches!(practice.stage, PracticeStage::Driving { .. })) {
        laps::tag(canvas, &grid, &failure.to_uppercase());
    }
    let time = clock(ticks);
    canvas.text(left, grid.down(92.0), Align::Left, canvas.fitting(&time, scale * TIME, right - left), &time, colour);

    let (unit, unit_name) = gauges::unit_of_speed(is_mph);
    let front = if matches!(practice.stage, PracticeStage::Driving { .. }) { QUIET } else { INK };
    let best = practice.best.map_or(String::from(NO_TIME), |best| clock(best.ticks));
    let gained = against.filter(|_| last.failure.is_none()).map(|against| (last.passage.ticks, against.ticks));
    let mut rows = vec![(
        "BEST",
        best,
        if practice.best.is_some() { INK } else { QUIET },
        gained.map_or(String::new(), |(ticks, against)| difference(ticks, against)),
        gained.map_or(INK, |(ticks, against)| colour_of(ticks, against)),
    )];
    let braked = shown.map_or(String::from("-"), |shown| braked_text(shown.braked));
    let later = match (shown.map(|shown| shown.braked), against.map(|against| against.braked)) {
        (Some(Braked::After(own)), Some(Braked::After(other))) => change(own, other),
        _ => String::new(),
    };
    rows.push(("BRAKED AFTER", braked, front, later, INK));
    let of_speed = |name: &'static str, speed: fn(&Passage) -> f64| {
        let value = shown.map_or(String::from("-"), |shown| format!("{} {unit_name}", fixed(unit * speed(&shown), 0, 999.0)));
        // One that failed ended somewhere else.
        let faster = shown.zip(against.filter(|_| last.failure.is_none())).map(|(own, other)| change(unit * speed(&own), unit * speed(&other)));
        (name, value, front, faster.unwrap_or_default(), INK)
    };
    rows.push(of_speed("LOWEST", |passage| passage.lowest_speed));
    rows.push(of_speed("AT THE END", |passage| passage.last_speed));
    for (i, (name, value, colour, change, change_colour)) in rows.iter().enumerate() {
        let baseline = grid.down(125.0 + 25.0 * i as f64);
        canvas.text(left, baseline, Align::Left, scale * LABEL, name, QUIET);
        canvas.text(grid.across(VALUES), baseline, Align::Right, scale * VALUE, value, *colour);
        canvas.text(right, baseline, Align::Right, scale * CHANGE, change, *change_colour);
    }
}

/// Of a difference in time.
fn colour_of(ticks: u64, against: u64) -> Colour {
    if ticks < against {
        GREEN
    } else if ticks > against {
        AMBER
    } else {
        INK
    }
}

fn list(canvas: &mut Canvas<'_>, practice: &Practice, times: Grid) {
    if practice.attempts.is_empty() {
        return;
    }
    let scale = times.scale;
    let grid = Grid { y: times.y - scale * MARGIN + scale * LIST, ..times };
    let height = left_bottom(practice) - LIST;
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, height), scale * CORNER, PANEL);
    for (i, attempt) in practice.attempts.iter().take(MOST_ATTEMPTS).enumerate() {
        let baseline = grid.down(LIST_PAD + ROW * i as f64 + 17.0);
        canvas.text(grid.across(PAD), baseline, Align::Left, scale * CHANGE, &format!("{}", attempt.number), QUIET);
        let is_best = practice.best.is_some_and(|best| best == attempt.passage);
        let (text, colour) = match attempt.failure {
            Some(failure) => (String::from(failure), QUIET),
            None => (clock(attempt.passage.ticks), if is_best { GREEN } else { INK }),
        };
        canvas.text(grid.across(PAD + 50.0), baseline, Align::Left, scale * CHANGE, &text, colour);
        if let (Some(against), None) = (attempt.against, attempt.failure) {
            let (text, colour) = (difference(attempt.passage.ticks, against.ticks), colour_of(attempt.passage.ticks, against.ticks));
            canvas.text(grid.across(laps::WIDTH - PAD), baseline, Align::Right, scale * CHANGE, &text, colour);
        }
    }
}

fn lamps(canvas: &mut Canvas<'_>, grid: &Grid, width: f64, lit: u32, colour: Colour) {
    let scale = grid.scale;
    let step = (0.25 * width).min(56.0);
    for i in 0..LAMPS {
        let x = grid.across(0.5 * width) + scale * step * (i as f64 - 0.5 * (LAMPS - 1) as f64);
        canvas.disc(x, grid.y + scale * 0.5 * LAMPS_HEIGHT, scale * (0.36 * step).min(16.0), if i < lit { colour } else { TRACK });
    }
}

/// The lamps, and below them what the car does by itself with what the driver would do close under it.
fn lead_in(canvas: &mut Canvas<'_>, practice: &Practice, left: u32, of: u32, car: &ControlInput, scale: f64) {
    let (grid, width) = between(canvas, LEAD_HEIGHT + below_height(practice), scale);
    below(canvas, practice, &grid, width, LEAD_HEIGHT);
    lamps(canvas, &grid, width, lit(left, of), RED);
    let own = practice.own.unwrap_or(ControlInput::NONE);
    // A narrow window has room for a letter only, as beside the bars of the pedals.
    let is_narrow = width < 240.0;
    let (names, bars) = (14.0, if is_narrow { 32.0 } else { 100.0 });
    let room = width - bars - 14.0;
    for (i, (name, theirs, own)) in
        [("STEER", car.steering, own.steering), ("BRAKE", car.brake, own.brake), ("THROTTLE", car.throttle, own.throttle)]
            .into_iter()
            .enumerate()
    {
        let y = LAMPS_HEIGHT + 2.0 + 22.0 * i as f64;
        canvas.text(grid.across(names), grid.down(y + 13.0), Align::Left, scale * LABEL, if is_narrow { &name[..1] } else { name }, QUIET);
        for (y, height, value, colour) in [(y, 8.0, theirs, INK), (y + 9.0, 5.0, own, AMBER)] {
            canvas.fill(grid.area(bars, y, room, height), TRACK);
            // Positive is to the left.
            let (from, to) = if i == 0 {
                (0.5 * room * (1.0 - share(value)), 0.5 * room * (1.0 + share(-value)))
            } else {
                (0.0, room * share(value))
            };
            canvas.fill(grid.area(bars + from, y, to - from, height), colour);
        }
    }
    let baseline = grid.down(LEAD_HEIGHT - 10.0);
    canvas.text(grid.across(bars), baseline, Align::Left, scale * LABEL, "CAR", INK);
    canvas.text(grid.across(width - 14.0), baseline, Align::Right, scale * LABEL, "YOU", AMBER);
}

/// How the attempt went, as large as something that one reads while driving on.
fn result(canvas: &mut Canvas<'_>, practice: &Practice, scale: f64) {
    let (last, goal) = (&practice.last, practice.goal.as_deref());
    let (grid, width) = between(canvas, RESULT_HEIGHT + below_height(practice), scale);
    below(canvas, practice, &grid, width, RESULT_HEIGHT);
    let (middle, room) = (grid.across(0.5 * width), scale * (width - 20.0));
    let title = goal.map_or_else(|| title(last.number), |goal| format!("{}, {goal}", title(last.number)));
    let label = canvas.fitting(&title, scale * LABEL, room);
    canvas.text(middle, grid.down(25.0), Align::Centre, label, &title, QUIET);
    let line = |canvas: &mut Canvas<'_>, y: f64, capital: f64, text: &str, colour: Colour| {
        let capital = canvas.fitting(text, scale * capital, room);
        canvas.text(middle, grid.down(y), Align::Centre, capital, text, colour);
    };
    if let Some(failure) = last.failure {
        line(canvas, 63.0, 24.0, failure, AMBER);
        return;
    }
    line(canvas, 53.0, 20.0, &clock(last.passage.ticks), INK);
    if let Some(against) = last.against {
        let (ticks, against) = (last.passage.ticks, against.ticks);
        line(canvas, 84.0, 22.0, &difference(ticks, against), colour_of(ticks, against));
    }
}
