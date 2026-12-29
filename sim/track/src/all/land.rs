//! The land that a track lies in: a smooth height for every place on the map, near the track's own height beside it.

use super::line::{Piece, SIGNS, length_of};
use math::{blend, clamp, smooth_step};

/// Between two heights in m, unless the track is very large.
const CELL: f64 = 16.0;
/// The land is level beyond this far outside the track's bounds, in m.
const MARGIN: f64 = 260.0;
const MOST_CELLS: f64 = 200.0;
/// The sines of 7.5 and 10 degrees. Where a road leans by more than the first, the land knows of its edges too. Otherwise the
/// ground would fall away behind a raised edge like behind a ramp. Beyond the second they count as much as its middle, but
/// beside the road, where they are nearer, they outweigh it soon after the first. None of the game's own tracks leans so
/// much: the steepest is Kessel, with 7 degrees.
const BANKED: (f64, f64) = (0.130_526_192, 0.173_648_178);
/// How far beside the asphalt the land has heights of its own there, in m.
const BESIDE: [f64; 3] = [7.0, 19.0, 31.0];
/// The road's slope goes on beside it and gets level after so many m: slowly behind the raised edge, where a car would take
/// off otherwise, and soon behind the lower one.
const RAISED: f64 = 31.0;
const LOWERED: f64 = 10.0;
/// Where there is less room, they are nearer: within this share of the way to where another stretch is as near. If one side had
/// none, those of the other side would pull its land to their own height.
const USED: f64 = 0.85;

/// A cubic B-spline over a square grid: smooth up to its second derivative, and never beyond the heights around it.
#[derive(Clone, Debug)]
pub struct Land {
    /// Row by row, along x first.
    heights: Vec<f64>,
    columns: usize,
    rows: usize,
    /// Of the first height.
    pub x: f64,
    pub y: f64,
    pub cell: f64,
}

/// A height and its slopes along x and y.
#[derive(Clone, Copy, Debug)]
pub struct Slope {
    pub height: f64,
    pub x: f64,
    pub y: f64,
}

impl Land {
    pub fn new(pieces: &[Piece]) -> Land {
        let (mut low_x, mut high_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut low_y, mut high_y) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut samples = Vec::new();
        let mut total = 0.0;
        for i in 0..pieces.len() {
            let (x, y) = (pieces[i].x.value(0.0), pieces[i].y.value(0.0));
            low_x = low_x.min(x);
            high_x = high_x.max(x);
            low_y = low_y.min(y);
            high_y = high_y.max(y);
            if i % 4 == 0 {
                let height = pieces[i].z.value(0.0);
                samples.push((x, y, height));
                total += height;
            }
        }
        let mean = total / samples.len().max(1) as f64;
        let edges = edges(pieces);
        let widest = (high_x - low_x).max(high_y - low_y) + 2.0 * MARGIN;
        let cell = CELL.max(widest / MOST_CELLS);
        // Three heights at each edge are the same, so that the grid ends level.
        let (x, y) = (low_x - MARGIN - 3.0 * cell, low_y - MARGIN - 3.0 * cell);
        let columns = ((high_x + MARGIN - x) / cell) as usize + 4;
        let rows = ((high_y + MARGIN - y) / cell) as usize + 4;
        let mut heights = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                let (px, py) = (x + column as f64 * cell, y + row as f64 * cell);
                let (mut sum, mut weights) = (0.0, 0.0);
                for &(sx, sy, height) in &samples {
                    let (dx, dy) = (px - sx, py - sy);
                    let near = 1.0 / (dx * dx + dy * dy + 100.0);
                    sum += near * near * height;
                    weights += near * near;
                }
                for &(sx, sy, height, weight) in &edges {
                    let (dx, dy) = (px - sx, py - sy);
                    let near = 1.0 / (dx * dx + dy * dy + 100.0);
                    sum += weight * near * near * height;
                    weights += weight * near * near;
                }
                let outside_x = (low_x - px).max(px - high_x).max(0.0);
                let outside_y = (low_y - py).max(py - high_y).max(0.0);
                let far = smooth_step(40.0, MARGIN - 10.0, length_of(outside_x, outside_y));
                heights.push(blend(sum / weights, mean, far));
            }
        }
        Land { heights, columns, rows, x, y, cell }
    }

    /// Where the grid ends: the last x and y. Beyond it the land is level.
    pub fn end(&self) -> (f64, f64) {
        (self.x + (self.columns - 1) as f64 * self.cell, self.y + (self.rows - 1) as f64 * self.cell)
    }

    pub fn cells(&self) -> (usize, usize) {
        (self.columns - 1, self.rows - 1)
    }

    #[inline]
    pub fn at(&self, x: f64, y: f64) -> Slope {
        let (column, across) = place((x - self.x) / self.cell, self.columns);
        let (row, along) = place((y - self.y) / self.cell, self.rows);
        let (wx, sx) = weights(across);
        let (wy, sy) = weights(along);
        let mut result = Slope { height: 0.0, x: 0.0, y: 0.0 };
        for i in 0..4 {
            let start = (row + i) * self.columns + column;
            let four = &self.heights[start..start + 4];
            let height = wx[0] * four[0] + wx[1] * four[1] + wx[2] * four[2] + wx[3] * four[3];
            let slope = sx[0] * four[0] + sx[1] * four[1] + sx[2] * four[2] + sx[3] * four[3];
            result.height += wy[i] * height;
            result.x += wy[i] * slope;
            result.y += sy[i] * height;
        }
        result.x /= self.cell;
        result.y /= self.cell;
        result
    }
}

/// Places beside the road where it leans a lot: x, y, the height, and how much they count.
fn edges(pieces: &[Piece]) -> Vec<(f64, f64, f64, f64)> {
    let mut result = Vec::new();
    for piece in pieces.iter().step_by(4) {
        let lean = piece.lean.value(0.0);
        let weight = smooth_step(BANKED.0, BANKED.1, lean.abs());
        if weight <= 0.0 {
            continue;
        }
        let (ahead_x, ahead_y) = (piece.x.slope(0.0), piece.y.slope(0.0));
        let pace = length_of(ahead_x, ahead_y).max(1e-3);
        // As seen from above, the road is a little narrower than along its surface.
        let narrower = (1.0 - lean * lean).sqrt();
        for side in 0..2 {
            let width = piece.width[side].value(0.0) * narrower;
            let rise = SIGNS[side] * lean / narrower;
            let level = if rise > 0.0 { RAISED } else { LOWERED };
            for beside in BESIDE {
                // The reader has seen to it that there is some room.
                let beside = beside.min(USED * piece.room[side] - width);
                let past = beside.min(level);
                let height = piece.z.value(0.0) + rise * (width + past * (1.0 - 0.5 * past / level));
                let across = SIGNS[side] * (width + beside) / pace;
                result.push((piece.x.value(0.0) - ahead_y * across, piece.y.value(0.0) + ahead_x * across, height, weight));
            }
        }
    }
    result
}

/// The first of the four heights that count, and how far the place is between the second and the third.
#[inline]
fn place(cells: f64, count: usize) -> (usize, f64) {
    let held = clamp(cells, 1.0, (count - 2) as f64);
    let whole = (held as usize).min(count - 3);
    (whole - 1, held - whole as f64)
}

/// Of four neighbours, and the weights' slopes.
#[inline]
fn weights(t: f64) -> ([f64; 4], [f64; 4]) {
    let rest = 1.0 - t;
    let (t2, rest2) = (t * t, rest * rest);
    (
        [
            rest2 * rest / 6.0,
            (3.0 * t2 * t - 6.0 * t2 + 4.0) / 6.0,
            (3.0 * rest2 * rest - 6.0 * rest2 + 4.0) / 6.0,
            t2 * t / 6.0,
        ],
        [-0.5 * rest2, 1.5 * t2 - 2.0 * t, 2.0 * rest - 1.5 * rest2, 0.5 * t2],
    )
}
