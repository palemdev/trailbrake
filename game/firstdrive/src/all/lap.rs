//! The first lap: how far the car has come round, and which hint helps there. Nothing puts the car back, whatever happens.

use super::{Controls, LAP_START};

/// In m. Whoever comes back so far drives the wrong way.
const WRONG_WAY: f64 = 25.0;
/// In m. Whoever comes forward so far has turned round again.
const RIGHT_WAY: f64 = 5.0;
/// In m in one frame. No car is so fast, so something has put it there.
const JUMP: f64 = 8.0;
/// In m/s, and so long in s, is standing still.
const STILL: f64 = 1.5;
const STUCK_AFTER: f64 = 3.0;

/// The car in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
    /// Along the track in m.
    pub place: f64,
    /// In m/s.
    pub speed: f64,
    pub is_off: bool,
    pub brake: f64,
    /// Since some moment, in s. It stands still while the game does.
    pub time: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lap {
    /// Once round, in m.
    length: f64,
    /// When the car set off, and the last frame.
    began: Option<f64>,
    last: Option<Road>,
    /// In m since the start, and the most so far.
    progress: f64,
    furthest: f64,
    /// So many m the car has come back since it last drove the right way, and so many forward since then.
    back: f64,
    forward: f64,
    still_since: Option<f64>,
    /// Where the player last braked, as a progress.
    braked: f64,
}

impl Lap {
    pub fn new(length: f64) -> Lap {
        Lap { length, began: None, last: None, progress: 0.0, furthest: 0.0, back: 0.0, forward: 0.0, still_since: None, braked: f64::NEG_INFINITY }
    }

    /// Once per frame. True once the car is round.
    pub fn see(&mut self, now: Road) -> bool {
        let before = self.last.map_or(LAP_START, |last| last.place);
        let step = now.place - before;
        // The short way round, so that the line is nothing special.
        let step = step - self.length * (step / self.length).round();
        self.progress += step;
        if step < 0.0 {
            (self.back, self.forward) = (self.back - step, 0.0);
        } else {
            self.forward += step;
        }
        if step.abs() > JUMP || self.forward > RIGHT_WAY {
            self.back = 0.0;
        }
        self.furthest = self.furthest.max(self.progress);
        if now.speed >= STILL {
            self.began = self.began.or(Some(now.time));
        }
        self.still_since = if now.speed < STILL { self.still_since.or(Some(now.time)) } else { None };
        if now.brake > 0.1 {
            self.braked = self.progress;
        }
        self.last = Some(now);
        self.progress >= self.length - LAP_START
    }

    /// In s.
    pub fn time(&self) -> f64 {
        self.last.zip(self.began).map_or(0.0, |(last, began)| last.time - began)
    }

    /// A title and a text, if there is something to say here. What has gone wrong comes first.
    pub(super) fn hint(&self, controls: &Controls) -> Option<(&'static str, String)> {
        let last = self.last?;
        if self.began.is_none() {
            return Some(("Press the throttle to set off", controls.throttle.clone()));
        }
        if self.still_since.is_some_and(|since| last.time - since >= STUCK_AFTER) {
            return Some(if last.is_off || self.furthest > 200.0 {
                ("Stuck? This puts you back on the road", controls.recover.clone())
            } else {
                ("Throttle", controls.throttle.clone())
            });
        }
        if self.back > WRONG_WAY && last.speed > STILL {
            return Some(("Turn round, the lap goes the other way", String::new()));
        }
        if last.is_off {
            return Some(("Off the road? Just drive back on, slowly", String::new()));
        }
        // From here to there along the track. One that is about the brake goes once the player has braked there.
        let hints = [
            (0.0, 160.0, false, "Throttle", &controls.throttle),
            (190.0, 440.0, false, "Follow the line", &controls.steer),
            (540.0, 740.0, true, "Orange means: brake now", &controls.brake),
            (830.0, 960.0, false, "Throttle again as the road opens", &controls.throttle),
            (1180.0, 1330.0, false, "The red and white kerbs are yours too", &NOTHING),
            (1890.0, 2080.0, true, "The slowest corner is next: brake", &controls.brake),
            (2230.0, 2380.0, false, "Halfway round", &NOTHING),
            (4260.0, f64::INFINITY, false, "There is the finish", &NOTHING),
        ];
        let place = LAP_START + self.progress;
        let (from, .., title, text) = hints.into_iter().find(|(from, to, is_brake, ..)| {
            (*from..*to).contains(&place) && !(*is_brake && self.braked + LAP_START >= *from)
        })?;
        debug_assert!(from <= place);
        Some((title, text.clone()))
    }
}

static NOTHING: String = String::new();
