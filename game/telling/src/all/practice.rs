//! An exercise in words: what the driver is told of it, and the attempts so far.

use approach::{NoWay, NEAR};
use coach::{Goal, Miss, Standing};
use content::starts::Unmade;
use exercise::{Braking, End, Forgotten, Mark, Outcome, Reason, Refusal, Stage};
use hud::{Attempt, Braked, Passage, Practice, PracticeStage, MOST_ATTEMPTS};
use session::{ExerciseNow, NoLesson, PracticeNote};
use tb_types::KMH_PER_M_S;

/// So many attempts are kept.
const MOST: usize = 200;

/// The attempts of the present exercise.
pub struct Diary {
    /// The oldest one first.
    attempts: Vec<Outcome>,
    /// The drive that the exercise was made from.
    first: Option<Outcome>,
    /// Of all, also of those that aren't kept any more, but for the median.
    sum: Sum,
    /// Its attempts have had different starts, so only those from the same one can be compared.
    varies: bool,
}

/// What there is to know of the exercise besides its attempts.
pub struct About<'a> {
    pub goal: Option<(&'a Goal, Option<Miss>)>,
    pub them: Them,
    /// Its corners in the order of driving, and the length of the track in m.
    pub corners: Vec<String>,
    pub round: f64,
    pub is_mph: bool,
}

/// Whose the first drive was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Them {
    Computer,
    /// The player's own, or that of a kept lap.
    FirstDrive,
}

impl Them {
    pub fn name(self) -> &'static str {
        match self {
            Them::Computer => "the computer",
            Them::FirstDrive => "the first drive",
        }
    }
}

/// Less than this is no other place to brake at, in m, and no other speed, in km/h or mph.
const OTHER_PLACE: f64 = 5.0;
const OTHER_SPEED: f64 = 3.0;
/// And no other time, in ticks.
const OTHER_TIME: f64 = 10.0;

/// By how many ticks the one took longer than the other.
pub fn gap_of(one: &Mark, other: &Mark) -> f64 {
    one.ticks as f64 - other.ticks as f64
}

/// By how many m the one began to brake later than the other, and below 0 earlier. `None` if that is about the same, or if
/// one of them didn't brake.
pub fn braked_later(one: &Mark, other: &Mark) -> Option<f64> {
    let place = |mark: &Mark| match mark.keys.braking {
        Braking::Never => None,
        Braking::FromTheStart => Some(0.0),
        Braking::At(metres) => Some(metres),
    };
    Some(place(one)? - place(other)?).filter(|later| later.abs() >= OTHER_PLACE)
}

fn in_units(speed: f64, is_mph: bool) -> f64 {
    speed * KMH_PER_M_S / if is_mph { 1.609344 } else { 1.0 }
}

/// Whether the one is so much faster than the other that it matters. Both are in m/s.
pub fn is_other_speed(one: f64, other: f64, is_mph: bool) -> bool {
    in_units(one - other, is_mph) >= OTHER_SPEED
}

/// Such as "Kanzel, then Heimkehr".
pub fn names_text(corners: &[String]) -> Option<String> {
    match corners {
        [] => None,
        [one] => Some(one.clone()),
        [one, two] => Some(format!("{one}, then {two}")),
        [first, .., last] => Some(format!("{first} to {last}")),
    }
}

/// What the attempts come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sum {
    /// Of those with a time, in ticks.
    pub best: Option<u64>,
    /// Of the last `MOST` attempts.
    pub median: Option<u64>,
    pub done: usize,
    pub failed: usize,
    pub restarted: usize,
}

impl Sum {
    const NONE: Sum = Sum { best: None, median: None, done: 0, failed: 0, restarted: 0 };
}

impl Diary {
    pub fn new() -> Diary {
        Diary { attempts: Vec::new(), first: None, sum: Sum::NONE, varies: false }
    }

    pub fn hear(&mut self, note: &PracticeNote) {
        match note {
            PracticeNote::Made(_, now) if now.is_variant => self.varies = true,
            PracticeNote::Made(first, _) => *self = Diary { first: Some(*first), ..Diary::new() },
            PracticeNote::Attempt(outcome) => {
                if self.attempts.len() >= MOST {
                    self.attempts.remove(0);
                }
                self.attempts.push(*outcome);
                let (ticks, sum) = (outcome.mark.ticks, &mut self.sum);
                match outcome.end {
                    End::Done => {
                        sum.done += 1;
                        sum.best = Some(sum.best.map_or(ticks, |best| best.min(ticks)));
                    }
                    End::Failed(_) => sum.failed += 1,
                    End::Restarted => sum.restarted += 1,
                }
            }
            _ => {}
        }
    }

    /// The newest one first.
    pub fn attempts(&self) -> impl Iterator<Item = Attempt> + '_ {
        self.attempts.iter().rev().map(attempt)
    }

    pub fn first(&self) -> Option<Attempt> {
        self.first.as_ref().map(attempt)
    }

    pub fn sum(&self) -> Sum {
        let mut times: Vec<u64> = self.attempts.iter().filter(|one| one.end == End::Done).map(|one| one.mark.ticks).collect();
        times.sort();
        let count = times.len();
        // Of an even number, the mean of the two in the middle.
        let median = if count == 0 { None } else { Some((times[(count - 1) / 2] + times[count / 2]) / 2) };
        Sum { median, ..self.sum }
    }

    /// The last attempt in a sentence: how it went against the ones before it, and why. The first one goes against the drive
    /// that it was made from.
    pub fn verdict(&self, about: &About<'_>) -> Option<String> {
        let (last, before) = self.attempts.split_last()?;
        // From another start, none of them is a measure for it.
        let earlier: Vec<&Outcome> = before.iter().filter(|one| one.end == End::Done && !self.varies).collect();
        let best = earlier.iter().min_by_key(|one| one.mark.ticks);
        let first = self.first.filter(|first| first.end == End::Done && !self.varies).map(|first| first.mark).or(last.against.filter(|_| best.is_none()));
        let (other, name) = match (best, first) {
            (Some(best), _) => (best.mark, format!("attempt {}", best.number)),
            (None, Some(first)) => (first, String::from(about.them.name())),
            (None, None) if last.end == End::Done => return Some(String::from("That is the time to beat")),
            (None, None) => (last.mark, String::new()),
        };
        let than = if best.is_some() { format!("than in {name}") } else { format!("than {name}") };
        let braking = braked_later(&last.mark, &other).map(|later| format!("braked {:.0} m {}", later.abs(), if later > 0.0 { "later" } else { "earlier" }));
        match last.end {
            End::Restarted => return None,
            End::Failed(reason) => {
                let why = reason_text(reason);
                return Some(braking.map_or(String::from(why), |braking| format!("{why}: {braking} {than}")));
            }
            End::Done => {}
        }
        let gap = gap_of(&last.mark, &other);
        let is_slowest = earlier.len() > 1 && earlier.iter().all(|one| gap_of(&last.mark, &one.mark) > OTHER_TIME);
        let mut names_other = true;
        let mut text = if gap.abs() < OTHER_TIME {
            format!("As quick as {name}")
        } else if best.is_some() && gap < 0.0 {
            names_other = false;
            format!("Fastest so far, by {:.2} s", gap.abs() * tb_types::DT)
        } else if is_slowest {
            names_other = false;
            String::from("Slowest so far")
        } else {
            format!("{:.2} s {} than {name}", gap.abs() * tb_types::DT, if gap < 0.0 { "quicker" } else { "slower" })
        };
        let changed = |own: f64, other: f64, place: &str| {
            let by = in_units(own - other, about.is_mph);
            let unit = if about.is_mph { "mph" } else { "km/h" };
            (by.abs() >= OTHER_SPEED).then(|| format!("{:.0} {unit} {} {place}", by.abs(), if by > 0.0 { "faster" } else { "slower" }))
        };
        let (own, theirs) = (last.mark.keys, other.keys);
        let is_best_exit = gap > OTHER_TIME && !earlier.is_empty() && earlier.iter().all(|one| is_other_speed(own.last_speed, one.mark.keys.last_speed, about.is_mph));
        if is_best_exit {
            text.push_str(", but the fastest at the end");
        }
        let at_the_end = changed(own.last_speed, theirs.last_speed, "at the end").filter(|_| !is_best_exit);
        let short = about.goal.and_then(|(goal, miss)| short_of(goal, miss?, last, about.is_mph));
        // No more than one can keep in mind.
        let most = if short.is_some() { 1 } else { 2 };
        let reasons: Vec<String> = [braking, changed(own.lowest_speed, theirs.lowest_speed, if about.corners.is_empty() { "at the slowest point" } else { "in the corner" }), at_the_end].into_iter().flatten().take(most).collect();
        if !reasons.is_empty() {
            text = format!("{text}: {}", reasons.join(", "));
            if !names_other {
                text = format!("{text} {than}");
            }
        }
        Some(short.map_or(text.clone(), |short| format!("{text}. {short}")))
    }

    /// For the display.
    pub fn view(&self, now: &ExerciseNow, gap: Option<f64>, has_list: bool, about: &About<'_>) -> Practice {
        let is_new = self.attempts.is_empty();
        Practice {
            piece: (about.round > 0.0).then(|| (now.start.place.distance / about.round, now.length / about.round)),
            headline: names_text(&about.corners).filter(|_| is_new),
            corners: about.corners.clone(),
            stage: match now.stage {
                Stage::LeadIn { left } => PracticeStage::LeadIn { left, of: now.lead },
                Stage::Driving { ticks } => PracticeStage::Driving { ticks },
                Stage::Over { .. } => PracticeStage::Over,
            },
            number: now.number,
            gap,
            best: now.best.as_ref().map(passage),
            last: attempt(&now.last),
            own: now.own,
            attempts: if has_list { self.attempts().take(MOST_ATTEMPTS).collect() } else { Vec::new() },
            quiet: None,
        }
    }
}

/// By how much an attempt missed its goal. `None` if it didn't get to the end.
fn short_of(goal: &Goal, miss: Miss, last: &Outcome, is_mph: bool) -> Option<String> {
    let Mark { ticks, keys } = last.mark;
    let unit = if is_mph { "mph" } else { "km/h" };
    let speed = |least: Option<f64>, own: f64| Some(in_units(least? - own, is_mph));
    let (by, is_little, what) = match miss {
        Miss::Undone => return None,
        Miss::LastSpeed => speed(goal.last_speed, keys.last_speed).map(|by| (format!("{by:.1} {unit}"), by < OTHER_SPEED, "short of the goal at the end"))?,
        Miss::LowestSpeed => speed(goal.lowest_speed, keys.lowest_speed).map(|by| (format!("{by:.1} {unit}"), by < OTHER_SPEED, "short of the goal in the corner"))?,
        Miss::Time => {
            let by = ticks as f64 * tb_types::DT - goal.time?;
            (format!("{by:.2} s"), by < 0.1, "over the goal's time")
        }
        Miss::Braking => {
            let Braking::At(place) = keys.braking else { return None };
            let by = goal.braking? - place;
            (format!("{by:.0} m"), by < OTHER_PLACE, "too early for the goal")
        }
    };
    Some(format!("{}{by} {what}", if is_little { "Only " } else { "" }))
}

fn passage(mark: &Mark) -> Passage {
    Passage {
        ticks: mark.ticks,
        braked: match mark.keys.braking {
            Braking::Never => Braked::Never,
            Braking::FromTheStart => Braked::AtTheStart,
            Braking::At(metres) => Braked::After(metres),
        },
        lowest_speed: mark.keys.lowest_speed,
        last_speed: mark.keys.last_speed,
    }
}

/// For the player's AI agent.
pub fn attempt_of(outcome: &Outcome) -> coach::Attempt {
    use coach::Verdict;
    let Mark { ticks, keys } = &outcome.mark;
    coach::Attempt {
        number: outcome.number,
        // The course knows these two.
        first: 0,
        meets_goal: false,
        verdict: match outcome.end {
            End::Done => Verdict::Done,
            End::Restarted => Verdict::Restarted,
            End::Failed(Reason::OffTrack) => Verdict::OffTrack,
            End::Failed(Reason::Backwards) => Verdict::Backwards,
            End::Failed(Reason::CameBack) => Verdict::CameBack,
            End::Failed(Reason::TooSlow) => Verdict::TooSlow,
            End::Failed(Reason::TooLong) => Verdict::TooLong,
            End::Failed(Reason::Fault) => Verdict::Fault,
        },
        time: *ticks as f64 * tb_types::DT,
        braking: match keys.braking {
            Braking::Never => None,
            Braking::FromTheStart => Some(0.0),
            Braking::At(metres) => Some(metres),
        },
        lowest_speed: keys.lowest_speed,
        last_speed: keys.last_speed,
    }
}

fn attempt(outcome: &Outcome) -> Attempt {
    Attempt {
        number: outcome.number,
        failure: match outcome.end {
            End::Done => None,
            End::Failed(reason) => Some(reason_text(reason)),
            End::Restarted => Some("Restarted"),
        },
        passage: passage(&outcome.mark),
        against: outcome.against.as_ref().map(passage),
    }
}

pub fn reason_text(reason: Reason) -> &'static str {
    match reason {
        Reason::Fault => "Simulation failed",
        Reason::OffTrack => "Off the track",
        Reason::Backwards => "Backwards",
        Reason::CameBack => "Rolled back",
        Reason::TooSlow => "Too slow",
        Reason::TooLong => "Took too long",
    }
}

/// As long as a start is set. `buttons` are what the driver presses for it.
pub fn start_is_set(buttons: &str) -> String {
    format!("The start is set. Press {buttons} again where the exercise ends")
}

/// How one makes an exercise, for the pause.
pub fn how_to(buttons: &str) -> String {
    format!("To practise a corner: on the straight, a little before you brake, press {buttons}. Press it again after the corner.")
}

/// What the driver reads once. `None` for what the display shows anyway.
pub fn notice_of(note: &PracticeNote) -> Option<String> {
    let text = match note {
        PracticeNote::Started | PracticeNote::Made(..) | PracticeNote::Attempt(_) | PracticeNote::Dropped(_) => return None,
        PracticeNote::Refused(Refusal::NoTrack) => "There is no track here to practise on",
        PracticeNote::Refused(Refusal::JustPut) => "Drive a few seconds first, since each attempt begins in the moving car",
        PracticeNote::Refused(Refusal::WasOff) => "The car was off the track just now, so an exercise can't start here",
        PracticeNote::Refused(Refusal::TooClose) => "The end has to be at least 20 m after the start",
        PracticeNote::Forgotten(Forgotten::TooLong) => "The start of the exercise is forgotten, since it was 90 s ago",
        PracticeNote::Forgotten(Forgotten::TooFar) => "The start of the exercise is forgotten, since it is too far back",
        PracticeNote::Forgotten(Forgotten::Changed) => "The start of the exercise is forgotten, since the driving aids changed",
        PracticeNote::Forgotten(Forgotten::Put) => "The start of the exercise is forgotten",
        PracticeNote::IsOn => "The exercise is on. You can end it in the pause",
        PracticeNote::Ended => "The exercise is over",
        PracticeNote::Broke => "The exercise is over, since the simulation fails on the way to its start",
    };
    Some(String::from(text))
}

/// Why a piece of a lap or drive that is watched can't be practised.
pub fn why_not(reason: NoLesson) -> &'static str {
    match reason {
        NoLesson::NotThere | NoLesson::GivenUp => "This can't be practised, since there is no recording of the drive any more.",
        NoLesson::OtherTrack => "This can't be practised, since the track has changed since then.",
        NoLesson::OtherCar => "This can't be practised, since the car was another one then.",
        NoLesson::Refused(Refusal::NoTrack) => "There is no track there to practise on.",
        NoLesson::Refused(Refusal::JustPut) => "Choose a later beginning: the car has to have driven for 3 s before it.",
        NoLesson::Refused(Refusal::WasOff) => "Choose another beginning: the car was off the track in the 3 s before it.",
        NoLesson::Refused(Refusal::TooClose) => "Choose a later end: it has to be a second and 20 m after the beginning.",
        NoLesson::Forgotten(Forgotten::TooLong) => "Choose an earlier end: an exercise takes 90 s at most.",
        NoLesson::Forgotten(Forgotten::TooFar) => "Choose an earlier end: an exercise is three quarters of a lap at most.",
        NoLesson::Forgotten(Forgotten::Changed) => "Choose another piece: the driving aids were switched in this one.",
        NoLesson::Forgotten(Forgotten::Put) => "Choose another piece: the car was put somewhere else in this one.",
    }
}

/// `speed` is in m/s.
pub fn speed_text(speed: f64, is_mph: bool) -> String {
    let kmh = speed * KMH_PER_M_S;
    if is_mph { format!("{:.0} mph", kmh / 1.609344) } else { format!("{kmh:.0} km/h") }
}

/// What the agent wants of the attempts, such as "3 attempts in a row under 9.80 s, braking 40 m after the start or later".
pub fn goal_text(goal: &Goal, is_mph: bool) -> String {
    let mut wishes = Vec::new();
    wishes.extend(goal.time.map(|time| format!("under {time:.2} s")));
    wishes.extend(goal.braking.map(|place| format!("braking {place:.0} m after the start or later")));
    wishes.extend(goal.lowest_speed.map(|speed| format!("never below {}", speed_text(speed, is_mph))));
    wishes.extend(goal.last_speed.map(|speed| format!("at least {} at the end", speed_text(speed, is_mph))));
    let attempts = match (goal.times, wishes.is_empty()) {
        (1, true) => return String::from("a clean attempt"),
        (times, true) => return format!("{times} clean attempts in a row"),
        (1, false) => String::from("an attempt"),
        (times, false) => format!("{times} attempts in a row"),
    };
    format!("{attempts} {}", wishes.join(", "))
}

/// How far the goal is after an attempt, for its review.
pub fn standing_text(standing: &Standing) -> String {
    let missed = match standing.miss {
        None => "This attempt counts",
        Some(Miss::Undone) => "This attempt doesn't count",
        Some(Miss::Braking) => "This attempt doesn't count, since you braked too early",
        Some(Miss::LowestSpeed) => "This attempt doesn't count, since you were too slow in between",
        Some(Miss::LastSpeed) => "This attempt doesn't count, since you were too slow at the end",
        Some(Miss::Time) => "This attempt doesn't count, since you took too long",
    };
    format!("{missed}: {} of {} so far", standing.in_a_row.min(standing.of), standing.of)
}

/// Why the exercise can't begin at the speed `wished`. `speed` writes one.
pub fn why_no_start(reason: &Unmade, wished: f64, speed: impl Fn(f64) -> String) -> String {
    match reason {
        Unmade::Way(NoWay::Missed(reached)) if (reached.speed - wished).abs() <= NEAR => {
            format!("The computer's driver doesn't get to the same side of the road at {}, so the start stays as it is", speed(wished))
        }
        Unmade::Way(NoWay::Missed(reached)) => format!("The computer's driver gets there at {} and not at {}, so the start stays as it is", speed(reached.speed), speed(wished)),
        Unmade::Way(NoWay::NoRoom | NoWay::Lost) => String::from("The computer's driver doesn't get through there, so the start stays as it is"),
        Unmade::Way(NoWay::TooLong) => format!("At {} the exercise would take more than 90 s, so the start stays as it is", speed(wished)),
        Unmade::Way(NoWay::GivenUp) => String::from("The start stays as it is"),
        Unmade::Lesson(_) | Unmade::File(_) => String::from("That start can't be made, so it stays as it is"),
    }
}

/// For the log.
pub fn line_of(note: &PracticeNote) -> String {
    let of = |outcome: &Outcome| format!("{} of {:.3} s, {:?}", outcome.number, outcome.mark.ticks as f64 * tb_types::DT, outcome.end);
    match note {
        PracticeNote::Made(first, _) => format!("Exercise: drive {}", of(first)),
        PracticeNote::Attempt(outcome) => format!("Exercise: attempt {}", of(outcome)),
        other => format!("Exercise: {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use exercise::{Keys, DONE};
    use session::{Beginning, Start};
    use tb_types::Aids;

    fn outcome(number: u32, end: End, ticks: u64) -> Outcome {
        let keys = Keys { braking: Braking::At(80.0), lowest_speed: 20.0, last_speed: 40.0 };
        Outcome { number, end, mark: Mark { ticks, keys }, against: None, is_best: false }
    }

    fn after(outcomes: &[Outcome]) -> Diary {
        let mut diary = Diary::new();
        diary.hear(&PracticeNote::Made(outcome(0, End::Done, 9_000), Beginning { lesson: 0, start: Start::NONE, is_variant: false }));
        for outcome in outcomes {
            diary.hear(&PracticeNote::Attempt(*outcome));
        }
        diary
    }

    #[test]
    fn only_times_count_for_best_and_median() {
        let failed = outcome(2, End::Failed(Reason::OffTrack), 1_000);
        let given_up = outcome(4, End::Restarted, 500);
        let diary = after(&[outcome(1, End::Done, 8_000), failed, outcome(3, End::Done, 7_000), given_up]);
        assert!(diary.sum() == Sum { best: Some(7_000), median: Some(7_500), done: 2, failed: 1, restarted: 1 });
        let odd = after(&[outcome(1, End::Done, 8_000), outcome(2, End::Done, 7_000), outcome(3, End::Done, 7_100)]);
        assert!(odd.sum().median == Some(7_100));
        assert!(after(&[failed]).sum() == Sum { best: None, median: None, done: 0, failed: 1, restarted: 0 });
    }

    #[test]
    fn the_newest_are_shown_and_the_oldest_go() {
        let all: Vec<Outcome> = (1..=203).map(|number| outcome(number, End::Done, 8_000 - u64::from(number == 1))).collect();
        let mut diary = after(&all);
        let numbers: Vec<u32> = diary.attempts().map(|attempt| attempt.number).collect();
        assert!(numbers.len() == 200 && numbers[0] == 203 && numbers[199] == 4);
        // The best one still counts, as on the display.
        assert!(diary.sum().best == Some(7_999) && diary.sum().done == 203);
        let mut now = ExerciseNow {
            stage: Stage::Over { left: DONE },
            number: 203,
            lead: 2_500,
            length: 300.0,
            progress: 300.0,
            best: None,
            last: all[202],
            own: None,
            has_other_hands: false,
            held: 0,
            aids: Aids::NONE,
            is_automatic: false,
            start: Start::NONE,
            lesson: 0,
        };
        let about = || About { goal: None, them: Them::Computer, corners: vec![String::from("A")], round: 1000.0, is_mph: false };
        let view = diary.view(&now, None, true, &about());
        assert!(view.attempts.len() == MOST_ATTEMPTS && view.attempts[0] == view.last && view.stage == PracticeStage::Over);
        now.stage = Stage::LeadIn { left: 900 };
        let view = diary.view(&now, None, false, &about());
        assert!(view.attempts.is_empty() && view.stage == PracticeStage::LeadIn { left: 900, of: 2_500 });
        assert!(view.piece == Some((0.0, 0.3)) && view.headline.is_none());
        // Before the first attempt, the corners have the room.
        let view = after(&[]).view(&now, None, false, &about());
        assert!(view.headline.as_deref() == Some("A"));
        // Another start of the same one takes nothing away.
        let variant = Beginning { lesson: 2, start: Start::NONE, is_variant: true };
        diary.hear(&PracticeNote::Made(outcome(0, End::Done, 1), variant));
        assert!(diary.attempts().count() == 200 && diary.first().is_some_and(|first| first.passage.ticks == 9_000));
        // Another exercise begins with none.
        diary.hear(&PracticeNote::Made(outcome(0, End::Failed(Reason::TooSlow), 9_000), Beginning { lesson: 0, start: Start::NONE, is_variant: false }));
        assert!(diary.attempts().count() == 0 && diary.first().is_some_and(|first| first.failure == Some("Too slow")));
    }

    #[test]
    fn a_goal_is_told_in_the_players_units() {
        let least = Goal { times: 1, time: None, lowest_speed: None, last_speed: None, braking: None, then: coach::Then::Stay };
        assert!(goal_text(&least, false) == "a clean attempt" && goal_text(&Goal { times: 3, ..least }, false) == "3 clean attempts in a row");
        let whole = Goal { times: 2, time: Some(9.8), lowest_speed: Some(20.0), last_speed: Some(50.0), braking: Some(40.0), ..least };
        let text = goal_text(&whole, false);
        assert!(text == "2 attempts in a row under 9.80 s, braking 40 m after the start or later, never below 72 km/h, at least 180 km/h at the end");
        assert!(goal_text(&whole, true).contains("never below 45 mph"));
        let standing = Standing { miss: Some(Miss::Braking), in_a_row: 0, of: 3, is_reached_now: false };
        assert!(standing_text(&standing) == "This attempt doesn't count, since you braked too early: 0 of 3 so far");
        // It goes on beyond the goal.
        assert!(standing_text(&Standing { miss: None, in_a_row: 5, ..standing }) == "This attempt counts: 3 of 3 so far");
    }

    #[test]
    fn an_attempt_is_judged_by_those_before_it() {
        // The first drive took 9 s, braked after 80 m, and had 72 and 144 km/h.
        let done = |number: u32, ticks: u64, braking: f64, lowest_speed: f64, last_speed: f64| {
            Outcome { mark: Mark { ticks, keys: Keys { braking: Braking::At(braking), lowest_speed, last_speed } }, ..outcome(number, End::Done, ticks) }
        };
        let goal = Goal { times: 3, time: None, lowest_speed: None, last_speed: Some(44.0), braking: None, then: coach::Then::Stay };
        let of = |outcomes: &[Outcome], miss: Option<Miss>| {
            let about = About { goal: Some((&goal, miss)), them: Them::Computer, corners: vec![String::from("A")], round: 0.0, is_mph: false };
            after(outcomes).verdict(&about)
        };
        let (one, two) = (done(1, 9_420, 60.0, 18.0, 40.0), done(2, 9_100, 82.0, 20.0, 40.5));
        assert_eq!(of(&[one], None).unwrap(), "0.42 s slower than the computer: braked 20 m earlier, 7 km/h slower in the corner");
        assert_eq!(of(&[one, two], None).unwrap(), "Fastest so far, by 0.32 s: braked 22 m later, 7 km/h faster in the corner than in attempt 1");
        // As in the owner's session: the slowest one came out the fastest.
        let three = done(3, 9_700, 39.0, 17.0, 43.6);
        assert_eq!(of(&[one, two, three], None).unwrap(), "Slowest so far, but the fastest at the end: braked 43 m earlier, 11 km/h slower in the corner than in attempt 2");
        assert_eq!(of(&[one, two, three], Some(Miss::LastSpeed)).unwrap(), "Slowest so far, but the fastest at the end: braked 43 m earlier than in attempt 2. Only 1.4 km/h short of the goal at the end");
        assert_eq!(of(&[one, two, done(3, 9_105, 82.0, 20.0, 40.0)], Some(Miss::Undone)).unwrap(), "As quick as attempt 2");
        let off = Outcome { end: End::Failed(Reason::OffTrack), ..done(3, 3_000, 100.0, 20.0, 40.0) };
        assert_eq!(of(&[one, two, off], Some(Miss::Undone)).unwrap(), "Off the track: braked 18 m later than in attempt 2");
        assert!(of(&[one, outcome(2, End::Restarted, 10)], None).is_none() && of(&[], None).is_none());
        // Without a first drive to go by, and from a start of its own.
        let about = About { goal: None, them: Them::FirstDrive, corners: Vec::new(), round: 0.0, is_mph: true };
        let mut diary = Diary::new();
        diary.hear(&PracticeNote::Attempt(two));
        assert_eq!(diary.verdict(&about).unwrap(), "That is the time to beat");
        let mut diary = after(&[two]);
        diary.hear(&PracticeNote::Made(outcome(0, End::Done, 9_000), Beginning { lesson: 2, start: Start::NONE, is_variant: true }));
        diary.hear(&PracticeNote::Attempt(Outcome { against: Some(two.mark), ..one }));
        assert_eq!(diary.verdict(&about).unwrap(), "0.32 s slower than the first drive: braked 22 m earlier, 4 mph slower at the slowest point");
        let names = |list: &[&str]| names_text(&list.iter().map(|name| String::from(*name)).collect::<Vec<String>>());
        assert!(names(&[]).is_none() && names(&["A", "B"]).unwrap() == "A, then B" && names(&["A", "B", "C"]).unwrap() == "A to C");
    }
}
