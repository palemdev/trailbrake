//! What is in front of the world while a track is loading: darkness, and the track's outline, whose line shows how far
//! things are. Between two loadings, the outline is on a card at the lower right.
//!
//! It knows no clock and no window. Whoever draws a frame says how long the last one took, and gets rectangles.

mod drawing;
#[cfg(test)]
mod tests;

pub use drawing::DARK;

use canvas::{Map, Sheet};
use math::{clamp_finite, Vec3};
use tb_types::{Quad, Texture};

/// The least time of the animation at the start of the game, in s.
const LEAST: f64 = 0.7;
/// How long the world takes to come out of the dark at the start of the game, and after another track, in s.
const FIRST_RISE: f64 = 0.35;
const RISE: f64 = 0.18;
/// How long it takes to get dark.
const FALL: f64 = 0.12;
/// Whoever waits longer than this in the dark, in s, sees the large outline.
const PATIENCE: f64 = 0.6;
/// How long the outline takes from the card to the large one.
const GROWTH: f64 = 0.25;
/// How much of the line comes in a second as long as the work is well ahead of it.
const PACE: f64 = 1.0 / LEAST;
/// The line may be ahead of the work by this share of what is left. So it slows down where the work stands still, and
/// doesn't stop dead.
const HEADROOM: f64 = 0.12;
/// It slows down so many seconds before it would be too far ahead, and its speed follows with this time constant.
const FORESIGHT: f64 = 0.25;
const INERTIA: f64 = 0.08;
/// Once all is done, it takes about this long to its end, in s, and has at least this speed.
const REST: f64 = 0.15;
const LEAST_SPEED: f64 = 1.0;

/// What one is told of a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub name: String,
    /// In m.
    pub length: f64,
    pub corners: Option<usize>,
    /// Points of the centreline, once round.
    pub outline: Vec<Vec3>,
}

/// A track on the card.
struct Shown {
    name: String,
    /// Its length and corners. Empty until its file is read.
    about: String,
    map: Option<Map>,
}

/// What the world is to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Dark,
    Clear,
}

pub struct Curtain {
    letters: Texture,
    sheet: Sheet,
    /// Without it, there are no fades and no least time.
    moves: bool,
    /// The game has only just begun, and shows no page yet.
    is_first: bool,
    /// Somebody has pressed something and wants no animation at the start.
    is_skipped: bool,
    /// Since the first image, in s.
    age: f64,
    /// 0 is the world as it is, and 1 is wholly dark.
    darkness: f64,
    /// How long it has been wholly dark, in s.
    dark_for: f64,
    /// 0 is the outline on the card, and 1 the large one.
    growth: f64,
    track: Option<Shown>,
    /// The player's best lap there, in words. Empty if there is none.
    best: String,
    /// How far the line is, from 0 to 1.
    line: f64,
    /// Of the line, in shares of it for each second.
    speed: f64,
    /// The page to show in the dark, as it was before.
    page: Vec<Quad>,
    has_card: bool,
    /// Where something of the page begins that stands apart from it, such as news at the upper right.
    apart: f64,
}

impl Curtain {
    /// In the dark, as at the start of the game. `letters` is the texture of `canvas::letters()`.
    pub fn new(letters: Texture, moves: bool) -> Curtain {
        Curtain {
            letters,
            sheet: Sheet::new(),
            moves,
            is_first: true,
            is_skipped: false,
            age: 0.0,
            darkness: 1.0,
            dark_for: 0.0,
            growth: 1.0,
            track: None,
            best: String::new(),
            line: 0.0,
            speed: 0.0,
            page: Vec::new(),
            has_card: false,
            apart: f64::INFINITY,
        }
    }

    /// The track that is there or on its way. If it is another one, the line begins anew.
    pub fn show(&mut self, name: &str, facts: Option<&Facts>) {
        let is_same = self.track.as_ref().is_some_and(|track| track.name == name);
        if !is_same {
            (self.line, self.speed) = (0.0, 0.0);
            self.best = String::new();
        } else if self.track.as_ref().is_some_and(|track| track.map.is_some()) {
            return;
        }
        // Thinner than the map on the display, since it is drawn larger too.
        let map = facts.and_then(|facts| Map::with_line(&facts.outline, drawing::THICKNESS));
        let about = facts.map_or(String::new(), drawing::about);
        self.track = Some(Shown { name: String::from(name), about, map });
    }

    /// A line for the card about the track that is there.
    pub fn tell_best(&mut self, best: String) {
        self.best = best;
    }

    /// Whether `show` can still say more of this one.
    pub fn wants_facts(&self, name: &str) -> bool {
        !self.track.as_ref().is_some_and(|track| track.name == name && track.map.is_some())
    }

    /// `seconds` is how long the last frame took, and `share` how much of the track is there, from 0 to 1.
    pub fn pass(&mut self, seconds: f64, goal: Goal, share: f64) {
        let seconds = if self.moves { seconds.max(0.0) } else { f64::INFINITY };
        self.age += seconds;
        self.lengthen(seconds, clamp_finite(share, 0.0, 1.0));
        match goal {
            Goal::Dark => {
                if self.darkness >= 1.0 {
                    self.dark_for += seconds;
                }
                self.darkness = towards(self.darkness, 1.0, seconds, FALL);
                if self.dark_for > PATIENCE || self.is_first {
                    self.growth = towards(self.growth, 1.0, seconds, GROWTH);
                }
            }
            Goal::Clear => {
                let rise = if self.is_first { FIRST_RISE } else { RISE };
                self.dark_for = 0.0;
                self.darkness = towards(self.darkness, 0.0, seconds, rise);
                self.growth = towards(self.growth, 0.0, seconds, rise.max(GROWTH));
                if self.darkness <= 0.0 && self.growth <= 0.0 {
                    self.is_first = false;
                    self.page = Vec::new();
                }
            }
        }
    }

    /// The work goes in steps, and stands still at times. The line has a pace of its own, which it only leaves slowly.
    fn lengthen(&mut self, seconds: f64, share: f64) {
        if !seconds.is_finite() {
            self.line = self.line.max(share);
            return;
        }
        let missing = 1.0 - self.line;
        let wanted = if share >= 1.0 {
            // At the start of the game, it arrives when the least time is over.
            let time = if self.is_first && !self.is_skipped { (LEAST - self.age).max(REST) } else { REST };
            (missing / time).max(LEAST_SPEED)
        } else {
            let room = share + HEADROOM * (1.0 - share) - self.line;
            (room / FORESIGHT).max(0.0).min(PACE)
        };
        self.speed += (wanted - self.speed) * (1.0 - (-seconds / INERTIA).exp());
        self.line = (self.line + self.speed * seconds).min(1.0);
    }

    /// Ends the animation at the start as soon as the track is there.
    pub fn skip(&mut self) {
        self.is_skipped = true;
    }

    /// Whether the world may come, once it is there.
    pub fn is_done(&self) -> bool {
        !self.moves || self.is_skipped || !self.is_first || self.line >= 1.0
    }

    pub fn is_dark(&self) -> bool {
        self.darkness >= 1.0
    }

    /// From where on, in pixels, the page's rectangles take no room from the outline and its card. `None` counts all of them.
    pub fn set_apart(&mut self, left: Option<f64>) {
        self.apart = left.unwrap_or(f64::INFINITY);
    }

    /// The page that stays while the track changes, with `has_card` if the card is beside it.
    pub fn keep(&mut self, page: &[Quad], has_card: bool) {
        self.page = page.to_vec();
        self.has_card = has_card;
    }
}

/// `seconds` further on a way that takes `time` from 0 to 1.
fn towards(from: f64, to: f64, seconds: f64, time: f64) -> f64 {
    let step = seconds / time;
    if from < to { (from + step).min(to) } else { (from - step).max(to) }
}
