//! A line through any points, made of short dashes as the map is.

use super::drawing::{Canvas, Colour};
use super::map::way;
use super::sheet::DASH_LENGTH;

impl Canvas<'_> {
    /// A line through these points of the window, in pixels. It takes at most about `most` dashes, with gaps between them if
    /// it is too long for that. Points that aren't finite are left out.
    pub fn path(&mut self, points: &[(f64, f64)], thickness: f64, colour: Colour, most: usize) {
        let mut length = 0.0;
        let mut before: Option<(f64, f64)> = None;
        for &point in points {
            if !is_finite(point) {
                continue;
            }
            length += before.map_or(0.0, |before| distance(before, point));
            before = Some(point);
        }
        if !(length > 0.0 && length.is_finite() && thickness > 0.0) {
            return;
        }
        let step = (DASH_LENGTH * thickness).max(length / most.max(1) as f64);
        // Where the present dash began, where the way to the next point begins, and how much of the dash is behind that.
        let (mut from, mut at, mut done) = (None, (0.0, 0.0), 0.0);
        for &point in points {
            if !is_finite(point) {
                continue;
            }
            let Some(mut start) = from else {
                (from, at) = (Some(point), point);
                continue;
            };
            let mut left = distance(at, point);
            while done + left >= step {
                let share = (step - done) / left;
                at = (at.0 + share * (point.0 - at.0), at.1 + share * (point.1 - at.1));
                self.join(start, at, thickness, colour);
                (start, done) = (at, 0.0);
                left = distance(at, point);
            }
            (from, at, done) = (Some(start), point, done + left);
        }
        // The rest is shorter than a dash, which then reaches back over the one before it.
        if let Some(start) = from.filter(|_| done > 0.25 * step) {
            let long = distance(start, at).max(1e-9);
            let back = (step / long).max(1.0);
            let start = (at.0 - back * (at.0 - start.0), at.1 - back * (at.1 - start.1));
            self.join(start, at, thickness, colour);
        }
    }

    fn join(&mut self, a: (f64, f64), b: (f64, f64), thickness: f64, colour: Colour) {
        self.dash(0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1), way(b.0 - a.0, a.1 - b.1), thickness, colour);
    }
}

fn is_finite(point: (f64, f64)) -> bool {
    point.0.is_finite() && point.1.is_finite()
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    (x * x + y * y).sqrt()
}
