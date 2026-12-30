//! Fronts of glass as the quality "photo" shows them: panes in frames, none of which mirrors quite the same sky, with rooms, blinds
//! and curtains behind them. They lie right before the plain panes of the other qualities.

use super::build::Builder;
use super::scans::{GLASS, STEEL_PAINTED};
use super::site::{Body, Site};
use math::{UP, Vec3, blend};
use tb_types::{Finish, Material};

/// What is behind a pane: the ceiling with its lamps off, a dark room, a blind, dirt and a curtain.
const CEILING: Finish = behind([0.085, 0.082, 0.074]);
const ROOM: Finish = behind([0.022, 0.025, 0.026]);
const BLIND: Finish = behind([0.150, 0.145, 0.128]);
const DIRTY: Finish = behind([0.075, 0.076, 0.068]);
const CURTAIN: Finish = behind([0.110, 0.100, 0.083]);
/// The edge of a floor, behind darker glass.
const FLOOR: Finish = behind([0.048, 0.054, 0.058]);
const RAIL: Finish = behind([0.060, 0.070, 0.072]);
const METAL: Finish = Finish::new(Material::Steel, [0.200, 0.210, 0.215]).scanned(STEEL_PAINTED);

const fn behind(colour: [f64; 3]) -> Finish {
    Finish::new(Material::Glass, colour).scanned(GLASS)
}

/// How far a pane leans to a side or up at most, as a slope. A pane is never quite flat in its frame.
const LEAN: f64 = 0.011;
/// Before the wall, in m: the panes, and the frames' face.
const OUT: f64 = 0.058;
const FRAME: f64 = 0.12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Behind {
    /// Blinds and curtains, and the ceiling of a room.
    Rooms,
    /// A high lobby or a shop, dark, with its ceiling.
    Lobby,
    /// A hall: old panes, some of them dirty or replaced.
    Works,
}

/// A stretch of glass on a wall of a house.
pub(super) struct Glazing {
    pub wall: usize,
    /// Its left and right end, from the wall's middle, and its lower and upper one.
    pub across: [f64; 2],
    pub up: [f64; 2],
    /// About how wide a pane is.
    pub step: f64,
    pub frame: Finish,
    pub behind: Behind,
    /// Tells its dice from those of others.
    pub number: u64,
}

impl Glazing {
    pub fn build(&self, body: &Body, dice: &impl Fn(u64) -> f64, builder: &mut Builder) {
        let ([left, right], [low, top]) = (self.across, self.up);
        let count = ((right - left) / self.step).round().max(1.0) as usize;
        let edge = |i: usize| blend(left, right, i as f64 / count as f64);
        for i in 0..count {
            let dice = |use_of: u64| dice(1000 + 97 * self.number + 7 * i as u64 + use_of);
            let normal = leaning(body, self.wall, dice(0), dice(1));
            let mut pane = |[left, low, right, top]: [f64; 4], finish: Finish| {
                let points = [(left, low), (right, low), (right, top), (left, top)].map(|(across, up)| builder.vertex(body.on(self.wall, across, up, OUT), normal, finish));
                builder.quad(points[0], points[1], points[2], points[3]);
            };
            let (from, to) = (edge(i), edge(i + 1));
            let room = ROOM.times(blend(0.6, 1.7, dice(2)));
            let ceiling = top - 0.09 * (top - low);
            let kind = if self.behind == Behind::Rooms { dice(3) } else { 1.0 };
            if self.behind == Behind::Works {
                pane([from, low, to, top], if dice(3) < 0.2 { DIRTY.times(blend(0.5, 1.0, dice(4))) } else { room });
            } else if kind < 0.16 {
                // A blind, most of them half down.
                let end = blend(low, ceiling, blend(0.25, 0.85, dice(4)));
                pane([from, end, to, top], BLIND.times(blend(0.75, 1.1, dice(5))));
                pane([from, low, to, end], room);
            } else if kind < 0.30 {
                let wide = (to - from) * blend(0.2, 0.45, dice(4));
                let middle = if dice(5) < 0.5 { from + wide } else { to - wide };
                let (one, two) = if dice(5) < 0.5 { (CURTAIN, room) } else { (room, CURTAIN) };
                pane([from, low, middle, top], one);
                pane([middle, low, to, top], two);
            } else {
                pane([from, ceiling, to, top], CEILING.times(blend(0.6, 1.2, dice(4))));
                pane([from, low, to, ceiling], room);
            }
        }
        if self.behind == Behind::Works {
            // Its bars are there already.
            return;
        }
        // Between them, round them, and one across at the height of a hand.
        for i in 0..count + 1 {
            self.bar(body, [edge(i) - 0.035, low, edge(i) + 0.035, top], builder);
        }
        self.bar(body, [left, low - 0.05, right, low + 0.05], builder);
        self.bar(body, [left, top - 0.05, right, top + 0.05], builder);
        if top - low > 2.2 {
            self.bar(body, [left, low + 0.95, right, low + 1.0], builder);
        }
    }

    /// The edge of a floor between two rows of panes.
    pub fn floor_edge(&self, body: &Body, [low, top]: [f64; 2], builder: &mut Builder) {
        body.sheet(self.wall, [self.across[0], low, self.across[1], top], OUT, FLOOR, builder);
    }

    /// A part of the frame, with its face and the sides that one sees.
    fn bar(&self, body: &Body, [left, low, right, top]: [f64; 4], builder: &mut Builder) {
        let on = |across: f64, up: f64, out: f64| body.on(self.wall, across, up, out);
        body.sheet(self.wall, [left, low, right, top], FRAME, self.frame, builder);
        if top - low > right - left {
            builder.face(&[on(right, low, FRAME), on(right, low, OUT), on(right, top, OUT), on(right, top, FRAME)], self.frame);
            builder.face(&[on(left, low, OUT), on(left, low, FRAME), on(left, top, FRAME), on(left, top, OUT)], self.frame);
        } else {
            builder.face(&[on(left, low, OUT), on(right, low, OUT), on(right, low, FRAME), on(left, low, FRAME)], self.frame.seeing(0.6));
            builder.face(&[on(left, top, FRAME), on(right, top, FRAME), on(right, top, OUT), on(left, top, OUT)], self.frame);
        }
    }
}

/// Which way a pane looks that leans a little.
fn leaning(body: &Body, wall: usize, aside: f64, up: f64) -> Vec3 {
    let (here, right, out) = (body.on(wall, 0.0, 0.0, 0.0), body.on(wall, 1.0, 0.0, 0.0), body.on(wall, 0.0, 0.0, 1.0));
    ((out - here) + (right - here) * (LEAN * (2.0 * aside - 1.0)) + UP * (LEAN * (2.0 * up - 1.0))).normalized_or(UP)
}

/// The glass of a balcony, `high`, between two places of its floor: panes on short posts, below a rail of metal.
pub(super) fn balustrade(site: &Site, from: [f64; 3], to: [f64; 3], high: f64, builder: &mut Builder) {
    const HALF: f64 = 0.012;
    let (from, to) = (site.at(from[0], from[1], from[2]), site.at(to[0], to[1], to[2]));
    let way = to - from;
    let count = (way.length() / 1.5).round().max(1.0) as usize;
    let along = way.normalized_or(UP);
    let aside = UP.cross(along) * HALF;
    let (low, top) = (UP * 0.06, UP * high);
    for i in 0..count {
        let (a, b) = (from + way * (i as f64 / count as f64) + along * 0.02, from + way * ((i as f64 + 1.0) / count as f64) - along * 0.02);
        let finish = RAIL.times(if i % 3 == 1 { 0.8 } else { 1.0 });
        builder.face(&[a - aside + low, b - aside + low, b - aside + top, a - aside + top], finish);
        builder.face(&[b + aside + low, a + aside + low, a + aside + top, b + aside + top], finish);
    }
    for i in 0..count + 1 {
        let foot = from + way * (i as f64 / count as f64);
        builder.bar(foot, foot + top, 0.022, METAL);
    }
    builder.bar(from + top, to + top, 0.028, METAL);
}
