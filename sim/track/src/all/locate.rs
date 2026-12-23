//! Which stretch of the track a point belongs to.
//!
//! It is the one with the nearest centreline, so the answer is the same whatever the caller remembers. There is one
//! exception: nobody gets through a wall by being a little nearer to what is behind it. So a point that is in or
//! behind a wall stays with the stretch where it was before.

use super::Track;
use super::line::{Found, side_of};
use super::walls::{REACH, THICKNESS, Touch, deeper};
use tb_types::Segment;

/// So far behind a wall's face in m, a point still belongs to the road in front.
const IN_WALL: f64 = 4.0;
/// How much further away the stretch where a point was before may be than the nearest one, in m.
const LOYAL: f64 = 8.0;

impl Track {
    /// Both coordinates have to be finite.
    pub(super) fn locate(&self, x: f64, y: f64, near: &mut Segment) -> Found {
        let line = &self.lay.line;
        let start = near.0 as usize;
        let before = if start < line.pieces.len() { line.follow(x, y, start) } else { None };
        if let Some(found) = before {
            if self.is_safe(&found) {
                *near = Segment(found.segment as u32);
                return found;
            }
        }
        let nearest = line.search(x, y);
        let mut found = nearest;
        if let Some(old) = before {
            let is_close = old.across.abs() < nearest.across.abs() + LOYAL;
            if is_close && (self.is_behind(&old, IN_WALL) || self.is_behind(&nearest, f64::INFINITY)) {
                found = old;
            }
        }
        *near = Segment(found.segment as u32);
        found
    }

    /// Whether no other place on the centreline can be nearer.
    fn is_safe(&self, found: &Found) -> bool {
        let safe = self.lay.line.pieces[found.segment].safe;
        found.across <= safe[0] && -found.across <= safe[1]
    }

    fn is_behind(&self, found: &Found, most: f64) -> bool {
        let line = &self.lay.line;
        self.walls.is_behind(line, &line.frame(found.segment, found.past), found.across, most)
    }

    /// The nearest wall of the point's own stretch, or the back of one that the next stretch has.
    pub(super) fn touch(&self, x: f64, y: f64, near: &mut Segment) -> Option<Touch> {
        let line = &self.lay.line;
        let own = self.locate(x, y, near);
        let touch = self.touch_of(&own);
        let side = side_of(own.across);
        let piece = &line.pieces[own.segment];
        if own.across.abs() < piece.safe[side] - REACH - THICKNESS {
            return touch;
        }
        match line.follow(x, y, piece.beyond[side] as usize) {
            Some(other) if other.segment != own.segment => deeper(touch, self.touch_of(&other)),
            _ => touch,
        }
    }

    fn touch_of(&self, found: &Found) -> Option<Touch> {
        let line = &self.lay.line;
        self.walls.touch(line, &line.frame(found.segment, found.past), found.across)
    }
}
