//! The walls beside the track, in what they are made of, and the fences on them. Their faces are where a car touches them.

use super::{Part as Kind, Piece};
use super::build::{Builder, SHADE, chance};
use super::furniture::{BAND, CONCRETE, FOOT, ORANGE, axes};
use super::ground::{Stations, on_ground};
use super::scene::{Barrier, Scene, value_at};
use math::{UP, Vec3, blend, vec3};
use tb_types::{Finish, Material};
use track::parts::{Parts, SIGNS, Wall};

/// How thick a wall looks from above. What stops a car is thicker, on the far side.
const TOP: f64 = 0.45;
/// Steel that nobody painted.
const ZINC: Finish = Finish::new(Material::Steel, [0.36, 0.38, 0.40]);
const POST: Finish = Finish::new(Material::Steel, [0.24, 0.25, 0.27]);
const WIRE: Finish = Finish::new(Material::Net, [0.30, 0.31, 0.32]);
const TYRE: Finish = Finish::new(Material::Rubber, [0.022, 0.022, 0.024]);
const PAINTED: Finish = Finish::new(Material::Rubber, [0.62, 0.62, 0.60]);
/// Between two posts, in m.
const POSTS: f64 = 4.0;
/// How far the top of a fence leans over to the track, and how much of its height that part has, in m.
const LEAN: (f64, f64) = (0.45, 0.6);

/// How far their shade lies above the ground, in m. Its mesh may be 35 mm off on a verge, but hardly ever is. Higher up, the
/// shade would end in a line across the boards.
const SHADE_ABOVE: f64 = 0.025;

/// The wall of one side between two stations.
struct Part<'a> {
    wall: &'a Wall,
    side: usize,
    /// Of both ends.
    distances: [f64; 2],
    /// Past the wall's start.
    past: [f64; 2],
    /// The ground at its face.
    feet: [Vec3; 2],
    outward: [Vec3; 2],
    tops: [f64; 2],
    /// The ground before its face, at the places of `SHADE`.
    before: [[Vec3; 2]; SHADE.len()],
}

impl Part<'_> {
    /// Along its face, in m.
    fn reach(&self) -> f64 {
        (self.point(1, 0.0, 0.0) - self.point(0, 0.0, 0.0)).length()
    }

    /// `further` is from the face, away from the track, and `up` from the ground.
    fn point(&self, end: usize, further: f64, up: f64) -> Vec3 {
        self.feet[end] + self.outward[end] * further + UP * up
    }

    /// The same at a share of the way from one end to the other.
    fn between(&self, share: f64, further: f64, up: f64) -> Vec3 {
        let (one, two) = (self.point(0, further, up), self.point(1, further, up));
        one + (two - one) * share
    }

    /// A face all along, from `a` to `b`, which are each `further` and `up` at both ends. It looks to the track on the way up.
    fn strip(&self, a: [(f64, f64); 2], b: [(f64, f64); 2], places: [[f64; 2]; 2], finish: Finish, builder: &mut Builder) {
        let low = [0, 1].map(|end| self.point(end, a[end].0, a[end].1));
        let high = [0, 1].map(|end| self.point(end, b[end].0, b[end].1));
        let at = |end: usize, row: usize| [self.distances[end], places[row][end]];
        if self.side == 0 {
            builder.face_at(&[low[0], low[1], high[1], high[0]], &[at(0, 0), at(1, 0), at(1, 1), at(0, 1)], finish);
        } else {
            builder.face_at(&[low[1], low[0], high[0], high[1]], &[at(1, 0), at(0, 0), at(0, 1), at(1, 1)], finish);
        }
    }

    /// At each multiple of `apart` in between, its share of the way.
    fn marks(&self, apart: f64) -> Vec<(i64, f64)> {
        let [from, to] = self.distances;
        let (first, last) = ((from / apart).ceil() as i64, (to / apart).ceil() as i64);
        (first..last).map(|number| (number, (number as f64 * apart - from) / (to - from))).collect()
    }
}

fn part<'a>(track: &'a Parts, stations: &Stations, i: usize, side: usize) -> Option<Part<'a>> {
    let line = &track.lay.line;
    let distances = [stations.distance(i), stations.distance(i + 1)];
    let middle = 0.5 * (distances[0] + distances[1]);
    // From the wall's start in the middle, so that both ends are on the same wall.
    let wall = track.walls.at(line.split(middle).0, middle, side, line.length)?;
    let past = distances.map(|distance| {
        (wall.range.past(middle, line.length) + distance - middle).max(0.0).min(wall.range.reach)
    });
    let sign = SIGNS[side];
    let frames = [stations.frame(i), stations.frame(i + 1)];
    let before = SHADE.map(|(away, _)| [0, 1].map(|end| on_ground(track, frames[end], sign * (wall.offset_at(past[end]).0 - away)).0));
    Some(Part {
        wall,
        side,
        distances,
        past,
        feet: [0, 1].map(|end| on_ground(track, frames[end], sign * wall.offset_at(past[end]).0).0),
        outward: frames.map(|frame| axes(frame).1 * sign),
        tops: past.map(|past| wall.height_at(past)),
        before,
    })
}

/// `free` is from where on along each wall the next tyres have room, in m from the first station on. It is kept from one
/// call to the next.
pub(super) fn walls(track: &Parts, scene: &Scene, stations: &Stations, (from, to): (usize, usize), free: &mut [f64; 2], pieces: &mut Vec<Piece>) {
    let whole = track.lay.line.length;
    for side in 0..2 {
        let [mut builder, mut tyres, mut posts, mut nets, mut shade] = [(); 5].map(|_| Builder::new());
        let from_piece = pieces.len();
        for i in from..to {
            let Some(part) = part(track, stations, i, side) else {
                free[side] = 0.0;
                continue;
            };
            let middle = 0.5 * (part.distances[0] + part.distances[1]);
            let kind = scene.barrier(middle, side, whole);
            match kind {
                Barrier::Concrete => concrete(&part, 0.0, &mut builder),
                Barrier::Rail => rail(&part, &mut builder),
                Barrier::Tyres => {
                    concrete(&part, BEHIND_TYRES, &mut builder);
                    free[side] = stacks(&part, free[side], room_after(track, scene, stations, i, side), &mut tyres);
                    if tyres.triangles() > MOST_TYRES {
                        std::mem::replace(&mut tyres, Builder::new()).finish(pieces);
                    }
                }
            }
            // From the wall towards the track, the way of the road goes to the left for walls on the left.
            let rows = part.before.map(|[a, b]| if side == 0 { [b, a] } else { [a, b] });
            nets.shade(rows, SHADE_ABOVE);
            shade.shade(rows, SHADE_ABOVE);
            if kind != Barrier::Tyres {
                free[side] = 0.0;
            }
            if kind != Barrier::Rail {
                for end in 0..2 {
                    // Where the next wall is of another kind, one sees the end of this one.
                    let next = if end == 0 { (i + stations.gaps() - 1) % stations.gaps() } else { (i + 1) % stations.gaps() };
                    let next = 0.5 * (stations.distance(next) + stations.distance(next + 1));
                    let is_last = if end == 0 {
                        part.wall.before.is_none() && part.past[0] < 0.03
                    } else {
                        part.wall.after.is_none() && part.past[1] > part.wall.range.reach - 0.03
                    };
                    let is_last = is_last && !part.wall.range.is_whole(whole);
                    if is_last || scene.barrier(next, side, whole) != kind {
                        let behind = if kind == Barrier::Tyres { BEHIND_TYRES } else { 0.0 };
                        cap(&part, end, behind, if is_last { ORANGE } else { CONCRETE }, &mut builder);
                    }
                }
            }
            if let Some(height) = value_at(&scene.fences, middle, side, whole) {
                let behind = if kind == Barrier::Tyres { BEHIND_TYRES + 0.22 } else { 0.22 };
                fence(&part, behind, height, stations.distance(from), &mut posts, &mut nets);
            }
        }
        tyres.finish(pieces);
        super::mark(pieces, from_piece, Kind::TYRES, false);
        let from_piece = pieces.len();
        builder.finish(pieces);
        super::mark(pieces, from_piece, Kind::BARRIERS, false);
        let from_piece = pieces.len();
        posts.finish(pieces);
        nets.finish_net(pieces);
        super::mark(pieces, from_piece, Kind::FENCES, false);
        // The shade at the foot of all these is on the wire's mesh, and is needed without it too.
        let from_piece = pieces.len();
        shade.finish_net(pieces);
        super::mark(pieces, from_piece, Kind::FENCES | Kind::INSTEAD, false);
    }
}

/// `behind` is how far its face is from the wall's.
fn concrete(part: &Part, behind: f64, builder: &mut Builder) {
    let middle = 0.5 * (part.distances[0] + part.distances[1]);
    let shade = 1.0 + 0.10 * (chance((middle / 24.0) as i64, part.side as i64, 7) - 0.5);
    let plain = CONCRETE.times(shade);
    let at = |further: f64, share: f64| part.tops.map(|top| (behind + further, if share < 0.0 { -FOOT } else { top * share }));
    // Only the foot is dirty.
    let (dirty, clean) = ([1.0; 2], [0.0; 2]);
    part.strip(at(0.0, -1.0), at(0.0, 0.70), [dirty, clean], plain, builder);
    part.strip(at(0.0, 0.70), at(0.0, 1.0), [clean, clean], BAND, builder);
    part.strip(at(0.0, 1.0), at(TOP, 1.0), [clean, clean], plain, builder);
    part.strip(at(TOP, 1.0), at(TOP, -1.0), [clean, dirty], plain, builder);
}

/// The face at an end of a wall that doesn't go on.
fn cap(part: &Part, end: usize, behind: f64, finish: Finish, builder: &mut Builder) {
    let top = part.tops[end];
    let mut corners = [(0.0, -FOOT), (TOP, -FOOT), (TOP, top), (0.0, top)].map(|(further, up)| part.point(end, behind + further, up));
    if (part.side == 0) != (end == 1) {
        corners.reverse();
    }
    builder.face(&corners, finish);
}

/// One beam of steel, from its lower edge up: how far it is behind the face, and how high up.
const BEAM: [(f64, f64); 5] = [(0.075, 0.0), (0.0, 0.075), (0.065, 0.16), (0.0, 0.245), (0.075, 0.32)];
const BEAMS: usize = 3;

fn rail(part: &Part, builder: &mut Builder) {
    let line = |further: f64, up: f64| part.tops.map(|top| (further, 0.02 + up * (top - 0.02)));
    // The beams are for a height of 1.
    let high = (1.0 - 0.01 * (BEAMS - 1) as f64) / BEAMS as f64 / BEAM[4].1;
    for beam in 0..BEAMS {
        let low = beam as f64 * (high * BEAM[4].1 + 0.01);
        for i in 1..BEAM.len() {
            let [a, b] = [BEAM[i - 1], BEAM[i]].map(|(further, up)| line(further, low + up * high));
            part.strip(a, b, [[0.0; 2]; 2], ZINC, builder);
        }
    }
    // One sees its back from the other leg of a hairpin and from the air.
    part.strip(line(0.08, 1.0), line(0.08, 0.0), [[0.0; 2]; 2], POST, builder);
    for (_, share) in part.marks(0.5 * POSTS) {
        let top = blend(part.tops[0], part.tops[1], share);
        let foot = part.between(share, 0.16, -FOOT);
        let outward = part.outward[0];
        builder.block(foot, outward.cross(UP) * 0.05, outward * 0.07, top + FOOT + 0.03, POST);
    }
}

/// Of a tyre in m, and how many are above each other.
const RADIUS: f64 = 0.31;
const TYRES: usize = 5;
/// Where the wall behind them begins.
const BEHIND_TYRES: f64 = 2.0 * RADIUS + 0.02;
/// Corners of its half that looks to the track.
const CORNERS: usize = 6;

/// Triangles of tyres in one mesh, after which comes another one, so that those that nobody sees can be left out.
const MOST_TYRES: usize = 3000;

/// How far tyres may reach into the next part, in m. That is 0 if there are none there, and at the end of the lap, where the
/// first ones of all begin.
fn room_after(track: &Parts, scene: &Scene, stations: &Stations, i: usize, side: usize) -> f64 {
    if i + 1 >= stations.gaps() {
        return 0.0;
    }
    let middle = 0.5 * (stations.distance(i + 1) + stations.distance(i + 2));
    if scene.barrier(middle, side, track.lay.line.length) != Barrier::Tyres {
        return 0.0;
    }
    part(track, stations, i + 1, side).map_or(0.0, |next| next.reach())
}

/// Side by side, however short the part is. The first stack begins at `free`, and the result is the same for the next part.
/// The last one may reach over the end by half, but no further than `room`.
fn stacks(part: &Part, free: f64, room: f64, builder: &mut Builder) -> f64 {
    let [from, to] = part.distances;
    let reach = part.reach();
    let count = ((reach - free + room.min(RADIUS)) / (2.0 * RADIUS)).floor().max(0.0) as usize;
    for i in 0..count {
        let share = (free + (2 * i + 1) as f64 * RADIUS) / reach;
        // The wall is a straight line between two stations, and the tyres touch it from behind.
        let foot = part.between(share, RADIUS, 0.0);
        let high = blend(part.tops[0], part.tops[1], share) / TYRES as f64;
        let outward = part.outward[0];
        let along = outward.cross(UP) * if part.side == 0 { 1.0 } else { -1.0 };
        let number = (blend(from, to, share) / (2.0 * RADIUS)) as i64;
        let finish = if number.rem_euclid(12) < 3 { PAINTED } else { TYRE };
        let finish = finish.times(0.85 + 0.3 * chance(number, part.side as i64, 60));
        let direction = |corner: usize| {
            let (sine, cosine) = elementary::sin_cos(std::f64::consts::PI * (corner as f64 / CORNERS as f64 - 0.5));
            along * sine - outward * cosine
        };
        for tyre in 0..TYRES {
            let low = tyre as f64 * high;
            // Its foot and its shoulder are in the shade of those below and above.
            for (radius, up, lean, open) in [(0.86, 0.0, -0.7, 0.30), (1.0, 0.5, 0.0, 1.0)] {
                let next = if up == 0.0 { (1.0, 0.5, 0.0, 1.0) } else { (0.86, 1.0, 0.7, 0.30) };
                let mut row = Vec::with_capacity(2 * CORNERS + 2);
                for corner in 0..CORNERS + 1 {
                    let way = direction(corner);
                    for (radius, up, lean, open) in [(radius, up, lean, open), next] {
                        let point = foot + way * (radius * RADIUS) + UP * (low + up * high);
                        row.push(builder.vertex(point, way + UP * lean, finish.seeing(open)));
                    }
                }
                for corner in 0..CORNERS {
                    let (a, b) = (row[2 * corner], row[2 * corner + 2]);
                    let (c, d) = (row[2 * corner + 3], row[2 * corner + 1]);
                    if part.side == 0 { builder.quad(a, b, c, d) } else { builder.quad(b, a, d, c) }
                }
            }
        }
        // The topmost one from above, with a dark hole.
        let top = foot + UP * (TYRES as f64 * high - 0.01);
        let ring = |by: f64, up: f64| {
            let mut points = Vec::with_capacity(8);
            for i in 0..8 {
                let (sine, cosine) = elementary::sin_cos(std::f64::consts::TAU * i as f64 / 8.0);
                points.push(top + vec3(cosine, sine, 0.0) * (by * RADIUS) + UP * up);
            }
            points
        };
        builder.face(&ring(0.92, 0.0), finish);
        builder.face(&ring(0.55, 0.006), TYRE.times(0.4).seeing(0.2));
    }
    free + count as f64 * 2.0 * RADIUS - reach
}

/// The pattern of the wire repeats after so many m along the fence, as `net` in `backend/shaders/light.glsl` draws it.
const PATTERN: f64 = 0.055 * 1.41421;

/// `behind` is where it stands, from the wall's face. `start` is a distance before it on the same mesh, from which the wire
/// is measured: a card's numbers are too coarse for wire at 4 km.
fn fence(part: &Part, behind: f64, height: f64, start: f64, posts: &mut Builder, nets: &mut Builder) {
    let knee = height - LEAN.1;
    let start = (start / PATTERN).floor() * PATTERN;
    let inward = part.outward.map(|outward| outward * -1.0);
    for (a, b) in [((behind, 0.0), (behind, knee)), ((behind, knee), (behind - LEAN.0, height))] {
        let mut corners = [0; 4];
        for (i, (end, (further, up))) in [(0, a), (1, a), (1, b), (0, b)].into_iter().enumerate() {
            let point = part.point(end, further, part.tops[end] + up);
            let vertex = nets.vertex(point, inward[end], WIRE);
            nets.place(vertex, [part.distances[end] - start, up]);
            corners[i] = vertex;
        }
        if part.side == 1 {
            corners.reverse();
        }
        nets.quad(corners[0], corners[1], corners[2], corners[3]);
    }
    for (_, share) in part.marks(POSTS) {
        let top = blend(part.tops[0], part.tops[1], share);
        let at = |further: f64, up: f64| part.between(share, further, top + up);
        // A little behind the wire.
        posts.bar(at(behind + 0.06, -0.3), at(behind + 0.06, knee), 0.045, POST);
        posts.bar(at(behind + 0.06, knee), at(behind + 0.06 - LEAN.0, height), 0.035, POST);
    }
}
