//! The ground's mesh. Along the track it is a strip of cross-sections, whose points lie on the ground and which end
//! where only land is left. The rest of the land is a grid. The two overlap on grass of nearly the same height and colour.

use track::parts::{Frame, SIGNS, side_of};
use track::parts::KERB_RAMP;
use super::Piece;
use track::parts::{Land, Parts};
use super::build::{Builder, Coat, noise};
use super::canopy::{self, Canopy};
use super::trees;
use super::scene::Scene;
use super::sea::{Shore, inland};
use super::CHUNK;
use super::speed::Pace;
use math::{UP, Vec3, blend, clamp, smooth_step, vec3};
use tb_types::{Finish, Material, SurfaceKind};

const ASPHALT: Finish = Finish::new(Material::Asphalt, [0.098, 0.102, 0.110]);
/// Run-off is newer and paler.
const RUN_OFF: Finish = Finish::new(Material::Asphalt, [0.150, 0.152, 0.155]);
const LINE_PAINT: Finish = Finish::new(Material::Line, [0.78, 0.78, 0.76]);
pub(super) const RED: Finish = Finish::new(Material::Kerb, [0.58, 0.025, 0.02]);
pub(super) const WHITE: Finish = Finish::new(Material::Kerb, [0.78, 0.78, 0.76]);
/// The shader has this colour too, for the stones that lie on something else.
const GRAVEL: Finish = Finish::new(Material::Gravel, [0.46, 0.37, 0.24]);
const GRASS: Finish = Finish::new(Material::Grass, [0.090, 0.168, 0.034]);
/// Beside a street, instead of grass.
const PAVING: Finish = Finish::new(Material::Paving, [0.300, 0.285, 0.262]);
/// Over so many m on both sides of its end, it wears into the grass.
const WORN: f64 = 5.0;
/// So far from a shore a quay is paved too, in m, where the road is less than `HARBOUR` away.
const QUAY: f64 = 34.0;
const HARBOUR: f64 = 190.0;
const MEADOW: Finish = Finish::new(Material::Grass, [0.135, 0.205, 0.045]);

/// A cell of the land below trees or on a hillside has so many parts along each side.
const FINER: usize = 4;
/// How much earth and old leaves lie on the grass of a dense forest.
pub(super) const FLOOR: f64 = 0.8;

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
const ACROSS: [f64; 13] = [0.7, 1.5, 2.5, 4.0, 5.5, 7.0, 8.5, 10.0, 11.5, 13.0, 15.0, 18.0, 22.0];
/// From one to the next after those. That is about as fine as the grid below trees, so that the shade looks alike.
const FURTHER: f64 = 5.0;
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
    pub canopy: Canopy,
    pub shores: Vec<Shore>,
    /// `Scene::paved`.
    paved: f64,
}

/// One part of a cross-section between two stations: up to here, from the asphalt's edge, and of what kind.
#[derive(Clone, Copy)]
struct Band {
    end: f64,
    kind: SurfaceKind,
}

impl Stations {
    pub fn new(track: &Parts, scene: &Scene) -> Stations {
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
        let groove = distances.iter().map(|&distance| scene.groove_at(distance, length).unwrap_or_else(|| pace.groove(line, distance))).collect();
        let canopy = Canopy::new(track, &trees::grown(track, scene));
        let mut stations = Stations { distances, frames, ends: Vec::new(), bare: Vec::new(), groove, pace, canopy, shores: scene.shores.clone(), paved: scene.paved };
        stations.find_ends(track);
        stations
    }

    fn find_ends(&mut self, track: &Parts) {
        let count = self.distances.len();
        for frame in &self.frames {
            self.bare.push([bare_from(track, frame, 0), bare_from(track, frame, 1)]);
        }
        // What begins nearby counts too, since the grid leaves out whole cells.
        let mut near = Vec::with_capacity(count);
        for i in 0..count {
            let mut most = self.bare[i];
            for step in 1..40 {
                for j in [(i + step) % count, (i + count * 40 - step) % count] {
                    let away = (self.distances[j] - self.distances[i]).abs();
                    if away.min(track.lay.line.length - away) < 35.0 {
                        most = [most[0].max(self.bare[j][0]), most[1].max(self.bare[j][1])];
                    }
                }
            }
            near.push(most);
        }
        for i in 0..count {
            let at = &self.frames[i];
            let pieces = &track.lay.line.pieces;
            let piece = &pieces[at.segment];
            let mut ends = [0.0; 2];
            for side in 0..2 {
                let next = (at.segment + 1) % pieces.len();
                let room = blend(piece.room[side], pieces[next].room[side], at.past / track.lay.line.step);
                // The next stretch, on either of its sides.
                let there = piece.beyond[side] as f64 * track.lay.line.step;
                let other = near[self.distances.partition_point(|&distance| distance < there).min(count - 1)];
                let reach = near[i][side] + OVERLAP;
                // A little further than to where the next stretch's strip comes, if that is anywhere near, or if the grid
                // leaves out cells there because of what is beside that stretch.
                let is_shared = room < reach.max(other[0].max(other[1]) + OVERLAP);
                ends[side] = if is_shared { room + 0.3 } else { reach } / at.level;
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

    /// How many stretches from one station to the next there are.
    pub fn gaps(&self) -> usize {
        self.distances.len() - 1
    }

    pub fn distance(&self, station: usize) -> f64 {
        self.distances[station]
    }

    pub fn frame(&self, station: usize) -> &Frame {
        &self.frames[station]
    }

    /// `offset` is along the surface.
    fn vertex(&self, track: &Parts, station: usize, offset: f64, coat: Coat, builder: &mut Builder) -> u32 {
        let (point, normal) = on_ground(track, &self.frames[station], offset);
        let open = coat.finish.open * self.canopy.open_at(point.x, point.y);
        builder.coated(point, normal, Coat { finish: coat.finish.seeing(open), ..coat })
    }

    /// The asphalt with its white edges and the start line. Where most cars drive, and most of all where they brake, there
    /// is rubber on it. The shader makes long marks of that, and adds seams.
    pub fn road(&self, track: &Parts, from: usize, to: usize, builder: &mut Builder) {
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
            let brakes = [i, i + 1].map(|station| self.pace.braking(&track.lay.line, self.distances[station]));
            for column in 0..COLUMNS + 2 {
                let is_painted = is_start || column == 0 || column == COLUMNS + 1;
                let base = if is_painted { LINE_PAINT } else { ASPHALT };
                let mut corners = [0; 4];
                for (corner, (end, edge)) in [(0, column), (1, column), (1, column + 1), (0, column + 1)].into_iter().enumerate() {
                    let offset = edges[end][edge];
                    let place = [self.distances[i + end], offset];
                    let coat = if is_painted {
                        Coat { place, ..Coat::plain(base) }
                    } else {
                        let rubber = self.rubber(i + end, offset) * (0.5 + 0.5 * brakes[end]);
                        let finish = base.times(1.0 + 0.16 * self.wear(i + end, offset));
                        Coat { finish, place, over: (Material::Rubber, rubber) }
                    };
                    corners[corner] = self.vertex(track, i + end, offset, coat, builder);
                }
                builder.quad(corners[0], corners[1], corners[2], corners[3]);
            }
        }
    }

    /// How much paving is left on the grass where it ends, so far from the centreline.
    fn paving_at(&self, offset: f64) -> f64 {
        paving_beside(self.paved, offset)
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
    pub fn kerbs(&self, track: &Parts, from: usize, to: usize, builder: &mut Builder) {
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
                    self.band(track, i, side, ends, |_, _| Coat::plain(finish), builder);
                }
            }
        }
    }

    /// Four corners between two stations. `ends` are from the asphalt's edge, and `coat_at` takes the station and the
    /// same.
    fn band(
        &self,
        track: &Parts,
        station: usize,
        side: usize,
        ends: (f64, f64),
        coat_at: impl Fn(usize, f64) -> Coat,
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
            let coat = coat_at(i, places[corner] - self.edge(track, i, side));
            corners[corner] = self.vertex(track, i, sign * places[corner], coat, builder);
        }
        let [a, b, c, d] = corners;
        if side == 0 { builder.quad(a, b, c, d) } else { builder.quad(d, c, b, a) }
    }

    fn edge(&self, track: &Parts, station: usize, side: usize) -> f64 {
        let at = &self.frames[station];
        track.lay.line.pieces[at.segment].width[side].value(at.past)
    }

    /// Run-off, gravel and grass on one side, up to the strip's end.
    pub fn verge(&self, track: &Parts, from: usize, to: usize, side: usize, builder: &mut Builder) {
        for i in from..to {
            let middle = 0.5 * (self.distances[i] + self.distances[i + 1]);
            let (segment, _) = track.lay.line.split(middle);
            let bands = bands(track, segment, middle, side);
            let furthest = (self.ends[i][side] - self.edge(track, i, side))
                .max(self.ends[i + 1][side] - self.edge(track, i + 1, side));
            // The points across are the same at both ends, and at the next station as long as the bands are.
            let edges = edges(&bands);
            let stops = stops(&bands, &edges, furthest);
            for j in 1..stops.len() {
                let (start, end) = (stops[j - 1], stops[j]);
                let half_way = 0.5 * (start + end);
                let kind = kind_at(&bands, half_way);
                let is_paved = kind == SurfaceKind::Grass && half_way + self.edge(track, i, side) < self.paved - WORN;
                let edge = edges.iter().find(|edge| edge.holds(half_way));
                let coat_at = |station: usize, from_edge: f64| {
                    let along = self.distances[station];
                    let offset = SIGNS[side] * (from_edge + self.edge(track, station, side));
                    let over = match edge {
                        Some(edge) => {
                            // More here and less there.
                            let much = 0.5 + 1.0 * noise(along, side as f64 * 40.0, 7.0, 10);
                            (edge.material, clamp(edge.share_at(from_edge) * much, 0.0, 1.0))
                        }
                        None => (Material::Plain, 0.0),
                    };
                    let wear = self.wear(station, SIGNS[side] * from_edge);
                    if is_paved {
                        return Coat::plain(PAVING.times(1.0 + 0.10 * wear));
                    }
                    match kind {
                        SurfaceKind::Asphalt | SurfaceKind::RunOff => {
                            Coat { finish: RUN_OFF.times(1.0 + 0.12 * wear), place: [along, offset], over }
                        }
                        SurfaceKind::Gravel => Coat { over, ..Coat::plain(GRAVEL.times(1.0 + 0.20 * wear)) },
                        _ => {
                            // Mown, and wild further out, where it has to look like the grid.
                            let point = on_ground(track, &self.frames[station], offset).0;
                            let bare = self.bare[station][side] - self.edge(track, station, side);
                            let wild = smooth_step(0.55 * bare, bare, from_edge);
                            let finish = GRASS.times(1.04).mixed(meadow(track, point), wild);
                            let over = if edge.is_some() {
                                over
                            } else if self.paved > 0.0 {
                                (Material::Paving, self.paving_at(offset.abs()))
                            } else {
                                (Material::Dirt, FLOOR * self.canopy.floor_at(point.x, point.y))
                            };
                            Coat { finish, place: [along, 1.0 - wild], over }
                        }
                    }
                };
                self.band(track, i, side, (start, end), coat_at, builder);
            }
        }
    }
}

/// Where one kind of ground wears into the next: `share` of a material lies over it at `from`, and none at `to`. Both are
/// from the asphalt's edge, and either one may be the outer one.
struct Edge {
    from: f64,
    to: f64,
    material: Material,
    share: f64,
}

impl Edge {
    fn holds(&self, from_edge: f64) -> bool {
        from_edge > self.from.min(self.to) && from_edge < self.from.max(self.to)
    }

    fn share_at(&self, from_edge: f64) -> f64 {
        self.share * clamp((self.to - from_edge) / (self.to - self.from), 0.0, 1.0)
    }
}

/// What lies on ground of one kind next to another kind, how much, and how far it goes in m.
fn spilt(on: SurfaceKind, from: SurfaceKind) -> Option<(Material, f64, f64)> {
    match (on, from) {
        // Wheels wear the grass away beside the road and behind a kerb.
        (SurfaceKind::Grass, SurfaceKind::Gravel) => Some((Material::Gravel, 0.75, 1.1)),
        (SurfaceKind::Grass, SurfaceKind::Grass) => None,
        (SurfaceKind::Grass, _) => Some((Material::Dirt, 0.85, 0.9)),
        (SurfaceKind::Gravel, SurfaceKind::Grass) => Some((Material::Dirt, 0.5, 1.0)),
        (SurfaceKind::Asphalt | SurfaceKind::RunOff, SurfaceKind::Gravel) => Some((Material::Gravel, 0.55, 1.0)),
        (SurfaceKind::Asphalt | SurfaceKind::RunOff, SurfaceKind::Grass) => Some((Material::Dirt, 0.45, 0.5)),
        _ => None,
    }
}

/// All edges between the bands, in no order. They don't overlap.
fn edges(bands: &[Band]) -> Vec<Edge> {
    let mut edges = Vec::new();
    for i in 0..bands.len() {
        // The kerb's own edges stay clean, and what is behind the last band is grass.
        let joint = bands[i].end;
        let inner = if i == 0 { SurfaceKind::Kerb } else { bands[i].kind };
        let (outer, outer_end) = if i + 1 < bands.len() { (bands[i + 1].kind, bands[i + 1].end) } else { (SurfaceKind::Grass, f64::INFINITY) };
        if i > 0 {
            if let Some((material, share, reach)) = spilt(inner, outer) {
                let reach = reach.min(0.45 * (joint - bands[i - 1].end));
                edges.push(Edge { from: joint, to: joint - reach, material, share });
            }
        }
        if let Some((material, share, reach)) = spilt(outer, inner) {
            let reach = reach.min(0.45 * (outer_end - joint));
            edges.push(Edge { from: joint, to: joint + reach, material, share });
        }
    }
    edges.retain(|edge| (edge.to - edge.from).abs() > 0.1);
    edges
}

/// The points across a verge, up to the first one that isn't before `furthest`.
fn stops(bands: &[Band], edges: &[Edge], furthest: f64) -> Vec<f64> {
    let mut fixed: Vec<f64> = bands.iter().map(|band| band.end).collect();
    for edge in edges {
        fixed.push(edge.to);
    }
    let first = bands[0].end;
    let mut stops = fixed.clone();
    let last = ACROSS[ACROSS.len() - 1];
    let mut next = 0;
    loop {
        let stop = if next < ACROSS.len() { ACROSS[next] } else { last + FURTHER * (next + 1 - ACROSS.len()) as f64 };
        if stop > first && fixed.iter().all(|other| (other - stop).abs() > 0.2) {
            stops.push(stop);
        }
        if stop >= furthest {
            break;
        }
        next += 1;
    }
    stops.sort_unstable_by(|a, b| a.total_cmp(b));
    // Bands without a width.
    stops.dedup_by(|a, b| *a - *b < 1e-6);
    stops
}

fn kind_at(bands: &[Band], from_edge: f64) -> SurfaceKind {
    bands.iter().find(|band| from_edge < band.end).map_or(SurfaceKind::Grass, |band| band.kind)
}

/// As far apart as two stations may be, so that the ground between them is nearly flat.
fn longest(track: &Parts, from: f64, to: f64) -> f64 {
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
fn bands(track: &Parts, segment: usize, distance: f64, side: usize) -> Vec<Band> {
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
fn bare_from(track: &Parts, at: &Frame, side: usize) -> f64 {
    let piece = &track.lay.line.pieces[at.segment];
    let distance = at.segment as f64 * track.lay.line.step + at.past;
    let beside = piece.run[side].value(at.past).max(track.lay.strips_end(at.segment, distance, side));
    (piece.width[side].value(at.past) + beside) * at.level
}

/// A point of the ground and its normal. `offset` is along the surface.
pub(super) fn on_ground(track: &Parts, at: &Frame, offset: f64) -> (Vec3, Vec3) {
    let across = offset * at.level;
    let lie = track.lay.lie(at, across);
    let (x, y) = at.point(across);
    (vec3(x, y, lie.height), lie.normal())
}

/// The land's grass, whose colour changes slowly. Outside the grid it is the same everywhere.
fn meadow(track: &Parts, point: Vec3) -> Finish {
    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    let inside = (point.x - land.x).min(point.y - land.y).min(end_x - point.x).min(end_y - point.y);
    let share = 0.65 * noise(point.x, point.y, 90.0, 5) + 0.35 * noise(point.x, point.y, 47.0, 6);
    GRASS.mixed(MEADOW, blend(0.5, share, smooth_step(0.0, 120.0, inside)))
}

fn paving_beside(paved: f64, offset: f64) -> f64 {
    1.0 - smooth_step(paved - WORN, paved + WORN, offset)
}

/// How much paving lies on the land at a place, so far from the centreline: beside the road, and on a quay near it.
pub(super) fn paving(paved: f64, shores: &[Shore], offset: f64, x: f64, y: f64) -> f64 {
    let quay = 1.0 - smooth_step(QUAY - WORN, QUAY + WORN, inland(shores, x, y));
    paving_beside(paved, offset).max(quay * (1.0 - smooth_step(HARBOUR - WORN, HARBOUR + WORN, offset)))
}

/// The grid of the land, without the cells that touch anything else.
pub(super) fn land(track: &Parts, stations: &Stations, pieces: &mut Vec<Piece>) {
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

    let vertex_at = |x: f64, y: f64, height: Option<f64>, builder: &mut Builder| {
        let lie = land.at(x, y);
        let point = vec3(x, y, height.unwrap_or(lie.height));
        let finish = meadow(track, point).seeing(stations.canopy.open_at(x, y));
        let over = if stations.paved > 0.0 {
            let offset = line.search(x, y).across.abs();
            (Material::Paving, paving(stations.paved, &stations.shores, offset, x, y))
        } else {
            (Material::Dirt, FLOOR * stations.canopy.floor_at(x, y))
        };
        builder.coated(point, vec3(-lie.x, -lie.y, 1.0).normalized_or(UP), Coat { finish, place: [0.0; 2], over })
    };
    let vertex = |x: f64, y: f64, builder: &mut Builder| vertex_at(x, y, None, builder);

    // On a hillside a cell bends too much for two triangles.
    let mut is_bent = vec![false; columns * rows];
    for row in 0..rows {
        for column in 0..columns {
            is_bent[row * columns + column] = bend(land, corner(column, row)) > MOST_BEND;
        }
    }
    let bends = |column: usize, row: usize| column < columns && row < rows && is_bent[row * columns + column];
    // Below trees, the light changes within a cell.
    let is_shaded = |column: usize, row: usize| {
        let (x, y) = corner(column, row);
        // As fine as the canopy itself, so that no small tree on its own is missed.
        let steps = (land.cell / canopy::CELL).ceil() as usize;
        (0..(steps + 1) * (steps + 1)).any(|i| {
            let (across, along) = ((i % (steps + 1)) as f64 / steps as f64, (i / (steps + 1)) as f64 / steps as f64);
            stations.canopy.open_at(x + across * land.cell, y + along * land.cell) < 0.97
        })
    };
    let finer = |column: usize, row: usize, builder: &mut Builder| {
        let (x, y) = corner(column, row);
        let height = |across: f64, along: f64| land.at(x + across * land.cell, y + along * land.cell).height;
        // An edge follows the ground only between two cells that bend, since both are split. Any other one goes straight from
        // corner to corner, as the edge of a cell in one piece does.
        let is_curved = |next: usize, row_of_next: usize| bends(column, row) && bends(next, row_of_next);
        let (before, after) = (is_curved(column.wrapping_sub(1), row), is_curved(column + 1, row));
        let (below, above) = (is_curved(column, row.wrapping_sub(1)), is_curved(column, row + 1));
        let mut points = [[0; FINER + 1]; FINER + 1];
        for j in 0..FINER + 1 {
            for i in 0..FINER + 1 {
                let (across, along) = (i as f64 / FINER as f64, j as f64 / FINER as f64);
                let straight = if (j == 0 && !below) || (j == FINER && !above) {
                    Some(blend(height(0.0, along), height(1.0, along), across))
                } else if (i == 0 && !before) || (i == FINER && !after) {
                    Some(blend(height(across, 0.0), height(across, 1.0), along))
                } else {
                    None
                };
                points[j][i] = vertex_at(x + across * land.cell, y + along * land.cell, straight, builder);
            }
        }
        for j in 0..FINER {
            for i in 0..FINER {
                builder.quad(points[j][i], points[j][i + 1], points[j + 1][i + 1], points[j + 1][i]);
            }
        }
    };
    for first_row in (0..rows).step_by(BLOCK) {
        for first_column in (0..columns).step_by(BLOCK) {
            let mut builder = Builder::new();
            for row in first_row..(first_row + BLOCK).min(rows) {
                for column in first_column..(first_column + BLOCK).min(columns) {
                    if !is_free(column, row) {
                        continue;
                    }
                    if bends(column, row) || is_shaded(column, row) {
                        finer(column, row, &mut builder);
                    } else {
                        let ((x, y), (end_x, end_y)) = (corner(column, row), corner(column + 1, row + 1));
                        let a = vertex(x, y, &mut builder);
                        let b = vertex(end_x, y, &mut builder);
                        let c = vertex(end_x, end_y, &mut builder);
                        let d = vertex(x, end_y, &mut builder);
                        builder.quad(a, b, c, d);
                    }
                }
            }
            builder.cut(&stations.shores);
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
    builder.cut(&stations.shores);
    builder.finish_flat(pieces);
}

/// The land goes on for so many m beyond the grid.
pub(super) const HORIZON: f64 = 6000.0;

/// A cell of the grid may be so far from the land in m, or else it is split into `FINER` by `FINER`.
const MOST_BEND: f64 = 0.06;

/// How far the land is from a flat cell over it in m, at the middles of its sides and its own.
fn bend(land: &Land, (x, y): (f64, f64)) -> f64 {
    let height = |across: f64, along: f64| land.at(x + across * land.cell, y + along * land.cell).height;
    let corners = [height(0.0, 0.0), height(1.0, 0.0), height(0.0, 1.0), height(1.0, 1.0)];
    let mut most: f64 = 0.0;
    for (across, along) in [(0.5, 0.0), (0.5, 1.0), (0.0, 0.5), (1.0, 0.5), (0.5, 0.5)] {
        let flat = blend(blend(corners[0], corners[1], across), blend(corners[2], corners[3], across), along);
        most = most.max((height(across, along) - flat).abs());
    }
    // One side of the two triangles goes through the middle, from the first corner to the last.
    most.max(0.25 * (corners[0] + corners[3] - corners[1] - corners[2]).abs())
}

/// Grass under everything, so that a gap of a hair between two parts of the ground doesn't show the sky.
pub(super) fn undercoat(track: &Parts, shores: &[Shore], pieces: &mut Vec<Piece>) {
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
    builder.cut(shores);
    builder.finish_flat(pieces);
}
