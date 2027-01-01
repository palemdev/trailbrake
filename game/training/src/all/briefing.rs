//! What an exercise of the coach's is about, for the player to read before its first attempt while the car waits at its start.

use coach::{Goal, Kept};
use exercise::{Outcome, Stage};
use session::PracticeNow;
use telling::practice::Them;

use super::review::parts_of;
use super::{Host, Part, Trainer};

#[derive(Clone, Debug, PartialEq)]
pub struct Briefing {
    pub title: String,
    pub note: Option<String>,
    pub goal: Option<Goal>,
    /// Which one of the set it is, from 1, and how many there are.
    pub place: (usize, usize),
    /// Of the piece, without any drive.
    pub parts: Vec<Part>,
    /// Where the piece begins and how long it is, in m along the track.
    pub start: f64,
    pub length: f64,
    /// The first drive through it, and whose that was.
    pub first: Option<Outcome>,
    pub them: Them,
    /// What the coach has said with it.
    pub words: Option<String>,
    /// Whether the coach's newest page may explain it. Else it was about what came before.
    pub has_page: bool,
}

impl Trainer {
    pub(super) fn newest_page(&self) -> u32 {
        self.agent.newest_page()
    }

    /// The one that is to open now, once. A review comes first. The car is in the lead-in, which begins again as the page closes.
    pub fn take_briefing(&mut self, host: &mut impl Host) -> Option<Briefing> {
        let PracticeNow::On(now) = &self.now else { return None };
        // The reading may still be about the exercise before it.
        let is_there = matches!(now.stage, Stage::LeadIn { .. }) && self.untold == Some(now.lesson);
        if !is_there || self.reviewer.is_due {
            return None;
        }
        self.untold = None;
        let words = self.agent.words.take().map(|(_, words)| words);
        let (course, exercise) = (self.agent.present()?, self.agent.exercise()?);
        let newest = self.shelf().and_then(|shelf| shelf.pages().next());
        // One that came after an attempt and was read is about that attempt, unless it came after the plan that begins now.
        let is_later = |kept: &Kept| kept.number > self.last_page && !(kept.is_read && self.has_review());
        let is_first = course.now().at == 0;
        let has_page = newest.is_some_and(|kept| is_later(kept) || is_first && kept.number > self.agent.page_before);
        let (start, length) = (now.start.place.distance, now.length);
        host.log(&format!("Exercise: what to do in {} of {}", course.now().at + 1, course.length()));
        Some(Briefing {
            title: exercise.title.clone(),
            note: exercise.note.clone(),
            goal: exercise.goal,
            place: (course.now().at + 1, course.length()),
            parts: parts_of(&host.corners(start, length), length),
            start,
            length,
            first: self.reviewer.first,
            them: self.them(),
            words,
            has_page,
        })
    }

    /// The player has read it and starts. What it says stays in front of them on the way to the start.
    pub fn close_briefing(&mut self, host: &mut impl Host) {
        self.introduce(host);
    }
}
