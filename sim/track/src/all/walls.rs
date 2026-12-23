//! Walls: blocks that follow the centreline. Rows that meet are one wall without a joint.

use super::line::{Frame, Line, SIGNS};
use super::range::{Range, Touching};
use math::{Vec3, smooth_step, vec3};

/// A wall is so thick in m. A point in it is pushed out by the nearer face, which nothing passes in one tick.
pub(super) const THICKNESS: f64 = 1.0;
/// No wall is told of that is further away than this in m.
pub(super) const REACH: f64 = 5.0;

/// How far a wall is beyond an end that it doesn't have.
const NOWHERE: f64 = f64::NEG_INFINITY;

#[derive(Clone, Copy, Debug)]
pub(super) struct Wall {
    pub range: Range,
    pub side: usize,
    /// From the centreline to its face, along the surface.
    pub offset: f64,
    pub height: f64,
    pub before: Option<Joint>,
    pub after: Option<Joint>,
    /// The least offset that it has anywhere, also at its joints.
    pub nearest: f64,
}

/// Where a wall goes on as another one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Joint {
    /// Of the other wall.
    pub offset: f64,
    pub height: f64,
    /// The change is spread over so many metres on each side of the joint.
    pub half: f64,
}

/// How to get out of the nearest wall.
#[derive(Clone, Copy, Debug)]
pub(super) struct Touch {
    /// Level, of length 1, out of the wall.
    pub normal: Vec3,
    /// How far the point is inside, below 0 outside.
    pub depth: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Walls {
    pub all: Vec<Wall>,
    at: Touching,
}

impl Wall {
    /// Its value, and how that changes along the track, `past` m after the wall's start.
    fn blended(&self, past: f64, own: f64, of: impl Fn(&Joint) -> f64) -> (f64, f64) {
        if let Some(joint) = &self.before {
            if past < joint.half {
                return change(of(joint), own, past, joint.half);
            }
        }
        if let Some(joint) = &self.after {
            let left = self.range.reach - past;
            if left < joint.half {
                return change(own, of(joint), -left, joint.half);
            }
        }
        (own, 0.0)
    }

    pub fn offset_at(&self, past: f64) -> (f64, f64) {
        self.blended(past, self.offset, |joint| joint.offset)
    }

    pub fn height_at(&self, past: f64) -> f64 {
        self.blended(past, self.height, |joint| joint.height).0
    }
}

/// From one value to another around a joint.
fn change(from: f64, to: f64, past: f64, half: f64) -> (f64, f64) {
    let share = (past + half) / (2.0 * half);
    let value = from + (to - from) * smooth_step(-half, half, past);
    (value, (to - from) * 6.0 * share * (1.0 - share) / (2.0 * half))
}

impl Walls {
    pub fn new(all: Vec<Wall>, count: usize, step: f64) -> Walls {
        let ranges: Vec<Range> = all.iter().map(|wall| wall.range).collect();
        Walls { at: Touching::new(&ranges, REACH + step, count, step), all }
    }

    /// On one side, at a place whose distance is in the segment.
    pub fn at(&self, segment: usize, distance: f64, side: usize, whole: f64) -> Option<&Wall> {
        for &number in self.at.at(segment) {
            let wall = &self.all[number as usize];
            if wall.side == side && wall.range.holds(distance, whole) {
                return Some(wall);
            }
        }
        None
    }

    /// Whether a point is behind the face of a wall beside its place on the centreline, by no more than `most` m.
    pub fn is_behind(&self, line: &Line, at: &Frame, across: f64, most: f64) -> bool {
        let side = super::line::side_of(across);
        let distance = at.segment as f64 * line.step + at.past;
        match self.at(at.segment, distance, side, line.length) {
            Some(wall) => {
                let behind = across.abs() / at.level - wall.offset_at(wall.range.past(distance, line.length)).0;
                behind > 0.0 && behind <= most
            }
            None => false,
        }
    }

    /// The nearest wall of this stretch, within `REACH`.
    pub fn touch(&self, line: &Line, at: &Frame, across: f64) -> Option<Touch> {
        let mut best: Option<Touch> = None;
        let distance = at.segment as f64 * line.step + at.past;
        for &number in self.at.at(at.segment) {
            let wall = &self.all[number as usize];
            best = deeper(best, wall.touch(line, at, across, distance));
        }
        best
    }
}

/// The wall that a point is further in, or nearer to.
pub(super) fn deeper(one: Option<Touch>, other: Option<Touch>) -> Option<Touch> {
    match (one, other) {
        (Some(a), Some(b)) => Some(if b.depth > a.depth { b } else { a }),
        (Some(a), None) => Some(a),
        (None, b) => b,
    }
}

impl Wall {
    fn touch(&self, line: &Line, at: &Frame, across: f64, distance: f64) -> Option<Touch> {
        let sign = SIGNS[self.side];
        let outward = sign * across / at.level;
        // Most points are on the road, far from any wall.
        if outward < self.nearest - REACH - 0.5 {
            return None;
        }

        // How far the point is before the wall's start and beyond its end, below 0 beside it. An end that goes on as
        // another wall is none, and that wall answers beyond it.
        let past = self.range.past(distance, line.length);
        let after = past - self.range.reach;
        let (mut before_start, mut after_end) = (-past, after);
        if after > 0.0 {
            let left = line.length - past;
            (before_start, after_end) = if left < after { (left, NOWHERE) } else { (NOWHERE, after) };
        }
        if self.range.is_whole(line.length) {
            (before_start, after_end) = (NOWHERE, NOWHERE);
        }
        if (self.before.is_some() && before_start > 0.0) || (self.after.is_some() && after_end > 0.0) {
            return None;
        }
        if self.before.is_some() {
            before_start = NOWHERE;
        }
        if self.after.is_some() {
            after_end = NOWHERE;
        }
        let is_start = before_start > after_end;
        let past = if before_start > 0.0 { 0.0 } else { past.min(self.range.reach) };

        let (offset, offset_slope) = self.offset_at(past);
        // The wall's face goes `ahead` and `aside` for each metre of distance.
        let ahead = at.pace_at(sign * offset * at.level).max(0.02);
        let aside = sign * (offset_slope * at.level + offset * at.level_slope);
        let size = (ahead * ahead + aside * aside).sqrt();
        let along = vec3(at.ahead_x, at.ahead_y, 0.0);
        // Towards the road, at a right angle to the face.
        let facing = (along * (aside * sign) - at.left() * (sign * ahead)) * (1.0 / size);
        let behind = (outward - offset) * at.level * ahead / size;

        let (mut normal, mut outside) = (facing, -behind);
        if behind - THICKNESS > outside {
            normal = -facing;
            outside = behind - THICKNESS;
        }
        let beyond = before_start.max(after_end) * ahead;
        if beyond > outside.min(0.0) {
            let end = if is_start { -along } else { along };
            if outside > 0.0 {
                // Beyond a corner.
                normal = (end * beyond + normal * outside).normalized_or(normal);
                outside = (beyond * beyond + outside * outside).sqrt();
            } else {
                normal = end;
                outside = beyond;
            }
        }
        if outside <= REACH { Some(Touch { normal, depth: -outside }) } else { None }
    }
}
