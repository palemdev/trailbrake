//! The track as seen from above, at the top right, with the cars on it. x points to the right and y up.

use super::race_view::Dot;
use super::gauges::{CORNER, DARK, INK, MARGIN, PANEL, QUIET, RATE_HEIGHT};
use canvas::{Canvas, Grid, DASH_LENGTH, DASH_WAYS};
use math::{clamp, Vec3};

/// The longer side of the track's picture, in units of the design.
const SIZE: f64 = 190.0;
const PAD: f64 = 18.0;
/// Down from the top of the window, below the frame rate.
const TOP: f64 = MARGIN + RATE_HEIGHT + 8.0;
/// The widest that the panel gets, and where it ends at the lowest.
pub(super) const WIDTH: f64 = SIZE + 2.0 * PAD;
pub(super) const BOTTOM: f64 = TOP + SIZE + 2.0 * PAD;

const LINE: f64 = 3.0;
/// The most dashes for the line. A real track needs about half of that.
const MOST: f64 = 300.0;
/// Points further away than this in m are mistakes.
const FARTHEST: f64 = 1e6;

/// A short piece of a line, with its middle in units of the design from the picture's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dash {
    pub(super) x: f64,
    pub(super) y: f64,
    /// See `Canvas::dash`.
    pub(super) way: usize,
}

pub(super) struct Map {
    pub(super) line: Vec<Dash>,
    /// Across the line where a lap begins.
    pub(super) start: [Dash; 2],
    pub(super) width: f64,
    pub(super) height: f64,
    /// The corner of the world that is at the top left.
    west: f64,
    north: f64,
    /// Units of the design for each m.
    scale: f64,
}

/// The way that a line goes, which is the same forwards and backwards. `up` grows to the top.
fn way(across: f64, up: f64) -> usize {
    let turns = up.atan2(across) / std::f64::consts::PI;
    if !turns.is_finite() {
        return 0;
    }
    // One full half turn more, so that it is above 0.
    ((turns + 1.0) * DASH_WAYS as f64).round() as usize % DASH_WAYS as usize
}

impl Map {
    /// `outline` is closed. `None` if it has no extent. Points that aren't finite are left out.
    pub(super) fn of(outline: &[Vec3]) -> Option<Map> {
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
        let scale = SIZE / extent;
        for point in &mut points {
            *point = (scale * (point.0 - west), scale * (north - point.1));
        }

        let mut length = 0.0;
        for i in 0..points.len() {
            length += distance(points[i], points[(i + 1) % points.len()]);
        }
        let count = (length / (DASH_LENGTH * LINE)).ceil().max(2.0).min(MOST);
        let corners = spaced(&points, length / count, count as usize);
        let mut line = Vec::new();
        for i in 0..corners.len() {
            line.push(between(corners[i], corners[(i + 1) % corners.len()]));
        }

        // A dash on each side of the start, across the line.
        let along = between(corners[0], corners[1 % corners.len()]).way;
        let across = (along + DASH_WAYS as usize / 2) % DASH_WAYS as usize;
        let angle = std::f64::consts::PI * across as f64 / DASH_WAYS as f64;
        let (right, up) = (LINE * angle.cos(), LINE * angle.sin());
        let (x, y) = corners[0];
        let start = [Dash { x: x + right, y: y - up, way: across }, Dash { x: x - right, y: y + up, way: across }];
        let (width, height) = (scale * (east - west), scale * (north - south));
        Some(Map { line, start, width, height, west, north, scale })
    }

    /// Where a point of the world is in the picture, but at most `room` outside of it. `None` if it isn't finite.
    pub(super) fn place(&self, point: Vec3, room: f64) -> Option<(f64, f64)> {
        let (x, y) = (self.scale * (point.x - self.west), self.scale * (self.north - point.y));
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        Some((clamp(x, -room, self.width + room), clamp(y, -room, self.height + room)))
    }

    pub(super) fn draw(&self, canvas: &mut Canvas<'_>, car: Vec3, others: &[Dot], scale: f64) {
        let (width, height) = (self.width + 2.0 * PAD, self.height + 2.0 * PAD);
        let panel = Grid { x: canvas.window().w - scale * (MARGIN + width), y: scale * TOP, scale };
        canvas.panel(panel.area(0.0, 0.0, width, height), scale * CORNER, PANEL);

        // Slanted lines can't be on whole pixels, so nothing here is rounded.
        let (left, top) = (panel.x + scale * PAD, panel.y + scale * PAD);
        for dash in &self.line {
            canvas.dash(left + scale * dash.x, top + scale * dash.y, dash.way, scale * LINE, QUIET);
        }
        for dash in &self.start {
            canvas.dash(left + scale * dash.x, top + scale * dash.y, dash.way, scale * LINE, INK);
        }
        for other in others {
            if let Some((x, y)) = self.place(other.place, 0.5 * PAD) {
                let (x, y) = (left + scale * x, top + scale * y);
                let [red, green, blue] = other.colour.map(|part| if part >= 0.0 { part.min(1.0) } else { 0.0 });
                canvas.disc(x, y, (scale * 5.5).max(2.0), INK);
                canvas.disc(x, y, (scale * 4.0).max(1.5), [red, green, blue, 1.0]);
            }
        }
        if let Some((x, y)) = self.place(car, 0.5 * PAD) {
            let (x, y) = (left + scale * x, top + scale * y);
            canvas.disc(x, y, (scale * 8.0).max(2.5), DARK);
            canvas.disc(x, y, (scale * 6.0).max(2.0), INK);
        }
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
