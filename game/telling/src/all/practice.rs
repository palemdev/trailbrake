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
        Diary { attempts: Vec::new(), first: None, sum: Sum::NONE }
    }

    pub fn hear(&mut self, note: &PracticeNote) {
        match note {
            PracticeNote::Made(_, now) if now.is_variant => {}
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

    /// For the display.
    /// `goal` says how far the goal is.
    pub fn view(&self, now: &ExerciseNow, gap: Option<f64>, has_list: bool, goal: Option<String>) -> Practice {
        Practice {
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
            goal,
            attempts: if has_list { self.attempts().take(MOST_ATTEMPTS).collect() } else { Vec::new() },
        }
    }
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

fn reason_text(reason: Reason) -> &'static str {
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

/// For the display, after an attempt.
pub fn standing_line(standing: &Standing) -> String {
    let missed = match standing.miss {
        // The display says why it isn't done.
        None | Some(Miss::Undone) => "",
        Some(Miss::Braking) => "BRAKED TOO EARLY, ",
        Some(Miss::LowestSpeed) => "TOO SLOW IN BETWEEN, ",
        Some(Miss::LastSpeed) => "TOO SLOW AT THE END, ",
        Some(Miss::Time) => "OVER THE TIME, ",
    };
    format!("{missed}GOAL {} OF {}", standing.in_a_row.min(standing.of), standing.of)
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
        let view = diary.view(&now, None, true, None);
        assert!(view.attempts.len() == MOST_ATTEMPTS && view.attempts[0] == view.last && view.stage == PracticeStage::Over);
        now.stage = Stage::LeadIn { left: 900 };
        let view = diary.view(&now, None, false, None);
        assert!(view.attempts.is_empty() && view.stage == PracticeStage::LeadIn { left: 900, of: 2_500 });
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
        assert!(standing_line(&standing) == "BRAKED TOO EARLY, GOAL 0 OF 3");
        // It goes on beyond the goal.
        assert!(standing_line(&Standing { miss: None, in_a_row: 5, ..standing }) == "GOAL 3 OF 3");
    }
}
