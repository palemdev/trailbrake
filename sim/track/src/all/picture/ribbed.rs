//! Kerbs with ribs, in pieces of their own. They are much finer than what is around them, so their two edges have only
//! the points of the cross-sections, which the asphalt and the verge have, too. That way no gap opens anywhere.

use super::super::line::{Frame, SIGNS};
use super::super::ribs::Ribs;
use super::super::surface::{Kerb, wave};
use super::super::{Piece, Track};
use super::build::Builder;
use super::ground::{PROFILE, RED, Stations, WHITE, on_ground};
use math::blend;
use tb_types::Finish;

/// Rows of points for each rib: in the valley, half way up, on top, and half way down.
const ROWS: f64 = 4.0;
/// So many ribs have the same colour, which is about as long as the parts of a smooth kerb.
const BLOCK: f64 = 3.0;
/// How much of the sky a valley doesn't see, and how much darker the dirt makes it, as shares.
const HIDDEN: f64 = 0.45;
const DIRT: f64 = 0.12;
/// Points across the kerb but for its edges.
const COLUMNS: usize = 8;
/// A piece is full from here on. The parts between two cross-sections have at most some 200 each.
const FULL: usize = 3600;

/// A row of points across the kerb.
#[derive(Clone, Copy)]
struct Row {
    at: Frame,
    /// Past the kerb's start.
    past: f64,
}

/// How far past the kerb's start its colour changes.
pub(super) fn blocks(ribs: &Ribs, reach: f64) -> Vec<f64> {
    let count = (ribs.count(reach).0 / BLOCK).ceil() as usize;
    (1..count).map(|block| ribs.past(block as f64 * BLOCK)).collect()
}

impl Stations {
    /// All ribs between two stations.
    pub fn ribs(&self, track: &Track, from: usize, to: usize, pieces: &mut Vec<Piece>) {
        for side in 0..2 {
            let mut builder = Builder::new();
            for i in from..to {
                let middle = 0.5 * (self.distance(i) + self.distance(i + 1));
                let (segment, _) = track.lay.line.split(middle);
                let Some(kerb) = track.lay.kerb(segment, middle, side) else { continue };
                if let Some(ribs) = &kerb.ribs {
                    self.ribbed(track, i, kerb, ribs, &mut builder);
                }
                if builder.triangles() > FULL {
                    std::mem::replace(&mut builder, Builder::new()).finish_flat(pieces);
                }
            }
            builder.finish_flat(pieces);
        }
    }

    /// The part of a kerb between a station and the next one.
    fn ribbed(&self, track: &Track, station: usize, kerb: &Kerb, ribs: &Ribs, builder: &mut Builder) {
        let line = &track.lay.line;
        let (start, end) = (self.distance(station), self.distance(station + 1));
        // The kerb may begin a hair after the station.
        let middle = kerb.range.past(0.5 * (start + end), line.length);
        let half = 0.5 * (end - start);
        let past = |along: f64| (middle + along).max(0.0).min(kerb.range.reach);

        let mut rows = vec![Row { at: *self.frame(station), past: past(-half) }];
        let (first, last) = (ribs.count(past(-half)).0 * ROWS, ribs.count(past(half)).0 * ROWS);
        let mut next = first.floor() + 1.0;
        while next < last {
            // Not so near to the ends that a triangle has no width.
            if next - first > 0.1 && last - next > 0.1 {
                let past = ribs.past(next / ROWS);
                rows.push(Row { at: line.frame_at(kerb.range.from + past), past });
            }
            next += 1.0;
        }
        rows.push(Row { at: *self.frame(station + 1), past: past(half) });

        let number = (ribs.count(middle).0 / BLOCK) as i64;
        let finish = if number % 2 == 0 { RED } else { WHITE };
        let sign = SIGNS[kerb.side];
        let point = |row: &Row, column: usize, builder: &mut Builder| {
            let edge = line.pieces[row.at.segment].width[kerb.side].value(row.at.past);
            let offset = sign * (edge + PROFILE[column] * kerb.width);
            let (point, normal) = on_ground(track, &row.at, offset);
            // The ribs fade towards the edges, and so does the shade in their valleys.
            let height = track.lay.ribs(&row.at, offset * row.at.level).map_or(0.0, |(height, _)| height);
            let depth = (1.0 - wave(ribs.count(row.past).0).0) * height / ribs.height;
            builder.vertex(point, normal, shaded(finish, depth))
        };
        let mut grid = Vec::with_capacity(rows.len() * COLUMNS);
        for row in &rows {
            for column in 1..COLUMNS + 1 {
                grid.push(point(row, column, builder));
            }
        }
        let ends = [&rows[0], &rows[rows.len() - 1]];
        let inner = ends.map(|row| point(row, 0, builder));
        let outer = ends.map(|row| point(row, COLUMNS + 1, builder));

        let mut face = |a: u32, b: u32, c: u32| if kerb.side == 0 { builder.triangle(a, b, c) } else { builder.triangle(c, b, a) };
        // Each edge is one line, and the rows next to it fan out from its two ends.
        let halfway = rows.len() / 2;
        let near = |row: usize| grid[row * COLUMNS];
        let far = |row: usize| grid[row * COLUMNS + COLUMNS - 1];
        face(inner[0], inner[1], near(halfway));
        face(far(halfway), outer[1], outer[0]);
        for row in 0..rows.len() - 1 {
            let end = if row < halfway { 0 } else { 1 };
            face(inner[end], near(row + 1), near(row));
            face(far(row), far(row + 1), outer[end]);
            for column in 0..COLUMNS - 1 {
                let corner = |row: usize, column: usize| grid[row * COLUMNS + column];
                let (a, b) = (corner(row, column), corner(row + 1, column));
                let (c, d) = (corner(row + 1, column + 1), corner(row, column + 1));
                face(a, b, c);
                face(a, c, d);
            }
        }
    }
}

/// `depth` is 0 on top of a rib and 1 in a valley.
fn shaded(finish: Finish, depth: f64) -> Finish {
    finish.times(blend(1.0, 1.0 - DIRT, depth)).seeing(blend(1.0, 1.0 - HIDDEN, depth))
}
