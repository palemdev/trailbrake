//! The ground's mesh. Along the track it is a strip of cross-sections, whose points lie on the ground and which end
//! where only land is left. The rest of the land is a grid. The two overlap on grass of the same height and colour.

use super::super::line::{Frame, SIGNS, side_of};
use super::super::surface::KERB_RAMP;
use super::super::{Piece, Track};
use super::build::{Builder, chance, noise};
use super::CHUNK;
use super::speed::Pace;
use math::{UP, Vec3, blend, smooth_step, vec3};
use tb_types::{Finish, Material, SurfaceKind};

const ASPHALT: Finish = Finish::new(Material::Asphalt, [0.098, 0.102, 0.110]);
/// Run-off is newer and paler.
const RUN_OFF: Finish = Finish::new(Material::Asphalt, [0.150, 0.152, 0.155]);
const LINE_PAINT: Finish = Finish::new(Material::Line, [0.78, 0.78, 0.76]);
pub(super) const RED: Finish = Finish::new(Material::Kerb, [0.58, 0.025, 0.02]);
pub(super) const WHITE: Finish = Finish::new(Material::Kerb, [0.78, 0.78, 0.76]);
const GRAVEL: Finish = Finish::new(Material::Gravel, [0.46, 0.37, 0.24]);
const GRASS: Finish = Finish::new(Material::Grass, [0.085, 0.175, 0.030]);
const MEADOW: Finish = Finish::new(Material::Grass, [0.135, 0.205, 0.045]);

/// Between two cross-sections, at most, in m.
const LONGEST: f64 = 4.0;
/// How wide the white line at the edge is, in m, and the start line.
const LINE: f64 = 0.15;
pub(super) const START_LINE: f64 = 0.6;
/// A kerb's red and white parts are about this long in m.
const STRIPE: f64 = 1.2;
const COLUMNS: usize = 8;
/// Points across a kerb, as shares of its width. The two in the middle are `KERB_TOP`, between which it is level.
pub(super) const PROFILE: [f64; 10] = [0.0, 0.15, 0.30, 0.45, 0.60, 0.75, 0.8125, 0.875, 0.9375, 1.0];
/// Points across the verge, from the asphalt's edge in m.
const ACROSS: [f64; 27] = [
    0.7, 1.5, 2.5, 4.0, 5.5, 7.0, 8.5, 10.0, 11.5, 13.0, 15.0, 18.0, 22.0, 27.0, 33.0, 40.0, 48.0, 57.0, 67.0, 78.0, 90.0,
    103.0, 117.0, 132.0, 148.0, 165.0, 183.0,
];
/// The strip along the track goes on for so many m where only land is left. It is more than a cell of the grid needs.
const OVERLAP: f64 = 24.0;

/// Where the cross-sections are.
pub(super) struct Stations {
    /// Distances from 0 to the length, both of which are in it.
    distances: Vec<f64>,
    frames: Vec<Frame>,
    /// For each station and side, how far the strip goes along the surface from the centreline.
    ends: Vec<[f64; 2]>,
    /// From where on there is only grassy land.
    bare: Vec<[f64; 2]>,
    /// Where most cars drive, to the left of the centreline.
    groove: Vec<f64>,
    pub pace: Pace,
}

/// One part of a cross-section between two stations: up to here, from the asphalt's edge, and of what kind.
#[derive(Clone, Copy)]
struct Band {
    end: f64,
    kind: SurfaceKind,
}

impl Stations {
    pub fn new(track: &Track) -> Stations {
        let line = &track.lay.line;
        let length = line.length;
        let mut marks = vec![0.0, START_LINE, length];
        let mut mark = |distance: f64| marks.push(line.wrapped(distance));
        for kerb in &track.lay.kerbs {
            let (from, reach) = (kerb.range.from, kerb.range.reach);
            if let Some(ribs) = &kerb.ribs {
                mark(from);
                for block in super::ribbed::blocks(ribs, reach) {
                    mark(from + block);
                }
                mark(from + reach);
            } else {
                let count = (reach / STRIPE).ceil();
                for i in 0..count as usize + 1 {
                    mark(from + reach * i as f64 / count);
                }
            }
            let ramp = KERB_RAMP.min(0.5 * reach);
            for share in [0.25, 0.5, 0.75, 1.0] {
                mark(from + ramp * share);
                mark(from + reach - ramp * share);
            }
        }
        for strip in &track.lay.strips {
            mark(strip.range.from);
            mark(strip.range.from + strip.range.reach);
        }
        for wall in &track.walls.all {
            mark(wall.range.from);
            mark(wall.range.from + wall.range.reach);
        }
        marks.sort_unstable_by(|a, b| a.total_cmp(b));

        let mut distances = vec![0.0];
        for next in marks {
            let mut last = distances[distances.len() - 1];
            // Marks that nearly meet become one, and the lap's end stays exact.
            if next - last < 0.02 {
                if next == length && distances.len() > 1 {
                    distances.pop();
                    distances.push(length);
                }
                continue;
            }
            let count = ((next - last) / longest(track, last, next)).ceil().max(1.0);
            let start = last;
            for i in 1..count as usize + 1 {
                last = if i == count as usize { next } else { start + (next - start) * i as f64 / count };
                distances.push(last);
            }
        }

        let frames: Vec<Frame> = distances
            .iter()
            .map(|&distance| if distance >= length { line.frame(0, 0.0) } else { line.frame_at(distance) })
            .collect();
        let pace = Pace::new(line);
        let groove = distances.iter().map(|&distance| pace.groove(line, distance)).collect();
        let mut stations = Stations { distances, frames, ends: Vec::new(), bare: Vec::new(), groove, pace };
        stations.find_ends(track);
        stations
    }

    fn find_ends(&mut self, track: &Track) {
        let count = self.distances.len();
        let mut widest: f64 = 0.0;
        for i in 0..count {
            let bare = [bare_from(track, &self.frames[i], 0), bare_from(track, &self.frames[i], 1)];
            widest = widest.max(bare[0]).max(bare[1]);
            self.bare.push(bare);
        }
        for i in 0..count {
            let at = &self.frames[i];
            let pieces = &track.lay.line.pieces;
            let mut ends = [0.0; 2];
            for side in 0..2 {
                // What begins nearby counts too, since the grid leaves out whole cells.
                let mut most = self.bare[i][side];
                for step in 1..40 {
                    for j in [(i + step) % count, (i + count * 40 - step) % count] {
                        let away = (self.distances[j] - self.distances[i]).abs();
                        if away.min(track.lay.line.length - away) < 35.0 {
                            most = most.max(self.bare[j][side]);
                        }
                    }
                }
                let next = (at.segment + 1) % pieces.len();
                let share = at.past / track.lay.line.step;
                let room = blend(pieces[at.segment].room[side], pieces[next].room[side], share);
                // A little further than to where the next stretch's strip comes, if that is anywhere near.
                let end = if room < most + widest + 3.0 * OVERLAP { room + 0.3 } else { most + OVERLAP };
                ends[side] = end / at.level;
            }
            self.ends.push(ends);
        }
    }

    /// Ranges of the numbers of stations, whose last one is the next one's first.
    pub fn chunks(&self) -> Vec<(usize, usize)> {
        let last = self.distances.len() - 1;
        let mut chunks = Vec::new();
        let mut from = 0;
        for i in 1..last + 1 {
            if i == last || self.distances[i] - self.distances[from] >= CHUNK {
                chunks.push((from, i));
                from = i;
            }
        }
        chunks
    }

    pub fn distance(&self, station: usize) -> f64 {
        self.distances[station]
    }

    pub fn frame(&self, station: usize) -> &Frame {
        &self.frames[station]
    }

    /// `offset` is along the surface.
    fn vertex(&self, track: &Track, station: usize, offset: f64, finish: Finish, builder: &mut Builder) -> u32 {
        let (point, normal) = on_ground(track, &self.frames[station], offset);
        builder.vertex(point, normal, finish)
    }

    /// The asphalt with its white edges and the start line. Its shade changes from place to place, so that speed shows.
    pub fn road(&self, track: &Track, from: usize, to: usize, builder: &mut Builder) {
        for i in from..to {
            let mut edges = [[0.0; COLUMNS + 3]; 2];
            for end in 0..2 {
                let at = &self.frames[i + end];
                let piece = &track.lay.line.pieces[at.segment];
                let (left, right) = (piece.width[0].value(at.past), piece.width[1].value(at.past));
                edges[end][0] = -right;
                for column in 0..COLUMNS + 1 {
                    edges[end][column + 1] = blend(LINE - right, left - LINE, column as f64 / COLUMNS as f64);
                }
                edges[end][COLUMNS + 2] = left;
            }
            let middle = 0.5 * (self.distances[i] + self.distances[i + 1]);
            let is_start = middle < START_LINE;
            let brakes = self.pace.braking(&track.lay.line, middle);
            for column in 0..COLUMNS + 2 {
                let is_painted = is_start || column == 0 || column == COLUMNS + 1;
                // Long parts of a lane that were laid together.
                let part = chance(i as i64, column as i64, 1) - 0.5;
                let field = chance((middle / 87.0) as i64, column as i64 / 5, 2) - 0.5;
                let shade = if is_painted { 1.0 + 0.06 * part } else { 1.0 + 0.07 * field };
                let base = if is_painted { LINE_PAINT } else { ASPHALT };
                let mut corners = [0; 4];
                for (corner, (end, edge)) in [(0, column), (1, column), (1, column + 1), (0, column + 1)].into_iter().enumerate() {
                    let offset = edges[end][edge];
                    let rubber = if is_painted { 0.0 } else { self.rubber(i + end, offset) * (0.22 + 0.20 * brakes) };
                    let worn = if is_painted { 1.0 } else { 1.0 + 0.16 * self.wear(i + end, offset) };
                    corners[corner] = self.vertex(track, i + end, offset, base.times(shade * worn * (1.0 - rubber)), builder);
                }
                builder.quad(corners[0], corners[1], corners[2], corners[3]);
            }
        }
    }

    /// 1 in the middle of the line where most cars drive, and 0 far from it.
    fn rubber(&self, station: usize, offset: f64) -> f64 {
        1.0 - smooth_step(0.4, 3.0, (offset - self.groove[station]).abs())
    }

    /// From -0.5 to 0.5, in patches with soft edges that are longer than wide.
    fn wear(&self, station: usize, offset: f64) -> f64 {
        let along = self.distances[station];
        0.6 * noise(0.3 * along, offset, 2.7, 8) + 0.4 * noise(0.2 * along, offset, 6.0, 9) - 0.5
    }

    /// Those without ribs.
    pub fn kerbs(&self, track: &Track, from: usize, to: usize, builder: &mut Builder) {
        for i in from..to {
            let middle = 0.5 * (self.distances[i] + self.distances[i + 1]);
            let (segment, _) = track.lay.line.split(middle);
            for side in 0..2 {
                let Some(kerb) = track.lay.kerb(segment, middle, side) else { continue };
                if kerb.ribs.is_some() {
                    continue;
                }
                let stripe = kerb.range.reach / (kerb.range.reach / STRIPE).ceil();
                let number = (kerb.range.past(middle, track.lay.line.length) / stripe) as i64;
                let finish = if number % 2 == 0 { RED } else { WHITE };
                for j in 1..PROFILE.len() {
                    let ends = (PROFILE[j - 1] * kerb.width, PROFILE[j] * kerb.width);
                    self.band(track, i, side, ends, |_, _| finish, builder);
                }
            }
        }
    }

    /// Four corners between two stations. `ends` are from the asphalt's edge, and `finish_at` takes the station and the
    /// same.
    fn band(
        &self,
        track: &Track,
        station: usize,
        side: usize,
        ends: (f64, f64),
        finish_at: impl Fn(usize, f64) -> Finish,
        builder: &mut Builder,
    ) {
        let sign = SIGNS[side];
        let mut corners = [0; 4];
        let mut places = [0.0; 4];
        for (corner, (i, from_edge)) in
            [(station, ends.0), (station + 1, ends.0), (station + 1, ends.1), (station, ends.1)].into_iter().enumerate()
        {
            places[corner] = (self.edge(track, i, side) + from_edge).min(self.ends[i][side]);
        }
        if places[3] - places[0] < 1e-3 && places[2] - places[1] < 1e-3 {
            return;
        }
        for corner in 0..4 {
            let i = if corner == 1 || corner == 2 { station + 1 } else { station };
            let finish = finish_at(i, places[corner] - self.edge(track, i, side));
            corners[corner] = self.vertex(track, i, sign * places[corner], finish, builder);
        }
        let [a, b, c, d] = corners;
        if side == 0 { builder.quad(a, b, c, d) } else { builder.quad(d, c, b, a) }
    }

    fn edge(&self, track: &Track, station: usize, side: usize) -> f64 {
        let at = &self.frames[station];
        track.lay.line.pieces[at.segment].width[side].value(at.past)
    }

    /// Run-off, gravel and grass on one side, up to the strip's end.
    pub fn verge(&self, track: &Track, from: usize, to: usize, side: usize, builder: &mut Builder) {
        for i in from..to {
            let middle = 0.5 * (self.distances[i] + self.distances[i + 1]);
            let (segment, _) = track.lay.line.split(middle);
            let bands = bands(track, segment, middle, side);
            let furthest = (self.ends[i][side] - self.edge(track, i, side))
                .max(self.ends[i + 1][side] - self.edge(track, i + 1, side));
            // The points across are the same at both ends, and at the next station as long as the bands are.
            let mut start = bands[0].end;
            let mut next = 0;
            let mut band = 1;
            while start < furthest {
                while next < ACROSS.len() && ACROSS[next] < start + 0.05 {
                    next += 1;
                }
                let mut end = if next < ACROSS.len() { ACROSS[next] } else { start + 25.0 };
                while band < bands.len() && bands[band].end < start + 1e-9 {
                    band += 1;
                }
                let mut kind = SurfaceKind::Grass;
                if band < bands.len() {
                    kind = bands[band].kind;
                    if bands[band].end < end + 0.05 {
                        end = bands[band].end;
                    }
                }
                let part = chance(i as i64, next as i64, 3 + side as u64) - 0.5;
                let is_light = (middle / 14.0) as i64 % 2 == 0;
                let finish_at = |station: usize, from_edge: f64| match kind {
                    SurfaceKind::Asphalt | SurfaceKind::RunOff => {
                        RUN_OFF.times(1.0 + 0.12 * self.wear(station, SIGNS[side] * from_edge))
                    },
                    SurfaceKind::Gravel => GRAVEL.times(1.0 + 0.20 * self.wear(station, SIGNS[side] * from_edge)),
                    _ => {
                        // Mown in stripes, and wild further out, where it has to look like the grid.
                        let offset = SIGNS[side] * (from_edge + self.edge(track, station, side));
                        let point = on_ground(track, &self.frames[station], offset).0;
                        let mown = GRASS.times(if is_light { 1.16 } else { 0.92 } + 0.05 * part);
                        let bare = self.bare[station][side] - self.edge(track, station, side);
                        mown.mixed(meadow(track, point), smooth_step(0.55 * bare, bare, from_edge))
                    }
                };
                self.band(track, i, side, (start, end), finish_at, builder);
                start = end;
            }
        }
    }
}

/// As far apart as two stations may be, so that the ground between them is nearly flat.
fn longest(track: &Track, from: f64, to: f64) -> f64 {
    let line = &track.lay.line;
    let mut longest = LONGEST;
    let count = ((to - from) / line.step).ceil() as usize + 1;
    for i in 0..count + 1 {
        let at = line.frame_at(from + (to - from) * i as f64 / count as f64);
        let piece = &line.pieces[at.segment];
        // A straight piece leaves an arc by bend * length^2 / 8: up to 1 cm sideways, and 2 mm upwards.
        let half = piece.width[0].value(at.past).max(piece.width[1].value(at.past));
        let upward = piece.z.bend(at.past).abs() + piece.lean.bend(at.past).abs() * half;
        longest = longest.min((0.08 / at.curvature.abs().max(1e-9)).sqrt()).min((0.016 / upward.max(1e-9)).sqrt());
    }
    longest.max(0.5)
}

/// From the asphalt's edge outwards. The first one is the kerb, which may have no width.
fn bands(track: &Track, segment: usize, distance: f64, side: usize) -> Vec<Band> {
    let lay = &track.lay;
    let mut end = match lay.kerb(segment, distance, side) {
        Some(kerb) => kerb.width,
        None => 0.0,
    };
    let mut bands = vec![Band { end, kind: SurfaceKind::Kerb }];
    for &number in lay.strips_at.at(segment) {
        let strip = &lay.strips[number as usize];
        if strip.side == side && strip.range.holds(distance, lay.line.length) {
            end += strip.width;
            bands.push(Band { end, kind: strip.kind });
        }
    }
    bands
}

/// From where on there is only land with grass, from the centreline as seen from above.
fn bare_from(track: &Track, at: &Frame, side: usize) -> f64 {
    let piece = &track.lay.line.pieces[at.segment];
    let distance = at.segment as f64 * track.lay.line.step + at.past;
    let beside = piece.run[side].value(at.past).max(track.lay.strips_end(at.segment, distance, side));
    (piece.width[side].value(at.past) + beside) * at.level
}

/// A point of the ground and its normal. `offset` is along the surface.
pub(super) fn on_ground(track: &Track, at: &Frame, offset: f64) -> (Vec3, Vec3) {
    let across = offset * at.level;
    let lie = track.lay.lie(at, across);
    let (x, y) = at.point(across);
    (vec3(x, y, lie.height), lie.normal())
}

/// The land's grass, whose colour changes slowly. Outside the grid it is the same everywhere.
fn meadow(track: &Track, point: Vec3) -> Finish {
    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    let inside = (point.x - land.x).min(point.y - land.y).min(end_x - point.x).min(end_y - point.y);
    let share = 0.65 * noise(point.x, point.y, 90.0, 5) + 0.35 * noise(point.x, point.y, 47.0, 6);
    GRASS.mixed(MEADOW, blend(0.5, share, smooth_step(0.0, 120.0, inside)))
}

/// The grid of the land, without the cells that touch anything else.
pub(super) fn land(track: &Track, stations: &Stations, pieces: &mut Vec<Piece>) {
    const BLOCK: usize = 10;
    let line = &track.lay.line;
    let land = &track.lay.land;
    let (columns, rows) = land.cells();
    let corner = |column: usize, row: usize| (land.x + column as f64 * land.cell, land.y + row as f64 * land.cell);

    // Coarse first: beyond this from the centreline there is nothing but land.
    let mut widest: f64 = 0.0;
    for bare in &stations.bare {
        widest = widest.max(bare[0]).max(bare[1]);
    }
    let is_bare = |x: f64, y: f64| {
        let found = line.search(x, y);
        found.across.abs() > widest + 1.0 || found.across.abs() > bare_from(track, &found.at, side_of(found.across)) + 0.5
    };
    // Six points along a cell's side are 3.2 m apart, and what they miss is covered by the strip's overlap.
    let is_free = |column: usize, row: usize| {
        let (x, y) = corner(column, row);
        let middle = 0.5 * land.cell;
        if line.search(x + middle, y + middle).across.abs() > widest + land.cell {
            return true;
        }
        for i in 0..36 {
            let (across, along) = ((i % 6) as f64 / 5.0, (i / 6) as f64 / 5.0);
            if !is_bare(x + across * land.cell, y + along * land.cell) {
                return false;
            }
        }
        true
    };

    let vertex = |x: f64, y: f64, builder: &mut Builder| {
        let lie = land.at(x, y);
        let point = vec3(x, y, lie.height);
        builder.vertex(point, vec3(-lie.x, -lie.y, 1.0).normalized_or(UP), meadow(track, point))
    };
    for first_row in (0..rows).step_by(BLOCK) {
        for first_column in (0..columns).step_by(BLOCK) {
            let mut builder = Builder::new();
            for row in first_row..(first_row + BLOCK).min(rows) {
                for column in first_column..(first_column + BLOCK).min(columns) {
                    if is_free(column, row) {
                        let ((x, y), (end_x, end_y)) = (corner(column, row), corner(column + 1, row + 1));
                        let a = vertex(x, y, &mut builder);
                        let b = vertex(end_x, y, &mut builder);
                        let c = vertex(end_x, end_y, &mut builder);
                        let d = vertex(x, end_y, &mut builder);
                        builder.quad(a, b, c, d);
                    }
                }
            }
            builder.finish_flat(pieces);
        }
    }

    // The level rest, up to the horizon.
    let (end_x, end_y) = land.end();
    let (low_x, low_y, high_x, high_y) = (land.x - HORIZON, land.y - HORIZON, end_x + HORIZON, end_y + HORIZON);
    let mut builder = Builder::new();
    for (x0, y0, x1, y1) in [
        (low_x, low_y, high_x, land.y),
        (low_x, end_y, high_x, high_y),
        (low_x, land.y, land.x, end_y),
        (end_x, land.y, high_x, end_y),
    ] {
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| vertex(x, y, &mut builder));
        builder.quad(corners[0], corners[1], corners[2], corners[3]);
    }
    builder.finish_flat(pieces);
}

const HORIZON: f64 = 6000.0;

/// Grass under everything, so that a gap of a hair between two parts of the ground doesn't show the sky.
pub(super) fn undercoat(track: &Track, pieces: &mut Vec<Piece>) {
    let land = &track.lay.land;
    let mut lowest = f64::INFINITY;
    for piece in &track.lay.line.pieces {
        lowest = lowest.min(piece.z.value(0.0));
    }
    let z = lowest - 8.0;
    let (end_x, end_y) = land.end();
    let mut builder = Builder::new();
    builder.face(
        &[vec3(land.x, land.y, z), vec3(end_x, land.y, z), vec3(end_x, end_y, z), vec3(land.x, end_y, z)],
        GRASS.times(0.8),
    );
    builder.finish_flat(pieces);
}
