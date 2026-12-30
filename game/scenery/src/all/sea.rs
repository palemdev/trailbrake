//! The sea beside a track: its water, the quays along its shores, and what one sees at the horizon.

use super::Piece;
use super::build::{Builder, noise};
use super::country::behind_wall;
use super::ground::HORIZON;
use super::parts::Part;
use super::scene::Scene;
use super::town::Style;
use math::{UP, Vec3, blend, smooth_step, vec3};
use tb_types::{Finish, Material};
use track::parts::Parts;

/// A straight end of the land, which lies on one side of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shore {
    x: f64,
    y: f64,
    /// Towards the sea, of length 1.
    out: [f64; 2],
}

impl Shore {
    /// It goes through a point, and the sea is on the side of `out`, in degrees from the world's x to its y.
    pub fn new(x: f64, y: f64, out: f64) -> Shore {
        let (sine, cosine) = elementary::sin_cos(out * std::f64::consts::PI / 180.0);
        Shore { x, y, out: [cosine, sine] }
    }

    /// How far a place is out at sea in m, and below 0 on land.
    pub fn beyond(&self, x: f64, y: f64) -> f64 {
        (x - self.x) * self.out[0] + (y - self.y) * self.out[1]
    }

    /// So far along the shore, whose land is on the left.
    fn point(&self, along: f64) -> (f64, f64) {
        (self.x - self.out[1] * along, self.y + self.out[0] * along)
    }
}

/// How far a place is from the sea in m, and below 0 at sea.
pub(super) fn inland(shores: &[Shore], x: f64, y: f64) -> f64 {
    shores.iter().fold(f64::INFINITY, |least, shore| least.min(-shore.beyond(x, y)))
}

const WATER: Finish = Finish::new(Material::Water, [0.018, 0.062, 0.070]);
const FAR_LAND: Finish = Finish::new(Material::Grass, [0.030, 0.062, 0.026]);
/// In front of the land and the hills far away, whose haze is in their own colours.
const WOODS: [(f64, f64, Finish); 2] = [
    (6000.0, 75.0, Finish::new(Material::Glow, [0.135, 0.215, 0.225])),
    (2900.0, 22.0, Finish::new(Material::Glow, [0.085, 0.150, 0.125])),
];
const HILLS: [(f64, f64, f64, Finish); 2] = [
    (17_000.0, 700.0, 31.0, Finish::new(Material::Glow, [0.31, 0.43, 0.57])),
    (14_000.0, 300.0, 32.0, Finish::new(Material::Glow, [0.135, 0.225, 0.255])),
];
/// Where the water ends. It is more than `view` takes for a sign that the scenery has a horizon of its own.
const FAR: f64 = 20_000.0;

const STONE: Finish = Finish::new(Material::Concrete, [0.27, 0.255, 0.235]);
const COPING: Finish = Finish::new(Material::Concrete, [0.42, 0.41, 0.39]);
/// Where the tide leaves its marks.
const WET: Finish = Finish::new(Material::Concrete, [0.060, 0.066, 0.050]);
const IRON: Finish = Finish::new(Material::Steel, [0.030, 0.032, 0.036]);

/// The quay's edge is so wide, and so much higher than the ground, in m. Its wall is wet up to `TIDE`, and goes on below
/// the water, which is at a height of 0.
const EDGE: f64 = 0.9;
const RISE: f64 = 0.16;
const TIDE: f64 = 0.45;
const DEEP: f64 = -1.0;
/// From one point along a shore to the next near the track, and from one bollard to the next.
const STEP: f64 = 12.0;
const BOLLARDS: f64 = 24.0;

pub(super) fn sea(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    let shores = &scene.shores;
    if shores.is_empty() {
        return;
    }
    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    let middle = vec3(0.5 * (land.x + end_x), 0.5 * (land.y + end_y), 0.0);
    let mut water = Builder::new();
    disc(&mut water, middle, &[0.0, 300.0, 1000.0, 3000.0, 8000.0, FAR], WATER);
    water.from_shores(shores);
    water.finish_flat(pieces);
    // A little below the scenery's own land, whose corners are further away than this.
    let mut far_land = Builder::new();
    let level = (land.at(land.x, land.y).height - 3.0).max(0.3);
    disc(&mut far_land, middle + UP * level, &[0.8 * HORIZON, 9000.0, FAR], FAR_LAND);
    far_land.cut(shores);
    for (radius, height, finish) in WOODS {
        skyline(&mut far_land, middle, radius, finish, |x, y, angle| {
            let rough = 0.5 * noise(angle * radius, 0.0, 90.0, 40) + 0.5 * noise(angle * radius, 0.0, 23.0, 41);
            height * (0.72 + 0.5 * rough) * smooth_step(0.0, 0.15 * radius, inland(shores, x, y))
        });
    }
    for (radius, height, use_of, finish) in HILLS {
        skyline(&mut far_land, middle, radius, finish, |x, y, angle| {
            let wave = 0.7 * noise(angle * radius, 0.0, 0.24 * radius, use_of as u64) + 0.3 * noise(angle * radius, 0.0, 0.06 * radius, use_of as u64);
            // Across the sea there is a low coast in places, and the open sea between them.
            let across = 0.45 * smooth_step(0.45, 0.75, wave);
            height * blend(across, 0.35 + 0.9 * wave, smooth_step(-0.1 * radius, 0.5 * radius, inland(shores, x, y)))
        });
    }
    far_land.finish_flat(pieces);
    for (number, shore) in shores.iter().enumerate() {
        quay(track, scene, number, shore, pieces);
    }
}

const SIDES: usize = 64;

/// Level, in rings round its middle. The first radius may be 0.
fn disc(builder: &mut Builder, middle: Vec3, radii: &[f64], finish: Finish) {
    let mut before: Vec<u32> = Vec::new();
    for &radius in radii {
        let mut row = Vec::new();
        for i in 0..SIDES {
            let (sine, cosine) = elementary::sin_cos(i as f64 * 2.0 * std::f64::consts::PI / SIDES as f64);
            row.push(builder.vertex(middle + vec3(cosine, sine, 0.0) * radius, UP, finish));
        }
        for i in 0..before.len() {
            let next = (i + 1) % SIDES;
            builder.quad(before[i], row[i], row[next], before[next]);
        }
        before = row;
    }
}

/// What stands so far round the middle, as high as `height_at` says for a place and its angle. Where that is nothing,
/// there is a gap.
fn skyline(builder: &mut Builder, middle: Vec3, radius: f64, finish: Finish, height_at: impl Fn(f64, f64, f64) -> f64) {
    const PARTS: usize = 720;
    let place = |i: usize| {
        let angle = (i % PARTS) as f64 * 2.0 * std::f64::consts::PI / PARTS as f64;
        let (sine, cosine) = elementary::sin_cos(angle);
        let foot = middle + vec3(cosine, sine, 0.0) * radius;
        (foot, height_at(foot.x, foot.y, angle))
    };
    for i in 0..PARTS {
        let ((a, high_a), (b, high_b)) = (place(i), place(i + 1));
        if high_a.max(high_b) < 0.5 {
            continue;
        }
        let low = UP * -4.0;
        builder.face(&[b + low, a + low, a + UP * high_a, b + UP * high_b], finish);
    }
}

/// Whether there are huts between a place at the shore and the track, no further away than this. There, kits make a beach that goes
/// down into the water, and the quay's edge would lie on its sand.
fn is_beach(track: &Parts, scene: &Scene, place: Vec3) -> bool {
    const BESIDE: f64 = 40.0;
    let line = &track.lay.line;
    if !scene.houses.iter().any(|row| row.style == Style::Huts) {
        return false;
    }
    let found = line.search(place.x, place.y);
    let distance = found.at.segment as f64 * line.step + found.at.past;
    let is_there = |distance: f64| scene.houses.iter().any(|row| row.style == Style::Huts && row.side == usize::from(found.across < 0.0) && row.range.holds(distance, line.length));
    behind_wall(track, place.x, place.y) < BESIDE && [-10.0, 0.0, 10.0].iter().any(|more| is_there(line.wrapped(distance + more)))
}

/// The wall along one shore, with an edge of stone. Near the track it has bollards.
fn quay(track: &Parts, scene: &Scene, number: usize, shore: &Shore, pieces: &mut Vec<Piece>) {
    let shores = &scene.shores;
    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    // The part of it that no other shore cuts off.
    let (mut from, mut to) = (-HORIZON, HORIZON);
    for (other_number, other) in shores.iter().enumerate() {
        if other_number == number {
            continue;
        }
        let (start, end) = (shore.point(0.0), shore.point(1.0));
        let (at, slope) = (other.beyond(start.0, start.1), other.beyond(end.0, end.1) - other.beyond(start.0, start.1));
        if slope > 1e-9 {
            to = to.min(-at / slope);
        } else if slope < -1e-9 {
            from = from.max(-at / slope);
        } else if at > 0.0 {
            return;
        }
    }
    let is_near = |(x, y): (f64, f64)| x > land.x && x < end_x && y > land.y && y < end_y;
    let out = vec3(shore.out[0], shore.out[1], 0.0);
    let along = vec3(-out.y, out.x, 0.0);
    let top = |distance: f64| {
        let (x, y) = shore.point(distance);
        // The edge lies on the higher one of the ground's two sides.
        let height = land.at(x, y).height.max(land.at(x - EDGE * out.x, y - EDGE * out.y).height);
        vec3(x, y, height + RISE)
    };
    let mut builder = Builder::new();
    let mut distance = from;
    let mut to_bollard = 0.5 * BOLLARDS;
    while distance < to {
        let step = if is_near(shore.point(distance)) || is_near(shore.point(distance + 200.0)) { STEP } else { 200.0 };
        let next = if distance + 1.5 * step > to { to } else { distance + step };
        let (a, b) = (top(distance), top(next));
        let down = |point: Vec3, height: f64| vec3(point.x, point.y, height);
        let (inner_a, inner_b) = (a - out * EDGE, b - out * EDGE);
        let part = if step == STEP && is_beach(track, scene, (a + b) * 0.5) { Part::HUTS } else { 0 };
        let low = UP * (RISE + 0.3);
        builder.as_part(part, |builder| {
            builder.face(&[a, b, inner_b, inner_a], COPING);
            builder.face(&[inner_a, inner_b, inner_b - low, inner_a - low], COPING);
        });
        builder.face(&[down(a, TIDE), down(b, TIDE), b, a], STONE);
        builder.face(&[down(a, DEEP), down(b, DEEP), down(b, TIDE), down(a, TIDE)], WET);
        while step == STEP && to_bollard < next - from {
            if to_bollard > distance - from {
                let foot = blend_points(a, b, (to_bollard - (distance - from)) / (next - distance)) - out * (0.5 * EDGE);
                builder.as_part(part, |builder| bollard(builder, foot, along, out));
            }
            to_bollard += BOLLARDS;
        }
        distance = next;
        if builder.triangles() > 1500 {
            std::mem::replace(&mut builder, Builder::new()).finish(pieces);
        }
    }
    builder.finish(pieces);
}

fn blend_points(a: Vec3, b: Vec3, share: f64) -> Vec3 {
    a + (b - a) * share
}

fn bollard(builder: &mut Builder, foot: Vec3, along: Vec3, out: Vec3) {
    builder.block(foot, along * 0.13, out * 0.13, 0.34, IRON);
    builder.block(foot + UP * 0.34, along * 0.24, out * 0.17, 0.12, IRON);
}
