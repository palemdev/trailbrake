//! A look back at each attempt while the car stands: against the first drive from the same start, and where the time went.
//! The game opens it as the next lead-in begins, so nothing goes on before the player wants it.

use coach::{Goal, Standing, Within};
use exercise::{Braking, End, Outcome, Stage};
use laps::Stretch;
use session::PracticeNow;
use tb_types::DT;
use telling::notice::SHORT;
use telling::practice::{self, Them};

use super::{Coming, Host, Trainer};

/// What is left of the piece after its last corner is a part of its own from this length on, in m.
const TAIL: f64 = 15.0;
/// A shorter part has too few places to say anything of its speed, in m.
const LEAST_PART: f64 = 5.0;
/// Less than this isn't worth a word, in ticks.
const LITTLE: f64 = 30.0;
/// The page shows hundredths of a second, in ticks.
const LEAST_SHOWN: f64 = 10.0;

/// From the end of the corner before it to its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    /// In m after the start.
    pub to: f64,
    /// Of the attempt and of the first drive. `None` if one of them didn't get to the end of the piece.
    pub drives: Option<(Stretch, Stretch)>,
}

impl Part {
    /// In ticks, below 0 if they were won.
    pub fn lost(&self) -> Option<f64> {
        self.drives.map(|(own, first)| own.ticks - first.ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Goal,
    /// Each one has a review, but for those that the player began anew.
    Attempt,
    Asked,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Review {
    pub attempt: Outcome,
    /// The first drive from its start.
    pub first: Outcome,
    /// Whose that was.
    pub them: Them,
    pub why: Why,
    pub parts: Vec<Part>,
    /// Where the piece begins and how long it is, in m along the track.
    pub start: f64,
    pub length: f64,
    /// The next exercise of a set may have begun behind the page, with another one.
    pub goal: Option<Goal>,
    /// How far that was after it.
    pub standing: Option<Standing>,
    /// Against the attempts before it, unless `sentence` says all of that.
    pub verdict: Option<String>,
    /// What follows the goal that this attempt has reached.
    pub outlook: Option<&'static str>,
    /// What the player's agent has said of it, or since the review before it.
    pub words: Option<String>,
    /// Whether an exercise of the agent's was reviewed.
    pub is_agents: bool,
}

#[derive(Default)]
pub(super) struct Reviewer {
    /// The first drive from the present start.
    pub(super) first: Option<Outcome>,
    /// The player has asked for one while they drove.
    is_wanted: bool,
    /// Of the last attempt. It waits for the next lead-in if it is due.
    pub(super) review: Option<Review>,
    pub(super) is_due: bool,
    /// Another start has begun since it was made, with attempts of its own.
    is_past: bool,
    /// And that is one of another exercise.
    pub(super) is_other: bool,
    /// Whose the first drive is.
    pub(super) them: Option<Them>,
}

/// The parts of a piece: one for each corner with the way to it, and what is left behind the last one.
pub(super) fn parts_of(corners: &[Within], length: f64) -> Vec<Part> {
    let part = |name: String, to: f64| Part { name, to, drives: None };
    let mut parts = Vec::new();
    let mut from = 0.0;
    for (i, corner) in corners.iter().enumerate() {
        let is_last = i + 1 == corners.len();
        let to = if is_last && corner.to > length - TAIL { length } else { corner.to.min(length) };
        // Two corners may share a piece of the road.
        if to >= from + LEAST_PART {
            parts.push(part(corner.name.clone(), to));
            from = to;
        }
    }
    if let Some(last) = parts.last_mut().filter(|_| length < from + LEAST_PART) {
        last.to = length;
    } else if from < length {
        parts.push(part(corners.last().map_or(String::from("The piece"), |corner| format!("After {}", corner.name)), length));
    }
    parts
}

/// The page begins with the reason of an attempt that failed, so it isn't said again.
fn beyond_the_reason(verdict: String, end: End) -> Option<String> {
    let End::Failed(reason) = end else { return Some(verdict) };
    let rest = verdict.strip_prefix(practice::reason_text(reason))?.strip_prefix(": ")?;
    let mut letters = rest.chars();
    letters.next().map(|first| format!("{}{}", first.to_uppercase(), letters.as_str()))
}

impl Reviewer {
    /// Attempts from here on have this first drive.
    pub(super) fn begin(&mut self, first: &Outcome, is_variant: bool) {
        self.first = Some(*first);
        if !is_variant {
            (self.is_wanted, self.is_past) = (false, true);
        }
    }

    pub(super) fn end(&mut self) {
        *self = Reviewer::default();
    }
}

impl Trainer {
    /// Whose the first drive from the present start was.
    pub fn them(&self) -> Them {
        self.reviewer.them.unwrap_or(Them::FirstDrive)
    }

    /// After an attempt, whose standing is known already.
    pub(super) fn look_back(&mut self, host: &mut impl Host, attempt: &Outcome) {
        let (PracticeNow::On(now), Some(first)) = (&self.now, self.reviewer.first) else { return };
        if attempt.end == End::Restarted {
            // Perhaps to get to the one of the attempt before it sooner.
            if std::mem::take(&mut self.reviewer.is_wanted) {
                self.reviewer.is_due = self.reviewer.review.is_some();
            }
            return;
        }
        let (start, length) = (now.start.place.distance, now.length);
        let corners = host.corners(start, length);
        let mut parts = parts_of(&corners, length);
        if attempt.end == End::Done && first.end == End::Done {
            let borders: Vec<f64> = std::iter::once(0.0).chain(parts.iter().map(|part| part.to)).collect();
            if let Some((own, first)) = host.stretches(attempt.number, &borders) {
                for (part, drives) in parts.iter_mut().zip(own.into_iter().zip(first)) {
                    part.drives = Some(drives);
                }
            }
        }
        let is_agents = self.agent.present().is_some();
        let is_wanted = std::mem::take(&mut self.reviewer.is_wanted);
        let is_reached = self.standing.is_some_and(|standing| standing.is_reached_now);
        let why = if is_reached { Why::Goal } else if is_wanted { Why::Asked } else { Why::Attempt };
        let them = self.them();
        let names = corners.into_iter().map(|corner| corner.name).collect();
        let verdict = host.verdict(self.goal(), them, names).and_then(|text| beyond_the_reason(text, attempt.end));
        let goal = self.goal().map(|(goal, _)| *goal);
        let review = Review { attempt: *attempt, first, them, why, parts, start, length, goal, standing: self.standing, verdict, outlook: self.outlook.take(), words: self.agent.words.take().map(|(_, words)| words), is_agents };
        self.reviewer.review = Some(review);
        (self.reviewer.is_due, self.reviewer.is_past, self.reviewer.is_other) = (true, false, false);
        self.last_page = self.newest_page();
        host.log(&format!("Exercise: review of attempt {}{}", attempt.number, if is_wanted { ", asked for" } else { "" }));
        self.agent.review(attempt.number);
    }

    /// The player's button while they drive. It opens as soon as the car drives by itself again.
    pub fn ask_for_review(&mut self, host: &mut impl Host) {
        if !matches!(self.now, PracticeNow::On(_)) {
            return;
        }
        if self.is_driving() {
            self.reviewer.is_wanted = true;
            return host.show(String::from("The review comes after this attempt"), SHORT);
        }
        if self.reviewer.review.is_some() {
            self.reviewer.is_due = true;
        } else {
            host.show(String::from("There is no attempt to look back at yet"), SHORT);
        }
    }

    /// Whether the pause can open one.
    pub fn has_review(&self) -> bool {
        self.reviewer.review.is_some()
    }

    /// By the pause.
    pub fn open_review(&mut self) {
        self.reviewer.is_due = false;
    }

    /// Whether one is to open now. It says so once.
    pub fn takes_review(&mut self) -> bool {
        let is_leading_in = matches!(&self.now, PracticeNow::On(now) if matches!(now.stage, Stage::LeadIn { .. }));
        is_leading_in && std::mem::take(&mut self.reviewer.is_due)
    }

    /// Whether the player has the car. A pause then goes on from there, and in every other stage a new lead-in follows it.
    pub fn is_driving(&self) -> bool {
        matches!(&self.now, PracticeNow::On(now) if matches!(now.stage, Stage::Driving { .. }))
    }

    /// Whether what waits begins as the player goes on from a review, which is open or about to be.
    pub(super) fn waits_in_review(&self, host: &impl Host) -> bool {
        !self.is_driving() && (host.is_reviewing() || self.reviewer.is_due)
    }

    /// Whether another exercise has begun since, which has its own attempts.
    pub fn is_review_past(&self) -> bool {
        self.reviewer.is_past
    }

    /// What the player gets as they go on.
    pub fn follows(&self) -> &'static str {
        let is_other = |coming: &Coming| matches!(coming, Coming::Step { step, .. } if step.at != self.present.step.at);
        if self.is_driving() {
            "Go on with this attempt"
        } else if self.is_replaced() {
            "Go to your coach's new exercise"
        } else if self.reviewer.is_other || self.coming.iter().any(|(_, coming)| is_other(coming)) {
            "Next exercise"
        } else {
            "Next attempt"
        }
    }

    pub fn review(&self) -> Option<&Review> {
        self.reviewer.review.as_ref()
    }
}

impl Review {
    /// What the player reads first: where the time went, and what was different there.
    pub fn sentence(&self, is_mph: bool) -> String {
        let them = self.them.name();
        let end = self.attempt.end;
        if let End::Failed(reason) = end {
            return format!("{}. You didn't get to the end, so there is no time to compare. Begin a little slower, and add speed once it works.", practice::reason_text(reason));
        }
        if self.parts.iter().all(|part| part.drives.is_none()) {
            return String::from("There is no first drive to compare it with.");
        }
        let speed = |speed: f64| practice::speed_text(speed, is_mph);
        let mut lost: Vec<(&Part, f64)> = self.parts.iter().filter_map(|part| Some((part, part.lost()?))).collect();
        lost.sort_by(|one, other| other.1.total_cmp(&one.1));
        let Some(&(worst, most)) = lost.first() else { return String::new() };
        if most < LITTLE {
            return if most < 0.5 * LEAST_SHOWN { format!("You are nowhere slower than {them}.") } else { format!("You lost hardly any time to {them}.") };
        }
        let is_one = self.parts.len() == 1;
        let at = if is_one { String::new() } else { format!(" at {}", worst.name) };
        let at = if worst.name.starts_with("After ") { format!(" {}", worst.name.replacen("After", "after", 1)) } else { at };
        let mut text = format!("Most time went{at}: {:.2} s.", most * DT);
        let Some((own, first)) = worst.drives else { return text };
        let braking = practice::braked_later(&self.attempt.mark, &self.first.mark);
        // Only the first braking in the piece is measured, and that may be for a later corner.
        let braked_for = |outcome: &Outcome| {
            let place = match outcome.mark.keys.braking {
                Braking::Never => return None,
                Braking::FromTheStart => 0.0,
                Braking::At(place) => place,
            };
            self.parts.iter().find(|part| place <= part.to)
        };
        let is_for_it = braked_for(&self.attempt) == Some(worst) && braked_for(&self.first) == Some(worst);
        let is_slower = practice::is_other_speed(first.slowest, own.slowest, is_mph);
        let is_faster = practice::is_other_speed(own.slowest, first.slowest, is_mph);
        text.push_str(&match braking.filter(|_| is_for_it) {
            Some(metres) if metres < 0.0 && is_slower => format!(
                " You braked {:.0} m earlier than {them} and were down to {}, not {}. Brake a little later, or let go of the brake sooner.",
                -metres, speed(own.slowest), speed(first.slowest)
            ),
            Some(metres) if metres < 0.0 => format!(" You braked {:.0} m earlier than {them}. Try to brake a little later.", -metres),
            Some(metres) if is_slower => format!(
                " You braked {metres:.0} m later than {them}, but had to slow down to {}, not {}. Brake earlier, and carry more speed through.",
                speed(own.slowest), speed(first.slowest)
            ),
            Some(metres) => format!(" You braked {metres:.0} m later than {them}. Try to brake earlier, so that the throttle can come sooner."),
            None if is_slower => format!(" You were down to {}, and {them} to {}.", speed(own.slowest), speed(first.slowest)),
            None if is_faster => format!(" You went through at {}, and {them} at {}. A slower way in may give a quicker way out.", speed(own.slowest), speed(first.slowest)),
            None => String::from(" The speeds are alike there, so look at your line and at how soon the throttle comes."),
        });
        text
    }

    /// Where a drive began to brake, as a share of the piece.
    pub fn braked_at(&self, outcome: &Outcome) -> Option<f64> {
        match outcome.mark.keys.braking {
            Braking::At(metres) if self.length > 0.0 => Some(metres / self.length),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use exercise::{Keys, Mark, Reason};

    fn corner(name: &str, from: f64, to: f64) -> Within {
        Within { name: String::from(name), from, to }
    }

    fn outcome(number: u32, end: End, ticks: u64, braking: f64) -> Outcome {
        Outcome { number, end, mark: Mark { ticks, keys: Keys { braking: Braking::At(braking), lowest_speed: 20.0, last_speed: 40.0 } }, against: None, is_best: false }
    }

    #[test]
    fn a_reason_is_said_once() {
        let of = |text: &str| beyond_the_reason(String::from(text), End::Failed(Reason::OffTrack));
        assert!(of("Off the track").is_none() && of("Off the track: braked 18 m later").as_deref() == Some("Braked 18 m later"));
        assert!(beyond_the_reason(String::from("Fastest so far"), End::Done).is_some());
    }

    #[test]
    fn a_piece_falls_into_its_corners() {
        let names = |corners: &[Within], length: f64| parts_of(corners, length).into_iter().map(|part| (part.name, part.to)).collect::<Vec<(String, f64)>>();
        let of = |list: &[(&str, f64)]| list.iter().map(|(name, to)| (String::from(*name), *to)).collect::<Vec<(String, f64)>>();
        let two = [corner("A", 40.0, 100.0), corner("B", 90.0, 200.0)];
        assert!(names(&two, 300.0) == of(&[("A", 100.0), ("B", 200.0), ("After B", 300.0)]));
        // It ends in the last one, or right behind it.
        assert!(names(&two, 150.0) == of(&[("A", 100.0), ("B", 150.0)]) && names(&two, 210.0) == of(&[("A", 100.0), ("B", 210.0)]));
        assert!(names(&[], 300.0) == of(&[("The piece", 300.0)]));
        // One with hardly anything of its own counts to its neighbour.
        assert!(names(&[corner("A", 0.0, 298.0), corner("B", 200.0, 301.0)], 300.0) == of(&[("A", 300.0)]));
        // One that ends inside the other adds nothing.
        assert!(names(&[corner("A", 0.0, 100.0), corner("B", 20.0, 90.0)], 300.0) == of(&[("A", 100.0), ("After B", 300.0)]));
    }

    fn review(attempt: Outcome, first: Outcome, drives: [[(f64, f64); 2]; 2]) -> Review {
        let mut parts = parts_of(&[corner("A", 40.0, 100.0)], 300.0);
        for (part, [own, first]) in parts.iter_mut().zip(drives) {
            let of = |(ticks, slowest): (f64, f64)| Stretch { ticks, slowest };
            part.drives = Some((of(own), of(first)));
        }
        Review { attempt, first, them: Them::Computer, why: Why::Asked, parts, start: 0.0, length: 300.0, goal: None, standing: None, verdict: None, outlook: None, words: None, is_agents: false }
    }

    #[test]
    fn the_sentence_goes_by_the_place_that_cost_most() {
        let same = [(5000.0, 40.0); 2];
        let first = outcome(0, End::Done, 10_000, 50.0);
        let of = |braking: f64, parts: [[(f64, f64); 2]; 2]| review(outcome(3, End::Done, 10_200, braking), first, parts).sentence(false);
        let slow = [(5200.0, 25.0), (5000.0, 30.0)];
        assert_eq!(
            of(30.0, [slow, same]),
            "Most time went at A: 0.20 s. You braked 20 m earlier than the computer and were down to 90 km/h, not 108 km/h. Brake a little later, or let go of the brake sooner."
        );
        // With the brake on from the start.
        let mut early = review(outcome(3, End::Done, 10_200, 0.0), first, [slow, same]);
        early.attempt.mark.keys.braking = Braking::FromTheStart;
        assert!(early.sentence(false).contains("braked 50 m earlier"));
        assert!(of(70.0, [slow, same]).contains("braked 20 m later than the computer, but had to slow down to 90 km/h"));
        // A few metres are no other place.
        assert!(of(52.0, [slow, same]).ends_with("You were down to 90 km/h, and the computer to 108 km/h."));
        // The braking was before the first corner, and so is no reason further on.
        let late = of(30.0, [same, [(5300.0, 40.0), (5000.0, 40.0)]]);
        assert!(late.starts_with("Most time went after A: 0.30 s. The speeds are alike"), "{late}");
        let mut later = review(outcome(3, End::Done, 10_300, 130.0), outcome(0, End::Done, 10_000, 150.0), [same, [(5300.0, 20.0), (5000.0, 30.0)]]);
        assert!(later.sentence(false).contains("after A: 0.30 s. You braked 20 m earlier"));
        later.parts[0].drives = later.parts[1].drives.map(|(own, first)| (Stretch { ticks: 5400.0, ..own }, first));
        assert!(later.sentence(false).ends_with("at A: 0.40 s. You were down to 72 km/h, and the computer to 108 km/h."));
        assert_eq!(of(30.0, [same, same]), "You are nowhere slower than the computer.");
        // The table beside it has 0.01 s then.
        assert_eq!(of(30.0, [[(5010.0, 40.0), (5000.0, 40.0)], same]), "You lost hardly any time to the computer.");
        let failed = review(outcome(3, End::Failed(Reason::OffTrack), 100, 30.0), first, [same, same]);
        assert!(failed.sentence(false).starts_with("Off the track. You didn't get to the end"));
    }
}
