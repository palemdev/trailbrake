//! Forests of simple trees, each of at most 32 triangles.

use super::super::line::{SIGNS, side_of};
use super::super::{Piece, Track};
use super::build::{Builder, chance};
use math::{UP, Vec3, vec3};
use tb_types::{Finish, Material};

/// Of all forests together. A larger number is thinned out evenly.
const MOST: f64 = 7000.0;
/// Trees of one square of this size in m are one mesh.
const SQUARE: f64 = 75.0;

const BARK: Finish = Finish::new(Material::Plain, [0.085, 0.050, 0.028]);
const NEEDLES: Finish = Finish::new(Material::Leaves, [0.018, 0.068, 0.028]);
const LEAVES: Finish = Finish::new(Material::Leaves, [0.055, 0.125, 0.022]);
const AUTUMN: Finish = Finish::new(Material::Leaves, [0.150, 0.130, 0.022]);
const SHADOW: Finish = Finish::new(Material::Grass, [0.030, 0.062, 0.014]);

pub(super) fn forests(track: &Track, pieces: &mut Vec<Piece>) {
    let line = &track.lay.line;
    let mut wanted = 0.0;
    for forest in &track.scenery.forests {
        wanted += forest.range.reach * forest.depth * forest.density;
    }
    let share = (MOST / wanted.max(1.0)).min(1.0);

    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    let columns = ((end_x - land.x) / SQUARE) as usize + 1;
    let rows = ((end_y - land.y) / SQUARE) as usize + 1;
    let mut squares: Vec<Builder> = Vec::new();
    for _ in 0..columns * rows {
        squares.push(Builder::new());
    }
    for (number, forest) in track.scenery.forests.iter().enumerate() {
        let density = forest.density * share;
        if density <= 0.0 {
            continue;
        }
        // One tree in each cell, somewhere.
        let cell = (1.0 / density).sqrt();
        let along = (forest.range.reach / cell).floor().max(1.0);
        let across = (forest.depth / cell).floor().max(1.0);
        for i in 0..along as i64 {
            for j in 0..across as i64 {
                let use_of = 100 + 8 * number as u64;
                let past = (i as f64 + chance(i, j, use_of)) / along * forest.range.reach;
                let out = (j as f64 + chance(i, j, use_of + 1)) / across * forest.depth;
                let at = line.frame_at(forest.range.from + past);
                let (x, y) = at.point(SIGNS[forest.side] * (forest.offset + out) * at.level);
                let column = (x - land.x) / SQUARE;
                let row = (y - land.y) / SQUARE;
                if !(column >= 0.0 && row >= 0.0 && column < columns as f64 && row < rows as f64) {
                    continue;
                }
                if has_room(track, x, y) {
                    let foot = vec3(x, y, land_height(track, x, y));
                    let builder = &mut squares[row as usize * columns + column as usize];
                    tree(foot, |use_of| chance(i, j, 200 + 16 * number as u64 + use_of), builder);
                }
            }
        }
    }
    for square in squares {
        square.finish(pieces);
    }
}

fn land_height(track: &Track, x: f64, y: f64) -> f64 {
    let found = track.lay.line.search(x, y);
    track.lay.lie(&found.at, found.across).height
}

/// Not on a road, its run-off, a wall or a stand, of whichever stretch is there.
fn has_room(track: &Track, x: f64, y: f64) -> bool {
    let line = &track.lay.line;
    let found = line.search(x, y);
    let at = &found.at;
    let side = side_of(found.across);
    let offset = found.across.abs() / at.level;
    let distance = at.segment as f64 * line.step + at.past;
    let edge = line.pieces[at.segment].width[side].value(at.past);
    if offset < edge + track.lay.strips_end(at.segment, distance, side) + 4.0 {
        return false;
    }
    if let Some(wall) = track.walls.at(at.segment, distance, side, line.length) {
        let face = wall.offset_at(wall.range.past(distance, line.length)).0;
        if offset < face + 3.5 {
            return false;
        }
    }
    for stand in &track.scenery.stands {
        let past = stand.range.past(distance + 4.0, line.length);
        let is_beside = past < stand.range.reach + 8.0 && offset > stand.offset - 4.0;
        if stand.side == side && is_beside && offset < stand.offset + stand.depth + 4.0 {
            return false;
        }
    }
    true
}

/// `dice` gives a number from 0 to 1 for each use.
fn tree(foot: Vec3, dice: impl Fn(u64) -> f64, builder: &mut Builder) {
    let turn = dice(0) * std::f64::consts::TAU;
    let size = 0.75 + 0.55 * dice(1);
    // Around the trunk, away from the sun in the picture.
    ring(foot + vec3(0.5, -1.0, 0.03) * size, 2.3 * size, turn, 6, |a, b, middle| {
        builder.face(&[a, b, middle], SHADOW);
    });
    if dice(2) < 0.62 {
        let height = 11.5 * size;
        trunk(foot, 0.22 * size, 0.25 * height, turn, builder);
        let finish = NEEDLES.times(0.8 + 0.5 * dice(3));
        for (low, high, radius, shade) in [(0.16, 0.66, 2.5, 0.85), (0.44, 1.0, 1.75, 1.15)] {
            let top = foot + UP * (high * height);
            ring(foot + UP * (low * height), radius * size, turn + 3.0 * low, 6, |a, b, _| {
                builder.face(&[a, b, top], finish.times(shade));
            });
        }
        return;
    }
    let height = 8.5 * size;
    trunk(foot, 0.26 * size, 0.42 * height, turn, builder);
    let finish = LEAVES.mixed(AUTUMN, dice(4) * dice(5));
    // A crown of two rings with a tip above and below.
    let radius = 2.6 * size;
    let middle = foot + UP * (0.64 * height);
    let mut upper = [foot; 5];
    let mut lower = [foot; 5];
    for i in 0..5 {
        let angle = turn + std::f64::consts::TAU * i as f64 / 5.0;
        let far = radius * (0.85 + 0.3 * dice(6 + i as u64));
        let (sine, cosine) = elementary::sin_cos(angle);
        lower[i] = middle + vec3(far * cosine, far * sine, -0.42 * radius);
        let (sine, cosine) = elementary::sin_cos(angle + 0.2 * std::f64::consts::PI);
        upper[i] = middle + vec3(0.88 * far * cosine, 0.88 * far * sine, 0.45 * radius);
    }
    let (top, bottom) = (middle + UP * (1.05 * radius), middle - UP * (0.85 * radius));
    for i in 0..5 {
        let next = (i + 1) % 5;
        let shade = 0.88 + 0.24 * dice(11 + i as u64 % 3);
        builder.face(&[bottom, lower[next], lower[i]], finish.times(0.62));
        builder.face(&[lower[i], lower[next], upper[i]], finish.times(shade));
        builder.face(&[lower[next], upper[next], upper[i]], finish.times(1.05 * shade));
        builder.face(&[upper[i], upper[next], top], finish.times(1.18));
    }
}

/// Calls `each` with every side's two ends, counterclockwise from above, and the middle.
fn ring(middle: Vec3, radius: f64, turn: f64, sides: usize, mut each: impl FnMut(Vec3, Vec3, Vec3)) {
    let at = |i: usize| {
        let (sine, cosine) = elementary::sin_cos(turn + std::f64::consts::TAU * i as f64 / sides as f64);
        middle + vec3(radius * cosine, radius * sine, 0.0)
    };
    for i in 0..sides {
        each(at(i), at(i + 1), middle);
    }
}

fn trunk(foot: Vec3, radius: f64, height: f64, turn: f64, builder: &mut Builder) {
    ring(foot - UP * 0.3, radius, turn, 3, |a, b, _| {
        let up = UP * (height + 0.3);
        builder.face(&[a, b, b + up, a + up], BARK);
    });
}
