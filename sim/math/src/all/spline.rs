//! A smooth curve through points, measured along its length.

use super::scalar::{clamp, divide_or};
use super::vector::{vec3, Vec3, FORWARD, ZERO};

/// Two neighbouring points can't be nearer to each other than this, in m.
const LEAST_STEP: f64 = 1e-3;
/// No coordinate may be larger, in m.
const GREATEST: f64 = 1e7;
/// The table has the curve's length at so many places between two points.
const PIECES: usize = 8;

/// A place on a curve. The derivatives are by the distance along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Along {
    pub position: Vec3,
    /// The first derivative: a unit vector along the curve.
    pub direction: Vec3,
    /// The second derivative, in 1/m: at a right angle to `direction`, towards the inside of the bend, and as long as
    /// one divided by the bend's radius.
    pub bend: Vec3,
}

/// A curve through points, smooth up to its second derivative, so that a track's curvature has no jumps. It may be
/// closed, and then its last point is joined to its first one as smoothly as any others.
///
/// It is a cubic spline over the straight distances between the points. What it gives is always finite.
#[derive(Clone, Debug)]
pub struct Spline {
    spans: Vec<Span>,
    /// The distance along the curve where each piece of each span begins, and then the whole length.
    lengths: Vec<f64>,
    is_closed: bool,
}

/// The curve between two points, over a parameter from 0 to `width`.
#[derive(Clone, Copy, Debug)]
struct Span {
    width: f64,
    from: Vec3,
    to: Vec3,
    /// The second derivatives by the parameter at both ends.
    bend_from: Vec3,
    bend_to: Vec3,
}

/// The value and the first two derivatives by the parameter.
struct Local {
    position: Vec3,
    speed: Vec3,
    bend: Vec3,
}

impl Spline {
    /// `None` if there are fewer than two points, or three for a closed curve, if two neighbours are within 1 mm of
    /// each other, or if a coordinate isn't finite or is above 10,000 km. A closed curve doesn't repeat its first
    /// point at the end.
    pub fn new(points: &[Vec3], is_closed: bool) -> Option<Spline> {
        let count = points.len();
        if count < 2 || (is_closed && count < 3) {
            return None;
        }
        let mut widths = Vec::with_capacity(count);
        for i in 0..count {
            let point = points[i];
            // This refuses NaN too.
            if !(point.x.abs() <= GREATEST && point.y.abs() <= GREATEST && point.z.abs() <= GREATEST) {
                return None;
            }
            if is_closed || i + 1 < count {
                let width = (points[(i + 1) % count] - point).length();
                if width < LEAST_STEP {
                    return None;
                }
                widths.push(width);
            }
        }
        let bends = if is_closed { closed_bends(points, &widths) } else { open_bends(points, &widths) };
        let mut spans = Vec::with_capacity(widths.len());
        for i in 0..widths.len() {
            let next = (i + 1) % count;
            spans.push(Span {
                width: widths[i],
                from: points[i],
                to: points[next],
                bend_from: bends[i],
                bend_to: bends[next],
            });
        }
        let lengths = lengths_of(&spans);
        Some(Spline { spans, lengths, is_closed })
    }

    /// The length of the whole curve in m.
    pub fn length(&self) -> f64 {
        self.lengths[self.lengths.len() - 1]
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    /// The place at `distance` m from the first point. A closed curve goes round and round, in both directions, and an
    /// open one ends at its ends. A distance that isn't finite counts as 0.
    pub fn at(&self, distance: f64) -> Along {
        let distance = self.held(distance);
        // The last piece that begins at or before it.
        let (mut low, mut high) = (0, self.lengths.len() - 1);
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.lengths[middle] <= distance {
                low = middle;
            } else {
                high = middle;
            }
        }
        let span = &self.spans[low / PIECES];
        let width = span.width / PIECES as f64;
        let start = (low % PIECES) as f64 * width;
        let wanted = distance - self.lengths[low];
        let mut past = width * clamp(divide_or(wanted, self.lengths[high] - self.lengths[low], 0.0), 0.0, 1.0);
        // Newton's method doubles the digits each time.
        for _ in 0..3 {
            let missing = wanted - span.length(start, start + past);
            past = clamp(past + divide_or(missing, span.at(start + past).speed.length(), 0.0), 0.0, width);
        }
        by_distance(&span.at(start + past))
    }

    fn held(&self, distance: f64) -> f64 {
        let whole = self.length();
        if !distance.is_finite() {
            return 0.0;
        }
        if self.is_closed {
            let rest = distance % whole;
            if rest < 0.0 { rest + whole } else { rest }
        } else {
            clamp(distance, 0.0, whole)
        }
    }
}

impl Span {
    fn at(&self, parameter: f64) -> Local {
        let width = self.width;
        let b = parameter / width;
        let a = 1.0 - b;
        let (bend_from, bend_to) = (self.bend_from, self.bend_to);
        Local {
            position: self.from * a
                + self.to * b
                + (bend_from * (a * a * a - a) + bend_to * (b * b * b - b)) * (width * width / 6.0),
            speed: (self.to - self.from) * (1.0 / width)
                + (bend_to * (3.0 * b * b - 1.0) - bend_from * (3.0 * a * a - 1.0)) * (width / 6.0),
            bend: bend_from * a + bend_to * b,
        }
    }

    /// Of the curve between two parameters, by Gauss's rule with five points.
    fn length(&self, from: f64, to: f64) -> f64 {
        let (middle, half) = (0.5 * (from + to), 0.5 * (to - from));
        let speed = |x: f64| self.at(middle + half * x).speed.length();
        let near = speed(-0.538_469_310_105_683) + speed(0.538_469_310_105_683);
        let far = speed(-0.906_179_845_938_664) + speed(0.906_179_845_938_664);
        half * (0.568_888_888_888_888_9 * speed(0.0) + 0.478_628_670_499_366_47 * near + 0.236_926_885_056_189_08 * far)
    }
}

/// From derivatives by the parameter to those by the distance.
fn by_distance(local: &Local) -> Along {
    let direction = local.speed.normalized_or(FORWARD);
    let across = local.bend - direction * direction.dot(local.bend);
    let squared = local.speed.dot(local.speed);
    let bend = if squared > 1e-12 { across * (1.0 / squared) } else { ZERO };
    Along { position: local.position, direction, bend }
}

fn lengths_of(spans: &[Span]) -> Vec<f64> {
    let mut lengths = Vec::with_capacity(spans.len() * PIECES + 1);
    let mut total = 0.0;
    lengths.push(total);
    for span in spans {
        let width = span.width / PIECES as f64;
        for piece in 0..PIECES {
            total += span.length(piece as f64 * width, (piece + 1) as f64 * width);
            lengths.push(total);
        }
    }
    lengths
}

/// One row of equations whose only unknowns are `before`, `own` and `after` times three neighbouring values.
#[derive(Clone, Copy)]
struct Row {
    before: f64,
    own: f64,
    after: f64,
    right: Vec3,
}

/// The equation that makes the slopes of two spans equal where they meet.
fn joint(points: &[Vec3], widths: &[f64], before: usize, own: usize, after: usize) -> Row {
    let (left, right) = (widths[before], widths[own]);
    Row {
        before: left,
        own: 2.0 * (left + right),
        after: right,
        right: ((points[after] - points[own]) * (1.0 / right) - (points[own] - points[before]) * (1.0 / left)) * 6.0,
    }
}

/// The second derivatives at the points. They are zero at both ends.
fn open_bends(points: &[Vec3], widths: &[f64]) -> Vec<Vec3> {
    let end = Row { before: 0.0, own: 1.0, after: 0.0, right: ZERO };
    let mut rows = Vec::with_capacity(points.len());
    rows.push(end);
    for i in 1..points.len() - 1 {
        rows.push(joint(points, widths, i - 1, i, i + 1));
    }
    rows.push(end);
    solve(&rows)
}

/// The same for a closed curve, whose first and last rows reach round to each other. The formula of Sherman and
/// Morrison corrects the solution without those two corners.
fn closed_bends(points: &[Vec3], widths: &[f64]) -> Vec<Vec3> {
    let count = points.len();
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        rows.push(joint(points, widths, (i + count - 1) % count, i, (i + 1) % count));
    }
    let corner = widths[count - 1];
    let own = rows[0].own;
    rows[0].own = 2.0 * own;
    rows[count - 1].own += corner * corner / own;
    let plain = solve(&rows);
    for i in 0..count {
        // Three numbers are solved for at once, and here only x counts.
        let x = if i == 0 {
            -own
        } else if i == count - 1 {
            corner
        } else {
            0.0
        };
        rows[i].right = vec3(x, 0.0, 0.0);
    }
    let round = solve(&rows);
    let ratio = corner / own;
    let share = (plain[0] - plain[count - 1] * ratio) * (1.0 / (1.0 + round[0].x - ratio * round[count - 1].x));
    let mut bends = Vec::with_capacity(count);
    for i in 0..count {
        bends.push(plain[i] - share * round[i].x);
    }
    bends
}

/// Elimination from the first row down and back up. The first `before` and the last `after` don't count. In each row
/// `own` is larger than the other two together, so no division is by zero.
fn solve(rows: &[Row]) -> Vec<Vec3> {
    let mut left: Vec<Row> = Vec::with_capacity(rows.len());
    for i in 0..rows.len() {
        let mut row = rows[i];
        if i > 0 {
            let above = left[i - 1];
            row.own -= row.before * above.after;
            row.right = row.right - above.right * row.before;
        }
        let scale = 1.0 / row.own;
        left.push(Row { before: 0.0, own: 1.0, after: row.after * scale, right: row.right * scale });
    }
    let mut values = vec![ZERO; rows.len()];
    let mut below = ZERO;
    for back in 1..rows.len() + 1 {
        let i = rows.len() - back;
        below = left[i].right - below * left[i].after;
        values[i] = below;
    }
    values
}
