//! What moves for a moment after a press: the mark of the focus, knobs, and a page that comes.
//!
//! Only the drawing moves. What a press does, and what the pointer hits, goes by where things come to rest.

use super::page::Id;
use canvas::Area;
use math::{clamp_finite, divide_or};

/// Seconds until the mark of the focus, a knob or the line below the tabs is there.
const GLIDE: f64 = 0.08;
/// Seconds from one time that something glows the most to the next.
const BREATH: f64 = 2.4;
/// Until a page and the darkness behind it are.
const ENTRANCE: f64 = 0.12;
/// Two panels begin in the same corner if that is no further apart than this share of their height. A page that is too long for
/// the window is smaller, and so is what is around it.
const NEAR: f64 = 0.1;
/// How far from the side a page comes, in units of the design.
const WAY: f64 = 12.0;

/// How another page comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    /// No page was there before, so all of it fades in.
    First,
    /// From one that stays below it.
    Deeper,
    /// The one below, which was there before.
    Back,
}

/// A number on its way to where it rests.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: f64,
    to: f64,
    age: f64,
}

impl Glide {
    fn at_rest(at: f64) -> Glide {
        Glide { from: at, to: at, age: GLIDE }
    }

    fn now(&self, whole: f64) -> f64 {
        self.to + (self.from - self.to) * (1.0 - share(self.age, whole))
    }

    fn turn_to(&mut self, to: f64, whole: f64, age: f64) {
        if to != self.to {
            *self = Glide { from: self.now(whole), to, age };
        }
    }
}

/// From 0 to 1, fast at first.
fn share(age: f64, whole: f64) -> f64 {
    let left = 1.0 - clamp_finite(divide_or(age, whole, 1.0), 0.0, 1.0);
    1.0 - left * left * left
}

/// The mark of the focus. It keeps its distance from a row that scrolls.
#[derive(Clone, Copy, Debug)]
struct Mark {
    id: Id,
    /// How far it is from the row's top, and how much higher than the row, at the beginning.
    off: (f64, f64),
    age: f64,
    /// Where the row was in the last picture.
    top: f64,
    height: f64,
}

impl Mark {
    fn left(&self) -> (f64, f64) {
        let left = 1.0 - share(self.age, GLIDE);
        (left * self.off.0, left * self.off.1)
    }
}

pub(super) struct Motion {
    is_on: bool,
    /// Seconds since the last picture, and those between it and the one before. What begins to move in a picture has moved
    /// for so long, or each press would show a picture late.
    passed: f64,
    frame: f64,
    entrance: Option<(Entrance, f64)>,
    darkness: Glide,
    tab: Option<Glide>,
    mark: Option<Mark>,
    knobs: Vec<(Id, Glide)>,
    /// The panel of the last picture, and the one that this page grows or shrinks from.
    panel: Option<Area>,
    before: Option<Area>,
}

impl Motion {
    pub(super) fn none() -> Motion {
        Motion {
            is_on: false,
            passed: 0.0,
            frame: 0.0,
            entrance: None,
            darkness: Glide::at_rest(0.0),
            tab: None,
            mark: None,
            knobs: Vec::new(),
            panel: None,
            before: None,
        }
    }

    pub(super) fn begin(&mut self) {
        self.is_on = true;
    }

    pub(super) fn pass(&mut self, seconds: f64) {
        self.passed += seconds;
    }

    /// How strongly something glows that is to be noticed, from 0 to 1, so many seconds after the page came.
    pub(super) fn breath(&self, age: f64) -> f64 {
        if !self.is_on {
            return 1.0;
        }
        let turns = age / BREATH;
        let way = 1.0 - (2.0 * (turns - turns.floor()) - 1.0).abs();
        0.35 + 0.65 * way * way * (3.0 - 2.0 * way)
    }

    pub(super) fn enter(&mut self, entrance: Entrance) {
        if entrance == Entrance::First {
            self.darkness = Glide::at_rest(0.0);
            self.panel = None;
        }
        self.entrance = Some((entrance, 0.0));
        self.before = self.panel;
        self.passed = 0.0;
        self.tab = None;
        self.forget_items();
    }

    /// The items are others, and may have the same numbers.
    fn forget_items(&mut self) {
        self.mark = None;
        self.knobs.clear();
    }

    /// Once for each picture, before anything else.
    pub(super) fn step(&mut self) {
        let passed = if self.is_on { std::mem::take(&mut self.passed) } else { f64::MAX };
        self.frame = passed;
        if let Some((_, age)) = &mut self.entrance {
            *age += passed;
            if *age >= ENTRANCE {
                self.entrance = None;
                self.before = None;
            }
        }
        self.darkness.age += passed;
        if let Some(tab) = &mut self.tab {
            tab.age += passed;
        }
        if let Some(mark) = &mut self.mark {
            mark.age += passed;
        }
        for (_, knob) in &mut self.knobs {
            knob.age += passed;
        }
    }

    pub(super) fn darkness(&mut self, to: f64) -> f64 {
        if !self.is_on {
            return to;
        }
        self.darkness.turn_to(to, ENTRANCE, self.frame);
        self.darkness.now(ENTRANCE)
    }

    /// How much of what is on the page is there, and how far it is from its place to the right.
    pub(super) fn entrance(&self) -> (f64, f64) {
        let Some((entrance, age)) = self.entrance.filter(|_| self.is_on) else { return (1.0, 0.0) };
        let there = share(age, ENTRANCE);
        let way = if entrance == Entrance::Back { -WAY } else { WAY };
        (there, way * (1.0 - there))
    }

    /// The panel now, and whether it is as solid as at rest. One that follows another in the same corner stays, or the world
    /// would flash through between two pages.
    pub(super) fn panel(&mut self, rest: Area) -> (Area, bool) {
        self.panel = Some(rest);
        let (Some((_, age)), true) = (self.entrance, self.is_on) else { return (rest, true) };
        let is_near = |from: &Area| (from.x - rest.x).abs().max((from.y - rest.y).abs()) <= NEAR * rest.h;
        let Some(before) = self.before.filter(is_near) else { return (rest, false) };
        let there = share(age, ENTRANCE);
        let between = |from: f64, to: f64| (from + (to - from) * there).round();
        let (x, y) = (between(before.x, rest.x), between(before.y, rest.y));
        (Area { x, y, w: between(before.w, rest.w), h: between(before.h, rest.h) }, true)
    }

    /// Which tab the line is below, with parts of one on its way. What is on another tab stands at its place at once.
    pub(super) fn tab(&mut self, open: usize) -> f64 {
        let to = open as f64;
        if !self.is_on {
            return to;
        }
        if self.tab.is_some_and(|tab| tab.to != to) {
            self.forget_items();
        }
        let tab = self.tab.get_or_insert(Glide::at_rest(to));
        tab.turn_to(to, GLIDE, self.frame);
        tab.now(GLIDE)
    }

    /// Top and height of the mark for the row with the focus, or `None` if that is out of sight.
    pub(super) fn mark(&mut self, row: Option<(Id, f64, f64)>) -> Option<(f64, f64)> {
        let Some((id, top, height)) = row else {
            self.mark = None;
            return None;
        };
        if !self.is_on {
            return Some((top, height));
        }
        let mark = match self.mark {
            Some(mark) if mark.id == id => Mark { top, height, ..mark },
            Some(mark) => {
                let (down, higher) = mark.left();
                Mark { id, off: (mark.top + down - top, mark.height + higher - height), age: self.frame, top, height }
            }
            None => Mark { id, off: (0.0, 0.0), age: GLIDE, top, height },
        };
        self.mark = Some(mark);
        let (down, higher) = mark.left();
        Some((top + down, height + higher))
    }

    /// Where the knob of a switch or slider is, from 0 to 1. One that the mouse holds is always below it.
    pub(super) fn knob(&mut self, id: Id, to: f64, is_held: bool) -> f64 {
        if !self.is_on {
            return to;
        }
        for (its, knob) in &mut self.knobs {
            if *its == id {
                if is_held {
                    *knob = Glide::at_rest(to);
                }
                knob.turn_to(to, GLIDE, self.frame);
                return knob.now(GLIDE);
            }
        }
        self.knobs.push((id, Glide::at_rest(to)));
        to
    }
}
