//! A closed line in the world as seen from above, such as a track, for a map of it. x points to the right and y up.

use super::drawing::{Canvas, Colour};
use super::sheet::{DASH_LENGTH, DASH_WAYS};
use math::{clamp, clamp_finite, Vec3};

/// The longer side of the picture, in units of the design.
pub const MAP_SIZE: f64 = 190.0;
/// How thick the line is.
const LINE: f64 = 3.0;
/// The most dashes for the line. A real track needs about half of that.
const MOST: f64 = 300.0;
/// Points further away than this in m are mistakes.
const FARTHEST: f64 = 1e6;

/// A short piece of a line, with its middle in units of the design from the picture's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    pub x: f64,
    pub y: f64,
    /// See `Canvas::dash`.
    pub way: usize,
}

/// The line and where the cars are on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub line: Vec<Dash>,
    /// Across the line where a lap begins.
    pub start: [Dash; 2],
    pub width: f64,
    pub height: f64,
    /// The corner of the world that is at the top left.
    west: f64,
    north: f64,
    /// Units of the design for each m.
    scale: f64,
    /// How thick the line is, in units of the design.
    thickness: f64,
}

/// The way that a line goes, which is the same forwards and backwards. `up` grows to the top.
pub(super) fn way(across: f64, up: f64) -> usize {
    let turns = up.atan2(across) / std::f64::consts::PI;
    if !turns.is_finite() {
        return 0;
    }
    // One full half turn more, so that it is above 0.
    ((turns + 1.0) * DASH_WAYS as f64).round() as usize % DASH_WAYS as usize
}

impl Map {
    /// `outline` is closed. `None` if it has no extent. Points that aren't finite are left out.
    pub fn of(outline: &[Vec3]) -> Option<Map> {
        Map::with_line(outline, LINE)
    }

    /// The same with a line of another thickness, in units of the design.
    pub fn with_line(outline: &[Vec3], thickness: f64) -> Option<Map> {
        let mut points = Vec::new();
        for point in outline {
            if point.x.abs() <= FARTHEST && point.y.abs() <= FARTHEST {
                points.push((point.x, point.y));
            }
        }
        if points.is_empty() {
            return None;
        }
        let ((mut west, mut north), (mut east, mut south)) = (points[0], points[0]);
        for &(x, y) in &points {
            west = west.min(x);
            east = east.max(x);
            south = south.min(y);
            north = north.max(y);
        }
        let extent = (east - west).max(north - south);
        if !(extent > 1e-3) {
            return None;
        }
        let scale = MAP_SIZE / extent;
        for point in &mut points {
            *point = (scale * (point.0 - west), scale * (north - point.1));
        }

        let mut length = 0.0;
        for i in 0..points.len() {
            length += distance(points[i], points[(i + 1) % points.len()]);
        }
        let count = (length / (DASH_LENGTH * thickness)).ceil().max(2.0).min(MOST);
        let corners = spaced(&points, length / count, count as usize);
        let mut line = Vec::new();
        for i in 0..corners.len() {
            line.push(between(corners[i], corners[(i + 1) % corners.len()]));
        }

        // A dash on each side of the start, across the line.
        let along = between(corners[0], corners[1 % corners.len()]).way;
        let across = (along + DASH_WAYS as usize / 2) % DASH_WAYS as usize;
        let angle = std::f64::consts::PI * across as f64 / DASH_WAYS as f64;
        let (right, up) = (thickness * angle.cos(), thickness * angle.sin());
        let (x, y) = corners[0];
        let start = [Dash { x: x + right, y: y - up, way: across }, Dash { x: x - right, y: y + up, way: across }];
        let (width, height) = (scale * (east - west), scale * (north - south));
        Some(Map { line, start, width, height, west, north, scale, thickness })
    }

    /// Where a point of the world is in the picture, but at most `room` outside of it. `None` if it isn't finite.
    pub fn place(&self, point: Vec3, room: f64) -> Option<(f64, f64)> {
        let (x, y) = (self.scale * (point.x - self.west), self.scale * (self.north - point.y));
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        Some((clamp(x, -room, self.width + room), clamp(y, -room, self.height + room)))
    }

    /// The line with the start on it, whose picture has its top left corner there.
    pub fn draw(&self, canvas: &mut Canvas<'_>, left: f64, top: f64, scale: f64, colour: Colour, start: Colour) {
        // Slanted lines can't be on whole pixels, so nothing here is rounded.
        for (dashes, colour) in [(&self.line[..], colour), (&self.start[..], start)] {
            for dash in dashes {
                canvas.dash(left + scale * dash.x, top + scale * dash.y, dash.way, scale * self.thickness, colour);
            }
        }
    }

    /// A piece of the line in another colour, over what `draw` has drawn. `from` and `length` are shares of the line, and the
    /// piece may go on over the start.
    pub fn draw_piece(&self, canvas: &mut Canvas<'_>, left: f64, top: f64, scale: f64, (from, length): (f64, f64), colour: Colour) {
        let count = self.line.len() as f64;
        for (i, dash) in self.line.iter().enumerate() {
            if ((i as f64 + 0.5) / count - from).rem_euclid(1.0) <= length {
                canvas.dash(left + scale * dash.x, top + scale * dash.y, dash.way, scale * self.thickness, colour);
            }
        }
    }

    /// The beginning of the line up to this share of it, from 0 to 1, in the direction of a lap, and where it ends.
    pub fn draw_share(&self, canvas: &mut Canvas<'_>, left: f64, top: f64, scale: f64, share: f64, colour: Colour) -> (f64, f64) {
        let along = clamp_finite(share, 0.0, 1.0) * self.line.len() as f64;
        let whole = along.floor() as usize;
        for dash in self.line.iter().take(whole) {
            canvas.dash(left + scale * dash.x, top + scale * dash.y, dash.way, scale * self.thickness, colour);
        }
        // Between the middles of two dashes. The line is closed, and has at least two of them.
        let (from, to) = (self.line[whole % self.line.len()], self.line[(whole + 1) % self.line.len()]);
        let part = along - whole as f64;
        let part = if whole == self.line.len() { 0.0 } else { part };
        (left + scale * (from.x + part * (to.x - from.x)), top + scale * (from.y + part * (to.y - from.y)))
    }
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    (x * x + y * y).sqrt()
}

fn between(a: (f64, f64), b: (f64, f64)) -> Dash {
    Dash { x: 0.5 * (a.0 + b.0), y: 0.5 * (a.1 + b.1), way: way(b.0 - a.0, a.1 - b.1) }
}

/// `count` points along the closed line through `points`, `step` apart, from the first one on.
fn spaced(points: &[(f64, f64)], step: f64, count: usize) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    // How far along the line the present piece begins.
    let mut before = 0.0;
    for i in 0..points.len() {
        let (from, to) = (points[i], points[(i + 1) % points.len()]);
        let length = distance(from, to);
        while found.len() < count && before + length > step * found.len() as f64 {
            let share = clamp((step * found.len() as f64 - before) / length, 0.0, 1.0);
            found.push((from.0 + share * (to.0 - from.0), from.1 + share * (to.1 - from.1)));
        }
        before += length;
    }
    if found.is_empty() {
        found.push(points[0]);
    }
    found
}
