//! Where something stands, with its own axes, and the plain bodies that things are put together from.

use super::Part;
use super::build::Builder;
use super::scans::{BOARDS_LEVEL, GLASS};
use math::{UP, Vec3, blend};
use tb_types::{Finish, Material};

pub(super) const PANE: Finish = Finish::new(Material::Glass, [0.030, 0.038, 0.046]).scanned(GLASS);
const DECK: Finish = Finish::new(Material::Plain, [0.215, 0.140, 0.080]).scanned(BOARDS_LEVEL);

/// Its own axes: ahead, to the left and up, in m of a thing of its usual size.
pub(super) struct Site {
    pub foot: Vec3,
    pub ahead: Vec3,
    pub left: Vec3,
    pub size: f64,
}

impl Site {
    pub fn at(&self, ahead: f64, left: f64, up: f64) -> Vec3 {
        self.foot + (self.ahead * ahead + self.left * left + UP * up) * self.size
    }

    /// A box round a middle, from its bottom up.
    pub fn block(&self, builder: &mut Builder, middle: [f64; 3], long: f64, wide: f64, high: f64, finish: Finish) {
        let [ahead, left, up] = middle;
        builder.block(self.at(ahead, left, up), self.ahead * (0.5 * long * self.size), self.left * (0.5 * wide * self.size), high * self.size, finish);
    }

    pub fn bar(&self, builder: &mut Builder, from: [f64; 3], to: [f64; 3], thick: f64, finish: Finish) {
        builder.bar(self.at(from[0], from[1], from[2]), self.at(to[0], to[1], to[2]), thick * self.size, finish);
    }

    /// Round about a middle: rings from below to above, each with its height, its radius and the finish up to the next.
    pub fn round(&self, builder: &mut Builder, middle: [f64; 2], sides: usize, rings: &[(f64, f64, Finish)]) {
        for pair in rings.windows(2) {
            let ((low, wide, finish), (high, narrow, _)) = (pair[0], pair[1]);
            let slope = (wide - narrow) / (high - low).max(1e-6);
            let mut points = Vec::with_capacity(2 * (sides + 1));
            for i in 0..sides + 1 {
                let (sine, cosine) = elementary::sin_cos(i as f64 * 2.0 * std::f64::consts::PI / sides as f64);
                let normal = (self.ahead * cosine + self.left * sine + UP * slope).normalized_or(UP);
                for (up, radius) in [(low, wide), (high, narrow)] {
                    points.push(builder.vertex(self.at(middle[0] + radius * cosine, middle[1] + radius * sine, up), normal, finish));
                }
            }
            for i in 0..sides {
                let (a, b) = (points[2 * i], points[2 * i + 2]);
                builder.quad(a, b, b + 1, a + 1);
            }
        }
    }

    /// A ship's hull with its deck: how far ahead each frame is, half of its width at the deck, and the deck's height.
    /// At the water it is narrower towards the bow.
    pub fn hull(&self, builder: &mut Builder, frames: &[(f64, f64, f64)], line: f64, below: Finish, above: Finish) {
        for pair in frames.windows(2) {
            let ((from, wide, high), (to, next_wide, next_high)) = (pair[0], pair[1]);
            // Its foot is a little further back at the bow, and further ahead at the stern.
            let foot = |ahead: f64| ahead * 0.94;
            for side in [1.0, -1.0] {
                let mut plate = |low: f64, high_from: f64, high_to: f64, waist: f64, top: f64, finish: Finish| {
                    let corners = [
                        self.at(blend(foot(to), to, waist), side * next_wide * blend(0.72, 1.0, waist), low),
                        self.at(blend(foot(from), from, waist), side * wide * blend(0.72, 1.0, waist), low),
                        self.at(blend(foot(from), from, top), side * wide * blend(0.72, 1.0, top), high_from),
                        self.at(blend(foot(to), to, top), side * next_wide * blend(0.72, 1.0, top), high_to),
                    ];
                    let [a, b, c, d] = corners;
                    if side > 0.0 { builder.face(&[a, b, c, d], finish) } else { builder.face(&[b, a, d, c], finish) }
                };
                plate(-0.8, line, line, 0.0, 0.35, below);
                plate(line, high, next_high, 0.35, 1.0, above);
            }
            builder.face(&[self.at(from, wide, high - 0.02), self.at(from, -wide, high - 0.02), self.at(to, -next_wide, next_high - 0.02), self.at(to, next_wide, next_high - 0.02)], DECK);
        }
        // The stern, which is flat.
        let (from, wide, high) = frames[0];
        builder.face(&[self.at(from * 0.94, wide * 0.72, -0.8), self.at(from * 0.94, -wide * 0.72, -0.8), self.at(from, -wide, high), self.at(from, wide, high)], above);
    }
}

impl Site {
    /// A box that one also sees from below.
    pub fn slab(&self, builder: &mut Builder, middle: [f64; 3], long: f64, wide: f64, high: f64, finish: Finish) {
        self.block(builder, middle, long, wide, high, finish);
        let [ahead, left, up] = middle;
        let (long, wide) = (0.5 * long, 0.5 * wide);
        let corners = [(long, wide), (long, -wide), (-long, -wide), (-long, wide)].map(|(a, b)| self.at(ahead + a, left + b, up));
        builder.face(&corners, finish.seeing(0.45));
    }

    /// The same axes at another place.
    pub fn moved(&self, ahead: f64, left: f64, up: f64) -> Site {
        Site { foot: self.at(ahead, left, up), ..*self }
    }

    /// The same place, turned to the left by so many quarters.
    pub fn turned(&self, quarters: usize) -> Site {
        let back = |way: Vec3| math::ZERO - way;
        let (ahead, left) = match quarters % 4 {
            0 => (self.ahead, self.left),
            1 => (self.left, back(self.ahead)),
            2 => (back(self.ahead), back(self.left)),
            _ => (back(self.left), self.ahead),
        };
        Site { ahead, left, ..*self }
    }

    /// Bars side by side between two places, with a rail on top. One sees them from both sides.
    pub fn railing(&self, builder: &mut Builder, from: [f64; 3], to: [f64; 3], high: f64, step: f64, finish: Finish) {
        const HALF: f64 = 0.022;
        let (from, to) = (self.at(from[0], from[1], from[2]), self.at(to[0], to[1], to[2]));
        let (way, up) = (to - from, UP * (high * self.size));
        let along = way.normalized_or(UP) * HALF;
        let mut both = |a: Vec3, b: Vec3, up: Vec3| {
            builder.face(&[a, b, b + up, a + up], finish);
            builder.face(&[b, a, a + up, b + up], finish);
        };
        let count = (way.length() / step).ceil().max(1.0) as usize;
        for i in 0..count + 1 {
            let foot = from + way * (i as f64 / count as f64);
            both(foot - along, foot + along, up);
        }
        both(from + up, to + up, UP * 0.06);
    }
}

/// A box with four walls, each with a place for what lies on it. One looks at its front, and `across` goes to the right.
pub(super) struct Body {
    /// The middle of the front's foot. Its front looks ahead.
    pub site: Site,
    /// Half of its width.
    pub half: f64,
    pub depth: f64,
    pub high: f64,
    /// How far the walls go down below the foot.
    pub down: f64,
    /// Up to where one doesn't see the left side and the right one.
    pub free: [f64; 2],
}

pub(super) const FRONT: usize = 0;
pub(super) const RIGHT: usize = 1;
pub(super) const BACK: usize = 2;
pub(super) const LEFT: usize = 3;

/// Windows in rows: how high the lowest sill is, from one row to the next, how many rows, from one window to the next, and
/// half of a window's width and its height.
pub(super) struct Grid {
    pub sill: f64,
    pub storey: f64,
    pub floors: usize,
    pub gap: f64,
    pub half: f64,
    pub high: f64,
    pub frame: Finish,
}

impl Body {
    /// Free on all sides.
    pub fn new(site: Site, half: f64, depth: f64, high: f64, down: f64) -> Body {
        Body { site, half, depth, high, down, free: [-down; 2] }
    }

    pub fn at(&self, across: f64, up: f64, back: f64) -> Vec3 {
        self.site.at(-back, across, up)
    }

    /// On one of the walls, from its middle to the right, and out of it.
    pub fn on(&self, wall: usize, across: f64, up: f64, out: f64) -> Vec3 {
        match wall {
            FRONT => self.at(across, up, -out),
            RIGHT => self.at(self.half + out, up, 0.5 * self.depth + across),
            BACK => self.at(-across, up, self.depth + out),
            _ => self.at(-self.half - out, up, 0.5 * self.depth - across),
        }
    }

    /// Half of a wall's width.
    pub fn half_of(&self, wall: usize) -> f64 {
        if wall == FRONT || wall == BACK { self.half } else { 0.5 * self.depth }
    }

    fn seen_from(&self, wall: usize) -> f64 {
        match wall {
            RIGHT => self.free[1],
            LEFT => self.free[0],
            _ => -self.down,
        }
    }

    pub fn sheet(&self, wall: usize, [left, low, right, top]: [f64; 4], out: f64, finish: Finish, builder: &mut Builder) {
        builder.face(&[self.on(wall, left, low, out), self.on(wall, right, low, out), self.on(wall, right, top, out), self.on(wall, left, top, out)], finish);
    }

    /// The four walls up to a height. Less light gets to their feet.
    pub fn walls(&self, high: f64, coat: Finish, builder: &mut Builder) {
        self.walls_between(-self.down, high, [0.55, 0.95], coat, builder);
    }

    /// The same from one height to another.
    pub fn walls_from(&self, low: f64, high: f64, coat: Finish, builder: &mut Builder) {
        self.walls_between(low, high, [0.95, 1.0], coat, builder);
    }

    fn walls_between(&self, low: f64, high: f64, light: [f64; 2], coat: Finish, builder: &mut Builder) {
        for wall in 0..4 {
            let half = self.half_of(wall);
            let corners = [self.on(wall, -half, low, 0.0), self.on(wall, half, low, 0.0), self.on(wall, half, high, 0.0), self.on(wall, -half, high, 0.0)];
            let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalized_or(UP);
            let mut points = [0; 4];
            for i in 0..4 {
                points[i] = builder.vertex(corners[i], normal, coat.seeing(light[i / 2]));
            }
            builder.quad(points[0], points[1], points[2], points[3]);
        }
    }

    pub fn flat_roof(&self, up: f64, finish: Finish, builder: &mut Builder) {
        let (half, depth) = (self.half, self.depth);
        builder.face(&[self.at(-half, up, 0.0), self.at(half, up, 0.0), self.at(half, up, depth), self.at(-half, up, depth)], finish);
    }

    /// Four slopes that hang over by `hang`, and what one sees of them from below.
    pub fn hipped_roof(&self, high: f64, hang: f64, finish: Finish, below: Finish, builder: &mut Builder) {
        let (half, long) = (self.half + hang, 0.5 * self.depth + hang);
        let middle = 0.5 * self.depth;
        let less = half.min(long);
        let point = |across: f64, back: f64, up: f64| self.at(across, up, middle + back);
        let low = self.high;
        let [a, b, c, d] = [(-half, -long), (half, -long), (half, long), (-half, long)].map(|(across, back)| point(across, back, low));
        let top = low + high;
        if half >= long {
            let (left, right) = (point(less - half, 0.0, top), point(half - less, 0.0, top));
            builder.face(&[a, b, right, left], finish);
            builder.face(&[b, c, right], finish);
            builder.face(&[c, d, left, right], finish);
            builder.face(&[d, a, left], finish);
        } else {
            let (near, far) = (point(0.0, less - long, top), point(0.0, long - less, top));
            builder.face(&[a, b, near], finish);
            builder.face(&[b, c, far, near], finish);
            builder.face(&[c, d, far], finish);
            builder.face(&[d, a, near, far], finish);
        }
        builder.face(&[d, c, b, a], below.seeing(0.5));
    }

    /// Something that goes round the whole wall and out of it, such as a cornice.
    pub fn ledge(&self, up: f64, high: f64, out: f64, finish: Finish, builder: &mut Builder) {
        self.site.slab(builder, [-0.5 * self.depth, 0.0, up], self.depth + 2.0 * out, 2.0 * (self.half + out), high, finish);
    }

    /// The same on the front alone, so that it doesn't go into a neighbour.
    pub fn front_ledge(&self, up: f64, high: f64, out: f64, finish: Finish, builder: &mut Builder) {
        self.site.slab(builder, [0.5 * out - 0.05, 0.0, up], out + 0.1, 2.0 * self.half, high, finish);
    }

    /// A pane in its frame, from the middle of its sill.
    pub fn window(&self, wall: usize, [across, sill]: [f64; 2], [half, high]: [f64; 2], frame: Finish, builder: &mut Builder) {
        self.shuttered(wall, [across, sill], [half, high], frame, None, builder);
    }

    /// The same with shutters, so far from its middle, if it has any.
    pub fn shuttered(&self, wall: usize, [across, sill]: [f64; 2], [half, high]: [f64; 2], frame: Finish, shutter: Option<(f64, Finish)>, builder: &mut Builder) {
        let place = |across: f64, up: f64, out: f64| self.on(wall, across, up, out);
        builder.on_wall((Part::WINDOWS, "window"), &place, [across, sill], [2.0 * half, high, 0.05].map(|long| long * self.site.size), shutter.map(|(_, finish)| finish.colour), |builder| {
            self.sheet(wall, [across - half - 0.1, sill - 0.1, across + half + 0.1, sill + high + 0.1], 0.03, frame, builder);
            self.sheet(wall, [across - half, sill, across - 0.03, sill + high], 0.05, PANE, builder);
            self.sheet(wall, [across + 0.03, sill, across + half, sill + high], 0.05, PANE, builder);
            for side in [-1.0, 1.0] {
                if let Some((aside, finish)) = shutter {
                    let middle = across + side * aside;
                    self.sheet(wall, [middle - 0.2, sill, middle + 0.2, sill + high], 0.05, finish, builder);
                }
            }
        });
    }

    /// Those that no neighbour hides.
    pub fn windows(&self, wall: usize, grid: &Grid, builder: &mut Builder) {
        let half = self.half_of(wall);
        let count = ((2.0 * half - 0.8) / grid.gap).floor();
        for floor in 0..grid.floors {
            let sill = grid.sill + grid.storey * floor as f64;
            if sill < self.seen_from(wall) {
                continue;
            }
            for i in 0..count as usize {
                let across = (i as f64 + 0.5 - 0.5 * count) * (2.0 * half - 0.8) / count;
                self.window(wall, [across, sill], [grid.half, grid.high], grid.frame, builder);
            }
        }
    }
}
