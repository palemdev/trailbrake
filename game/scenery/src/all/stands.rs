//! Grandstands with people in them, and the pit building.

use super::Piece;
use super::build::{Builder, chance};
use super::furniture::{BAND, CONCRETE, DARK, FOOT, STEEL, WHITE, axes};
use super::ground::on_ground;
use super::names;
use super::plots::Plot;
use super::scene::{Scene, value_at};
use super::sheet;
use super::terraces::Slab;
use math::{UP, Vec3, blend, vec3};
use tb_types::{Finish, Material};
use track::parts::{Parts, SIGNS, Stand};

/// Rows that meet are one stand, as when it goes on past the start line.
fn joined(track: &Parts) -> Vec<Stand> {
    let whole = track.lay.line.length;
    let mut stands = track.stands.to_vec();
    let mut i = 0;
    while i < stands.len() {
        let stand = stands[i];
        let end = stand.range.from + stand.range.reach;
        let mut next = None;
        for (j, other) in stands.iter().enumerate() {
            let is_alike = (other.side, other.offset) == (stand.side, stand.offset)
                && (other.depth, other.height) == (stand.depth, stand.height);
            let gap = other.range.from - if end >= whole - 1.0 { end - whole } else { end };
            let is_near = gap > -0.01 && gap < 1.0 && stand.range.reach + gap + other.range.reach <= whole;
            if j != i && is_alike && is_near {
                next = Some((j, gap));
            }
        }
        match next {
            Some((j, gap)) => {
                stands[i].range.reach += gap + stands[j].range.reach;
                stands.remove(j);
                // Those before `i` may go on in it now.
                i = 0;
            }
            None => i += 1,
        }
    }
    stands
}

/// A stand or a building along the track, with its own axes.
struct Site<'a> {
    track: &'a Parts<'a>,
    from: f64,
    offset: f64,
    side: usize,
}

impl Site<'_> {
    /// `along` is from its beginning, `outward` from its front, and `up` from the ground there.
    fn point(&self, along: f64, outward: f64, up: f64) -> Vec3 {
        let at = self.track.lay.line.frame_at(self.from + along);
        let sign = SIGNS[self.side];
        on_ground(self.track, &at, sign * self.offset).0 + axes(&at).1 * (sign * outward) + UP * up
    }

    /// A face from one place along to another, and from `a` to `b`, which are `outward` and `up`. It looks to the track or
    /// up on that way.
    fn strip(&self, from: f64, to: f64, a: (f64, f64), b: (f64, f64), finish: Finish, builder: &mut Builder) {
        let corners = [self.point(from, a.0, a.1), self.point(to, a.0, a.1), self.point(to, b.0, b.1), self.point(from, b.0, b.1)];
        self.face(corners, finish, builder);
    }

    /// Counterclockwise as seen from the track, if this is on its left.
    fn face(&self, mut corners: [Vec3; 4], finish: Finish, builder: &mut Builder) {
        if self.side == 1 {
            corners.reverse();
        }
        builder.face(&corners, finish);
    }

    /// A face across, which looks back along the track, or ahead.
    fn end(&self, along: f64, outline: &[(f64, f64)], is_ahead: bool, finish: Finish, builder: &mut Builder) {
        let mut corners: Vec<Vec3> = outline.iter().map(|&(out, up)| self.point(along, out, up)).collect();
        if (self.side == 0) != is_ahead {
            corners.reverse();
        }
        builder.face(&corners, finish);
    }

    fn bar(&self, a: [f64; 3], b: [f64; 3], thick: f64, finish: Finish, builder: &mut Builder) {
        builder.bar(self.point(a[0], a[1], a[2]), self.point(b[0], b[1], b[2]), thick, finish);
    }

    /// A picture of the sheet that looks to the track, upright but for how much its top leans `back`.
    fn show(&self, part: sheet::Part, from: f64, to: f64, foot: (f64, f64), high: f64, back: f64, look: (f64, f64), builder: &mut Builder) {
        sheet::show(part, self.corners(from, to, foot, high, back), look.0, look.1, builder);
    }

    fn corners(&self, from: f64, to: f64, foot: (f64, f64), high: f64, back: f64) -> [Vec3; 4] {
        let (from, to) = if self.side == 0 { (from, to) } else { (to, from) };
        let top = (foot.0 + back, foot.1 + high);
        [(from, foot), (to, foot), (to, top), (from, top)].map(|(along, (out, up))| self.point(along, out, up))
    }
}

/// The ground below all of them, in short parts, as they go round bends and up hills with the road.
pub(super) fn slabs(track: &Parts) -> Vec<Slab> {
    const LONG: f64 = 5.0;
    let mut slabs = Vec::new();
    for stand in joined(track) {
        let site = Site { track, from: stand.range.from, offset: stand.offset, side: stand.side };
        let count = (stand.range.reach / LONG).ceil().max(1.0) as usize;
        let along = |i: usize| stand.range.reach * i as f64 / count as f64;
        for i in 0..count {
            let (from, to) = (site.point(along(i), 0.0, 0.0), site.point(along(i + 1), 0.0, 0.0));
            let back = site.point(0.5 * (along(i) + along(i + 1)), stand.depth, 0.0) - site.point(0.5 * (along(i) + along(i + 1)), 0.0, 0.0);
            let half = vec3(0.5 * (to.x - from.x), 0.5 * (to.y - from.y), 0.0);
            let plot = Plot { middle: (from + to) * 0.5 + back * 0.5, sides: [half, back * 0.5] };
            slabs.push(Slab { plot, tilt: 0.5 * (to.z - from.z) / half.length().max(0.01), deep: FOOT });
        }
    }
    slabs
}

pub(super) fn stands(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    let whole = track.lay.line.length;
    for (number, stand) in joined(track).iter().enumerate() {
        let site = Site { track, from: stand.range.from, offset: stand.offset, side: stand.side };
        let middle = track.lay.line.wrapped(stand.range.from + 0.5 * stand.range.reach);
        match value_at(&scene.pits, middle, stand.side, whole) {
            Some(floors) => pits(&site, stand, floors as usize, &scene.name, pieces),
            None => seats(&site, stand, number as u64, pieces),
        }
    }
}

/// How wide the stairs are in m, and how many rows of eight seats are between them.
const STAIRS: f64 = 1.3;
const BLOCKS: usize = 4;
/// From one frame of the roof to the next, in m.
const FRAMES: f64 = 9.0;
const RAILING: Finish = Finish::new(Material::Steel, [0.45, 0.46, 0.47]);

/// Steps with people on them, under a roof.
fn seats(site: &Site, stand: &Stand, number: u64, pieces: &mut Vec<Piece>) {
    let (reach, depth, height) = (stand.range.reach, stand.depth, stand.height);
    if reach < 2.0 * STAIRS {
        return;
    }
    let rows = ((depth / 1.05).round() as usize).max(2).min(18);
    // The lowest row is above the wall in front.
    let front = 1.2f64.min(0.4 * height);
    let (tread, rise) = (depth / rows as f64, (height - front) / rows as f64);
    let units = (reach / (STAIRS + BLOCKS as f64 * sheet::SITS)).round().max(1.0) as usize;
    let unit = reach / units as f64;
    let block = (unit - STAIRS) / BLOCKS as f64;
    let top = height + 3.4;
    // How much of the sky a row sees from under the roof.
    let open = |row: usize| 0.75 - 0.40 * row as f64 / rows as f64;
    for i in 0..units {
        let (mut builder, mut people) = (Builder::new(), Builder::new());
        let start = i as f64 * unit;
        for part in 0..BLOCKS {
            let from = start + STAIRS + part as f64 * block;
            for row in 0..rows {
                let seed = (i * BLOCKS + part) as i64;
                let dice = |use_of: u64| chance(seed, row as i64, 20 + 8 * number + use_of);
                let picture = sheet::seats((dice(0) * 5.0) as usize, 0, 8);
                let picture = if dice(1) < 0.5 { picture } else { picture.mirrored() };
                let foot = ((row as f64 + 0.55) * tread, front + row as f64 * rise);
                site.show(picture, from, from + block, foot, sheet::height_of(block), 0.12, (open(row), 0.85 + 0.3 * dice(2)), &mut people);
            }
        }
        for (from, to, is_stairs) in [(start, start + STAIRS, true), (start + STAIRS, start + 0.5 * (unit + STAIRS), false), (start + 0.5 * (unit + STAIRS), start + unit, false)] {
            site.strip(from, to, (0.0, -FOOT), (0.0, front), BAND, &mut builder);
            let finish = if is_stairs { CONCRETE.times(1.35) } else { CONCRETE.times(0.8) };
            // Stairs have two steps for each row.
            let steps = if is_stairs { 2 } else { 1 };
            for step in 0..rows * steps {
                let row = step / steps;
                let (deep, high) = (tread / steps as f64, rise / steps as f64);
                let (out, up) = (step as f64 * deep, front + step as f64 * high);
                site.strip(from, to, (out, up), (out + deep, up), finish.seeing(0.8 * open(row)), &mut builder);
                site.strip(from, to, (out + deep, up), (out + deep, up + high), finish.seeing(0.6 * open(row)), &mut builder);
            }
            // The back, then the roof from above, its edge and from below.
            site.strip(from, to, (depth, top), (depth, -FOOT), STEEL, &mut builder);
            site.strip(from, to, (0.12 * depth, top + 0.9), (depth + 0.4, top), WHITE, &mut builder);
            site.strip(from, to, (0.12 * depth, top + 0.55), (0.12 * depth, top + 0.9), BAND, &mut builder);
            site.strip(from, to, (depth + 0.4, top - 0.3), (0.12 * depth, top + 0.55), CONCRETE.seeing(0.6), &mut builder);
            // In front of the lowest row.
            for up in [0.55, 1.05] {
                site.bar([from, 0.08, front + up], [to, 0.08, front + up], 0.025, RAILING, &mut builder);
            }
        }
        for post in 0..BLOCKS {
            let along = start + unit * post as f64 / BLOCKS as f64;
            site.bar([along, 0.08, front], [along, 0.08, front + 1.05], 0.025, RAILING, &mut builder);
        }
        let frames = (unit / FRAMES).round().max(1.0) as usize;
        for frame in 0..frames {
            // Upright behind the people, then out to the roof's edge, with a brace below.
            let along = start + unit * (frame as f64 + 0.03) / frames as f64;
            let finish = WHITE.times(0.8).seeing(0.6);
            let back = depth - 0.35;
            site.bar([along, back, height - 0.2], [along, back, top - 0.3], 0.16, finish, &mut builder);
            site.bar([along, back, top - 0.45], [along, 0.13 * depth, top + 0.35], 0.13, finish, &mut builder);
            site.bar([along, back, height + 0.6], [along, 0.55 * depth, top - 0.10], 0.08, finish, &mut builder);
        }
        // Both ends are closed below the seats.
        for (along, is_first, is_ahead) in [(0.0, i == 0, false), (reach, i + 1 == units, true)] {
            if is_first {
                let inner = depth - tread;
                let below = [(0.0, -FOOT), (depth, -FOOT), (depth, height), (inner, height), (0.0, front)];
                let above = [(inner, height), (depth, height), (depth, top), (inner, top)];
                site.end(along, &below, is_ahead, CONCRETE, &mut builder);
                site.end(along, &above, is_ahead, CONCRETE, &mut builder);
            }
        }
        builder.finish(pieces);
        people.finish_sheet(pieces);
    }
}

// ---- The pit building ------------------------------------------------------------------------

/// One garage, in m along the track.
const GARAGE: f64 = 6.0;
const PILLAR: f64 = 0.45;
/// Of a garage's opening, and from one floor to the next.
const DOOR: f64 = 3.0;
const FLOOR: f64 = 3.7;
/// How far the balcony comes out.
const BALCONY: f64 = 1.5;
const PLASTER: Finish = Finish::new(Material::Plain, [0.62, 0.62, 0.60]);
const SHUTTER: Finish = Finish::new(Material::Steel, [0.34, 0.36, 0.38]);
const PANE: Finish = Finish::new(Material::Glass, [0.030, 0.040, 0.048]);
/// Of the teams, over their doors.
const TEAMS: [[f64; 3]; 6] = [[0.02, 0.09, 0.50], [0.60, 0.016, 0.02], [0.01, 0.17, 0.06], [0.72, 0.50, 0.02], [0.03, 0.03, 0.035], [0.72, 0.13, 0.01]];

/// Of those who stand, the ones who may be on the balcony: the first one, and how many.
const GUESTS: [(usize, usize); 6] = [(5, 3), (5, 1), (6, 2), (2, 2), (7, 1), (5, 2)];

/// Garages below, and glass with a balcony above.
fn pits(site: &Site, stand: &Stand, floors: usize, name: &str, pieces: &mut Vec<Piece>) {
    let (reach, depth) = (stand.range.reach, stand.depth);
    let count = (reach / GARAGE).round().max(1.0) as usize;
    let wide = reach / count as f64;
    let top = FLOOR * floors as f64;
    for i in 0..count {
        let (mut builder, mut people, mut sign) = (Builder::new(), Builder::new(), Builder::new());
        let (from, to) = (i as f64 * wide, (i + 1) as f64 * wide);
        let (left, right) = (from + PILLAR, to - PILLAR);
        let dice = |use_of: u64| chance(i as i64, use_of as i64, 90);
        let [red, green, blue] = TEAMS[i / 2 % TEAMS.len()];
        let team = Finish::new(Material::Plain, [red, green, blue]);
        site.strip(from, left, (0.0, -FOOT), (0.0, DOOR), PLASTER, &mut builder);
        site.strip(right, to, (0.0, -FOOT), (0.0, DOOR), PLASTER, &mut builder);
        site.strip(from, to, (0.0, DOOR), (0.0, FLOOR), PLASTER, &mut builder);
        site.strip(left, right, (-0.02, DOOR + 0.08), (-0.02, FLOOR - 0.08), team, &mut builder);
        if dice(0) < 0.3 {
            site.strip(left, right, (0.12, -FOOT), (0.12, DOOR), SHUTTER.seeing(0.6), &mut builder);
        } else {
            // It gets darker towards its back, where the team's colour is on the wall.
            let deep = 0.55 * depth;
            site.strip(left, right, (0.0, 0.02), (deep, 0.02), CONCRETE.seeing(0.25), &mut builder);
            site.strip(left, right, (deep, 0.0), (deep, 1.2), team.seeing(0.12), &mut builder);
            site.strip(left, right, (deep, 1.2), (deep, DOOR), PLASTER.seeing(0.12), &mut builder);
            site.strip(left, right, (deep, DOOR), (0.0, DOOR), PLASTER.seeing(0.15), &mut builder);
            let outline = [(0.0, 0.0), (deep, 0.0), (deep, DOOR), (0.0, DOOR)];
            site.end(left, &outline, true, PLASTER.seeing(0.15), &mut builder);
            site.end(right, &outline, false, PLASTER.seeing(0.15), &mut builder);
            // A mechanic or two in front of it.
            if dice(1) < 0.7 {
                let at = blend(left + 0.6, right - 1.4, dice(2));
                stand_there(site, if dice(3) < 0.5 { 3 } else { 6 }, 1, at, (1.0, 0.0), 0.7, &mut people);
            }
        }
        if i % 2 == 0 {
            let middle = to;
            let corners = site.corners(middle - 1.12, middle + 1.12, (-0.04, FLOOR - 0.63), 0.56, 0.0);
            names::show(i / 2, name, corners, 1.0, 1.0, &mut sign);
        }
        for floor in 1..floors {
            let low = FLOOR * floor as f64;
            slab(site, from, to, -BALCONY, low, 0.22, &mut builder);
            site.strip(from, to, (0.0, low), (0.0, low + 0.25), PLASTER, &mut builder);
            site.strip(from, to, (0.05, low + 0.25), (0.05, low + FLOOR - 0.5), PANE.seeing(0.8), &mut builder);
            site.strip(from, to, (0.0, low + FLOOR - 0.5), (0.0, low + FLOOR), PLASTER, &mut builder);
            for frame in 0..4 {
                let along = from + wide * frame as f64 / 4.0;
                site.bar([along, 0.02, low + 0.25], [along, 0.02, low + FLOOR - 0.5], 0.04, WHITE, &mut builder);
                site.bar([along, 0.05 - BALCONY, low], [along, 0.05 - BALCONY, low + 1.05], 0.02, RAILING, &mut builder);
            }
            for up in [0.35, 0.70, 1.05] {
                site.bar([from, 0.05 - BALCONY, low + up], [to, 0.05 - BALCONY, low + up], if up > 1.0 { 0.03 } else { 0.012 }, RAILING, &mut builder);
            }
            for group in 0..2 {
                if dice(4 + group) < 0.65 {
                    let at = from + (0.5 * group as f64 + 0.05 + 0.1 * dice(6 + group)) * wide;
                    let (first, count) = GUESTS[(dice(8 + group) * GUESTS.len() as f64) as usize % GUESTS.len()];
                    stand_there(site, first, count, at, (-1.1 + 0.5 * dice(10 + group), low), 0.85, &mut people);
                }
            }
        }
        slab(site, from, to, -BALCONY - 0.3, top, 0.35, &mut builder);
        site.strip(from, to, (0.0, top), (depth, top), CONCRETE, &mut builder);
        site.strip(from, to, (depth, top), (depth, -FOOT), PLASTER, &mut builder);
        for (along, is_there, is_ahead) in [(0.0, i == 0, false), (reach, i + 1 == count, true)] {
            if is_there {
                site.end(along, &[(0.0, -FOOT), (depth, -FOOT), (depth, top), (0.0, top)], is_ahead, PLASTER, &mut builder);
            }
        }
        builder.finish(pieces);
        let from = pieces.len();
        sign.finish_sheet(pieces);
        super::mark(pieces, from, super::Part::STANDS, false);
        people.finish_sheet(pieces);
    }
    // Race control, on the roof of the first two garages.
    let mut builder = Builder::new();
    let (to, back, high) = (2.0 * wide, 0.7 * depth, 2.9);
    site.strip(0.0, to, (0.0, top), (0.0, top + 0.8), PLASTER, &mut builder);
    site.strip(0.0, to, (0.0, top + 0.8), (0.0, top + high - 0.3), PANE, &mut builder);
    site.strip(0.0, to, (0.0, top + high - 0.3), (0.0, top + high), DARK, &mut builder);
    site.strip(0.0, to, (0.0, top + high), (back, top + high), CONCRETE, &mut builder);
    site.strip(0.0, to, (back, top + high), (back, top), PLASTER, &mut builder);
    for (along, is_ahead) in [(0.0, false), (to, true)] {
        site.end(along, &[(0.0, top), (back, top), (back, top + 0.8), (0.0, top + 0.8)], is_ahead, PLASTER, &mut builder);
        site.end(along, &[(0.0, top + 0.8), (back, top + 0.8), (back, top + high - 0.3), (0.0, top + high - 0.3)], is_ahead, PANE, &mut builder);
        site.end(along, &[(0.0, top + high - 0.3), (back, top + high - 0.3), (back, top + high), (0.0, top + high)], is_ahead, DARK, &mut builder);
    }
    builder.finish(pieces);
}

/// A floor that comes out of the front, `thick` and with its upper side at `up`.
fn slab(site: &Site, from: f64, to: f64, out: f64, up: f64, thick: f64, builder: &mut Builder) {
    site.strip(from, to, (0.0, up - thick), (out, up - thick), PLASTER.seeing(0.4), builder);
    site.strip(from, to, (out, up - thick), (out, up), WHITE, builder);
    site.strip(from, to, (out, up), (0.0, up), PLASTER, builder);
}

/// Some of the people who stand, from the `first` one on.
fn stand_there(site: &Site, first: usize, count: usize, at: f64, foot: (f64, f64), open: f64, builder: &mut Builder) {
    let long = sheet::STANDS / 8.0 * count as f64;
    site.show(sheet::standing(first, count), at, at + long, foot, sheet::height_of(sheet::STANDS), 0.0, (open, 1.0), builder);
}
