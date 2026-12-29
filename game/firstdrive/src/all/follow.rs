//! Which start drives now, by what the session says. Its notes can be ahead of what it says of the present, and in a headset
//! by more than a frame, so "no exercise is on" is the end only if this very one was seen before.

use super::Wanted;

#[derive(Clone, Debug, Default)]
pub struct Follow {
    /// The starts that the session was given, whose numbers are their places from 1 on.
    given: Vec<Wanted>,
    /// The number of the one that drives now, 0 for none.
    present: u32,
    is_seen: bool,
    /// The last one that was given doesn't count.
    has_left: bool,
    /// In the present attempt.
    has_braked: bool,
}

/// What the session says of an exercise that is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub number: u32,
    /// The driver has the car, before the end of the attempt.
    pub is_driving: bool,
    pub brake: f64,
}

impl Follow {
    /// Its number.
    pub fn give(&mut self, wanted: Wanted) -> u32 {
        self.given.push(wanted);
        self.has_left = false;
        self.given.len() as u32
    }

    /// The last one that the session was given.
    pub fn last(&self) -> Option<Wanted> {
        self.given.last().copied().filter(|_| !self.has_left)
    }

    /// The session has begun with the one of this number.
    pub fn made(&mut self, number: u32) {
        self.present = number;
        self.is_seen = false;
    }

    /// No start drives any more, or none that matters, and the next one is to be given even if it's the same.
    pub fn leave(&mut self) {
        *self = Follow { given: std::mem::take(&mut self.given), has_left: true, ..Follow::default() };
    }

    pub fn present(&self) -> Option<Wanted> {
        self.given.get((self.present as usize).checked_sub(1)?).copied()
    }

    pub fn has_braked(&self) -> bool {
        self.has_braked
    }

    /// Once per frame, after the notes, with nothing if no exercise is on. False once the present one has ended.
    pub fn see(&mut self, now: Option<Seen>) -> bool {
        let Some(now) = now else { return !self.is_seen };
        self.is_seen = self.is_seen || self.present != 0 && now.number == self.present;
        self.has_braked = now.is_driving && (self.has_braked || now.brake > 0.1);
        true
    }
}
