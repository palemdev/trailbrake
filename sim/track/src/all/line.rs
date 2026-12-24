//! The centreline as many short cubic curves, and how the nearest place on it is found.
//!
//! All that changes along the track is a cubic in each segment, and the cubics of one quantity join up with equal
//! values, slopes and second derivatives. So nothing that is made of them has a step or a kink.

use math::{Vec3, vec3};

/// About how long a segment is, in m.
const STEP: f64 = 2.0;
/// So many nodes share a circle that the search looks at first.
const BLOCK: usize = 16;
/// Beyond this many segments from the last place, a search is quicker.
const FAR: f64 = 16.0;
/// No point is further from the origin than this in m, for the search. Squares stay finite and exact enough.
const EDGE: f64 = 1e6;

/// A cubic of the distance since a segment's start.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cubic {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Cubic {
    /// From a value and a slope to those `step` further on.
    pub fn between(start: (f64, f64), end: (f64, f64), step: f64) -> Cubic {
        let average = (end.0 - start.0) / step;
        Cubic {
            a: start.0,
            b: start.1,
            c: (3.0 * average - 2.0 * start.1 - end.1) / step,
            d: (start.1 + end.1 - 2.0 * average) / (step * step),
        }
    }

    #[inline]
    pub fn value(&self, u: f64) -> f64 {
        self.a + u * (self.b + u * (self.c + u * self.d))
    }

    #[inline]
    pub fn slope(&self, u: f64) -> f64 {
        self.b + u * (2.0 * self.c + u * (3.0 * self.d))
    }

    #[inline]
    pub fn bend(&self, u: f64) -> f64 {
        2.0 * self.c + u * (6.0 * self.d)
    }
}

/// The closed cubic spline through values that are `step` apart. The first follows after the last.
pub(super) fn closed_cubics(values: &[f64], step: f64) -> Vec<Cubic> {
    let count = values.len();
    // The second derivatives, times step^2: before + 4 own + after = 6 (the values' second difference). Going through
    // the equations again and again shrinks the error by at least 3 each time, so 40 rounds leave only rounding.
    let mut bends = vec![0.0; count];
    for _ in 0..40 {
        for i in 0..count {
            let (before, after) = ((i + count - 1) % count, (i + 1) % count);
            let right = 6.0 * ((values[before] - values[i]) + (values[after] - values[i]));
            bends[i] = 0.25 * (right - bends[before] - bends[after]);
        }
    }
    let mut cubics = Vec::with_capacity(count);
    for i in 0..count {
        let after = (i + 1) % count;
        cubics.push(Cubic {
            a: values[i],
            b: (values[after] - values[i] - (2.0 * bends[i] + bends[after]) / 6.0) / step,
            c: 0.5 * bends[i] / (step * step),
            d: (bends[after] - bends[i]) / (6.0 * step * step * step),
        });
    }
    cubics
}

/// 0 is left and 1 is right, for all that lies on both sides.
pub(super) const SIGNS: [f64; 2] = [1.0, -1.0];

pub(super) fn side_of(offset: f64) -> usize {
    if offset < 0.0 { 1 } else { 0 }
}

/// About 2 m of the track.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub x: Cubic,
    pub y: Cubic,
    pub z: Cubic,
    /// The sine of the banking.
    pub lean: Cubic,
    /// From the centreline to the asphalt's edge on each side, along the surface.
    pub width: [Cubic; 2],
    /// From the asphalt's edge to where the road's shape has gone over into the land's.
    pub run: [Cubic; 2],
    /// As seen from above: a point this near to the centreline on each side has no nearer place elsewhere on it.
    pub safe: [f64; 2],
    /// How much room there is on each side until some other place is as near, at the segment's start.
    pub room: [f64; 2],
    /// The segment that is as near as this one a little further out on each side: of the next stretch, or of the bend.
    pub beyond: [u32; 2],
}

/// A place on the centreline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub segment: usize,
    /// Since the segment's start in m.
    pub past: f64,
    pub x: f64,
    pub y: f64,
    /// A unit vector ahead, as seen from above. (-ahead_y, ahead_x) is to the left.
    pub ahead_x: f64,
    pub ahead_y: f64,
    /// How far one gets as seen from above, for each metre of distance. It is 1 on level track.
    pub pace: f64,
    /// As seen from above, positive in a left turn.
    pub curvature: f64,
    pub height: f64,
    pub climb: f64,
    /// The sine and cosine of the banking, and their slopes along the track.
    pub lean: f64,
    pub lean_slope: f64,
    pub level: f64,
    pub level_slope: f64,
}

/// A point beside the centreline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Found {
    pub at: Frame,
    /// To the left, as seen from above.
    pub across: f64,
}

/// A circle around a few nodes that follow each other.
#[derive(Clone, Copy, Debug)]
struct Block {
    x: f64,
    y: f64,
    radius: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Line {
    pub pieces: Vec<Piece>,
    pub step: f64,
    pub length: f64,
    blocks: Vec<Block>,
}

impl Line {
    /// The number of segments for a length.
    pub fn count_for(length: f64) -> usize {
        ((length / STEP).ceil() as usize).max(8)
    }

    pub fn new(pieces: Vec<Piece>, length: f64) -> Line {
        let mut blocks = Vec::with_capacity(pieces.len() / BLOCK + 1);
        let mut start = 0;
        while start < pieces.len() {
            let end = (start + BLOCK).min(pieces.len());
            let middle = &pieces[start + (end - start) / 2];
            let (x, y) = (middle.x.a, middle.y.a);
            let mut radius: f64 = 0.0;
            for piece in &pieces[start..end] {
                radius = radius.max(length_of(piece.x.a - x, piece.y.a - y));
            }
            // The curve leaves its last node by up to a segment.
            blocks.push(Block { x, y, radius });
            start = end;
        }
        let step = length / pieces.len() as f64;
        Line { pieces, step, length, blocks }
    }

    /// `distance` may be any number. One that isn't finite counts as 0.
    pub fn split(&self, distance: f64) -> (usize, f64) {
        let distance = self.wrapped(distance);
        let segment = ((distance / self.step) as usize).min(self.pieces.len() - 1);
        (segment, distance - segment as f64 * self.step)
    }

    /// From 0 up to the length.
    pub fn wrapped(&self, distance: f64) -> f64 {
        if !distance.is_finite() {
            return 0.0;
        }
        let rest = distance % self.length;
        let positive = if rest < 0.0 { rest + self.length } else { rest };
        if positive >= self.length { 0.0 } else { positive }
    }

    pub fn distance(&self, segment: usize, past: f64) -> f64 {
        self.wrapped(segment as f64 * self.step + past)
    }

    #[inline]
    pub fn frame(&self, segment: usize, past: f64) -> Frame {
        let piece = &self.pieces[segment];
        let (dx, dy) = (piece.x.slope(past), piece.y.slope(past));
        let pace = length_of(dx, dy).max(1e-3);
        let slowness = 1.0 / pace;
        let (ahead_x, ahead_y) = (dx * slowness, dy * slowness);
        let turn = ahead_x * piece.y.bend(past) - ahead_y * piece.x.bend(past);
        let lean = piece.lean.value(past);
        let lean_slope = piece.lean.slope(past);
        let level = (1.0 - lean * lean).max(0.01).sqrt();
        Frame {
            segment,
            past,
            x: piece.x.value(past),
            y: piece.y.value(past),
            ahead_x,
            ahead_y,
            pace,
            curvature: turn * (slowness * slowness),
            height: piece.z.value(past),
            climb: piece.z.slope(past),
            lean,
            lean_slope,
            level,
            level_slope: -lean * lean_slope / level,
        }
    }

    pub fn frame_at(&self, distance: f64) -> Frame {
        let (segment, past) = self.split(distance);
        self.frame(segment, past)
    }

    /// The place on the centreline that is nearest to a point among its neighbours, starting from a segment. `None` if
    /// it is far from there, or if the point is beyond the middle of the bend.
    #[inline]
    pub fn follow(&self, x: f64, y: f64, start: usize) -> Option<Found> {
        let mut segment = start;
        let mut past = 0.5 * self.step;
        for _ in 0..12 {
            let piece = &self.pieces[segment];
            let (dx, dy) = (x - piece.x.value(past), y - piece.y.value(past));
            let (sx, sy) = (piece.x.slope(past), piece.y.slope(past));
            // Newton's method for where the point is at a right angle to the curve. `narrow` is 0 at the bend's middle.
            let square = sx * sx + sy * sy;
            let narrow = square - dx * piece.x.bend(past) - dy * piece.y.bend(past);
            if !(narrow > 0.03) {
                return None;
            }
            let move_by = (dx * sx + dy * sy) / narrow;
            let next = past + move_by;
            if next >= 0.0 && next <= self.step {
                past = next;
                // What is missing now is less than the square of this move.
                if move_by.abs() < 1e-5 {
                    return Some(self.beside(x, y, segment, past));
                }
                continue;
            }
            let hops = (next / self.step).floor();
            if !(hops.abs() <= FAR) {
                return None;
            }
            // Rounding can put a point just outside both segments at a joint.
            if move_by.abs() < 1e-7 {
                past = if hops < 0.0 { 0.0 } else { self.step };
                return Some(self.beside(x, y, segment, past));
            }
            let count = self.pieces.len();
            // At least 8 segments, so one more round is enough to stay positive.
            segment = ((segment + 16 * count) as i64 + hops as i64) as usize % count;
            past = math::clamp(next - hops * self.step, 0.0, self.step);
        }
        None
    }

    #[inline]
    fn beside(&self, x: f64, y: f64, segment: usize, past: f64) -> Found {
        let at = self.frame(segment, past);
        Found { at, across: at.ahead_x * (y - at.y) - at.ahead_y * (x - at.x) }
    }

    /// The nearest place of all.
    pub fn search(&self, x: f64, y: f64) -> Found {
        // The nearest node, first in the circle that comes nearest.
        let mut best = f64::INFINITY;
        let mut first = 0;
        for i in 0..self.blocks.len() {
            let block = &self.blocks[i];
            let reach = length_of(x - block.x, y - block.y) + block.radius;
            if reach < best {
                best = reach;
                first = i;
            }
        }
        best = self.nearest_node(x, y, first, f64::INFINITY);
        for i in 0..self.blocks.len() {
            let block = &self.blocks[i];
            if length_of(x - block.x, y - block.y) - block.radius < best {
                best = self.nearest_node(x, y, i, best);
            }
        }
        // The nearest place is within half a segment of a node, which is then no further than this.
        let limit = best + self.step;
        let mut result: Option<Found> = None;
        let mut nearest = f64::INFINITY;
        for i in 0..self.blocks.len() {
            let block = &self.blocks[i];
            if length_of(x - block.x, y - block.y) - block.radius > limit {
                continue;
            }
            for node in i * BLOCK..((i + 1) * BLOCK).min(self.pieces.len()) {
                let own = self.node_distance(x, y, node);
                let count = self.pieces.len();
                if own > limit
                    || own > self.node_distance(x, y, (node + 1) % count)
                    || own > self.node_distance(x, y, (node + count - 1) % count)
                {
                    continue;
                }
                // Near the middle of a bend, one place is as good as the next.
                let found = match self.follow(x, y, node) {
                    Some(found) if found.across.abs() <= own + 1e-9 => found,
                    _ => {
                        let found = self.beside(x, y, node, 0.0);
                        Found { at: found.at, across: if found.across < 0.0 { -own } else { own } }
                    }
                };
                if found.across.abs() < nearest {
                    nearest = found.across.abs();
                    result = Some(found);
                }
            }
        }
        match result {
            Some(found) => found,
            None => self.beside(x, y, 0, 0.0),
        }
    }

    fn nearest_node(&self, x: f64, y: f64, block: usize, before: f64) -> f64 {
        let mut best = before * before;
        for node in block * BLOCK..((block + 1) * BLOCK).min(self.pieces.len()) {
            let piece = &self.pieces[node];
            let (dx, dy) = (x - piece.x.a, y - piece.y.a);
            best = best.min(dx * dx + dy * dy);
        }
        best.sqrt()
    }

    fn node_distance(&self, x: f64, y: f64, node: usize) -> f64 {
        let piece = &self.pieces[node];
        length_of(x - piece.x.a, y - piece.y.a)
    }
}

impl Frame {
    /// As seen from above, `across` m to the left.
    #[inline]
    pub fn point(&self, across: f64) -> (f64, f64) {
        (self.x - self.ahead_y * across, self.y + self.ahead_x * across)
    }

    /// How far one gets for each metre of distance, `across` m to the left. It is 0 at the bend's middle.
    #[inline]
    pub fn pace_at(&self, across: f64) -> f64 {
        self.pace * (1.0 - self.curvature * across)
    }

    /// Level and to the left, of length 1.
    pub fn left(&self) -> Vec3 {
        vec3(-self.ahead_y, self.ahead_x, 0.0)
    }
}

pub(super) fn length_of(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// Held to where the search works. NaN has to be sorted out before.
pub(super) fn held(x: f64) -> f64 {
    math::clamp(x, -EDGE, EDGE)
}

/// How far each node could go to each side until another part of the centreline is as near, as seen from above: the
/// radius of the largest circle that touches the curve there and has nothing of it inside. Also the node that it
/// meets, which is a neighbour if the bend itself is the limit.
pub(super) fn rooms(x: &[Cubic], y: &[Cubic]) -> [Vec<(f64, usize)>; 2] {
    let mut rooms = [Vec::with_capacity(x.len()), Vec::with_capacity(x.len())];
    for i in 0..x.len() {
        let pace = length_of(x[i].b, y[i].b).max(1e-3);
        let (left_x, left_y) = (-y[i].b / pace, x[i].b / pace);
        // Of one divided by twice the radius.
        let mut most = [(0.5 / ROOMY, i); 2];
        for j in 0..x.len() {
            let (dx, dy) = (x[j].a - x[i].a, y[j].a - y[i].a);
            let square = dx * dx + dy * dy;
            if square > 1e-6 {
                let bend = (dx * left_x + dy * left_y) / square;
                if bend > most[0].0 {
                    most[0] = (bend, j);
                }
                if -bend > most[1].0 {
                    most[1] = (-bend, j);
                }
            }
        }
        rooms[0].push((0.5 / most[0].0, most[0].1));
        rooms[1].push((0.5 / most[1].0, most[1].1));
    }
    rooms
}

/// More room than this in m makes no difference.
const ROOMY: f64 = 1e4;
