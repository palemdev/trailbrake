//! Where trees stand, and simple shapes for them, each of at most 26 triangles.

use track::parts::{SIGNS, side_of};
use super::plots::{self, Plot};
use super::town;
use super::{Piece, country, scene::Scene};
use track::parts::Parts;
use super::build::{Builder, chance, noise};
use super::canopy::Canopy;
use super::terraces::Terraces;
use math::{UP, Vec3, blend, vec3};
use std::f64::consts::TAU;
use tb_types::{Finish, Material};

/// Of all forests together. A larger number is thinned out evenly.
const MOST: f64 = 7000.0;
/// Trees of one square of this size in m are one mesh.
const SQUARE: f64 = 75.0;
/// From a wall's face to the trunk behind it, in m. The crowns begin above most walls, so they may hang over them.
pub(super) const WALL_GAP: f64 = 4.0;
/// And to a bush or a fern, of which the largest is 2.8 m wide to each side.
const LOW_GAP: f64 = 3.0;
/// The same between a tree and a house, so that hardly any of its crown is in the house.
const HOUSE_GAP: f64 = 3.0;

const BARK: Finish = Finish::new(Material::Plain, [0.085, 0.050, 0.028]);
const NEEDLES: Finish = Finish::new(Material::Leaves, [0.018, 0.068, 0.028]);
const LEAVES: Finish = Finish::new(Material::Leaves, [0.055, 0.125, 0.022]);
const AUTUMN: Finish = Finish::new(Material::Leaves, [0.150, 0.130, 0.022]);

/// How many kinds there are: two each of spruces, pines, beeches and oaks, then two bushes and a fern, as in
/// `assets/trees/shapes.py`.
pub const KINDS: usize = 11;
const PINES: usize = 2;
const BROAD: usize = 4;
const BUSHES: usize = 8;
const FERN: usize = 10;
pub(super) const BEECH: usize = BROAD;
pub(super) const OAK: usize = BROAD + 2;

/// A tree, a bush or a fern.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    /// Below `KINDS`.
    pub kind: usize,
    /// In the world, on the ground.
    pub foot: Vec3,
    /// About the vertical, in rad.
    pub turn: f64,
    /// How many times as large as its kind's shape it is.
    pub size: f64,
    /// Its colours are times this.
    pub tint: [f64; 3],
}

/// Where a tree may stand: its foot, the row of the forest, from 0 at the track, and dice of its own, which give a number
/// from 0 to 1 for each use.
fn places(track: &Parts, scene: &Scene, terraces: &Terraces, plots: &[Plot], mut each: impl FnMut(Vec3, i64, &dyn Fn(u64) -> f64)) {
    let line = &track.lay.line;
    let mut wanted = 0.0;
    for forest in track.forests.iter().chain(&scene.forests) {
        wanted += forest.range.reach * forest.depth * forest.density;
    }
    let share = (MOST / wanted.max(1.0)).min(1.0);
    for (number, forest) in track.forests.iter().chain(&scene.forests).enumerate() {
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
                if has_room(track, x, y, WALL_GAP) && plots::is_free(plots, x, y, HOUSE_GAP) {
                    let dice = |use_of: u64| chance(i, j, 200 + 64 * number as u64 + use_of);
                    each(terraces.land(track, scene, x, y), j, &dice);
                }
            }
        }
    }
}

pub(super) fn grown(track: &Parts, scene: &Scene) -> Vec<Tree> {
    let mut trees = Vec::new();
    let [mut plots, lawns] = plots::all(track, scene);
    let mut planted = town::square_trees(track, scene, &plots);
    planted.extend(town::park_trees(track, scene, &plots));
    // Nothing grows by itself on what is paved.
    plots.extend(town::lane_plots(track, scene));
    plots.extend(lawns);
    let terraces = Terraces::new(track, scene);
    places(track, scene, &terraces, &plots, |foot, row, dice| {
        // Each stretch of the forest has more of one sort.
        let grove = noise(foot.x, foot.y, 70.0, 31) + 0.35 * (dice(2) - 0.5);
        let sort = if grove < 0.42 {
            0
        } else if grove < 0.52 {
            PINES
        } else if noise(foot.x, foot.y, 45.0, 32) + 0.5 * (dice(3) - 0.5) < 0.5 {
            BROAD
        } else {
            BROAD + 2
        };
        let kind = sort + if dice(4) < 0.5 { 0 } else { 1 };
        let bright = 0.82 + 0.36 * dice(5);
        // A few broadleaf trees turn yellow.
        let warm = if sort >= BROAD { 0.45 * dice(6) * dice(7) * dice(8) } else { 0.12 * dice(6) };
        let tint = [bright * (1.0 + 2.2 * warm), bright * (1.0 + 0.5 * warm), bright];
        trees.push(Tree { kind, foot, turn: dice(0) * TAU, size: 0.72 + 0.50 * dice(1), tint });
        // What is below them shows at the forest's edge alone.
        if row > 1 {
            return;
        }
        for i in 0..3 {
            let use_of = 10 + 10 * i;
            if dice(use_of) > if row == 0 { 0.85 } else { 0.4 } {
                continue;
            }
            let (sine, cosine) = elementary::sin_cos(dice(use_of + 1) * TAU);
            let far = 1.2 + 3.0 * dice(use_of + 2);
            let (x, y) = (foot.x + far * cosine, foot.y + far * sine);
            if !has_room(track, x, y, LOW_GAP) || !plots::is_free(&plots, x, y, LOW_GAP) {
                continue;
            }
            let kind = if dice(use_of + 3) < 0.45 { FERN } else { BUSHES + if dice(use_of + 4) < 0.5 { 0 } else { 1 } };
            let bright = 0.8 + 0.4 * dice(use_of + 5);
            let foot = terraces.land(track, scene, x, y);
            trees.push(Tree { kind, foot, turn: dice(use_of + 6) * TAU, size: 0.7 + 0.7 * dice(use_of + 7), tint: [bright; 3] });
        }
    });
    trees.extend(country::chapel_trees(track, scene, &terraces, &plots));
    trees.extend(planted);
    // The trees shade each other, and what is low below them.
    let canopy = Canopy::new(track, &trees);
    for tree in &mut trees {
        let shade = blend(0.62, 1.0, canopy.open_at(tree.foot.x, tree.foot.y));
        tree.tint = tree.tint.map(|part| part * shade);
    }
    trees
}

pub(super) fn plain(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    let land = &track.lay.land;
    let (end_x, end_y) = land.end();
    let columns = ((end_x - land.x) / SQUARE) as usize + 1;
    let rows = ((end_y - land.y) / SQUARE) as usize + 1;
    let mut squares: Vec<Builder> = Vec::new();
    for _ in 0..columns * rows {
        squares.push(Builder::new());
    }
    places(track, scene, &Terraces::new(track, scene), &plots::all(track, scene).concat(), |foot, _, dice| {
        let column = (foot.x - land.x) / SQUARE;
        let row = (foot.y - land.y) / SQUARE;
        if column >= 0.0 && row >= 0.0 && column < columns as f64 && row < rows as f64 {
            tree(foot, dice, &mut squares[row as usize * columns + column as usize]);
        }
    });
    for square in squares {
        square.finish(pieces);
    }
}

/// How far its crown goes to each side, in m. The low ones have none.
pub(super) fn reach(tree: &Tree) -> f64 {
    let wide = if tree.kind < PINES { 2.8 } else if tree.kind < BROAD { 2.6 } else if tree.kind < BUSHES { 4.0 } else { 0.0 };
    wide * tree.size
}

/// Not on a road, its run-off, a wall or a stand, of whichever stretch is there. `wall_gap` is from a wall's face, in m.
pub(super) fn has_room(track: &Parts, x: f64, y: f64, wall_gap: f64) -> bool {
    has_room_for(track, x, y, wall_gap, true)
}

/// The same for a house, which may stand right behind a wall: what is paved up to there and below it doesn't count.
pub(super) fn has_room_for_house(track: &Parts, x: f64, y: f64, wall_gap: f64) -> bool {
    has_room_for(track, x, y, wall_gap, false)
}

fn has_room_for(track: &Parts, x: f64, y: f64, wall_gap: f64, minds_strips: bool) -> bool {
    let line = &track.lay.line;
    let found = line.search(x, y);
    let at = &found.at;
    let side = side_of(found.across);
    let offset = found.across.abs() / at.level;
    let distance = at.segment as f64 * line.step + at.past;
    let edge = line.pieces[at.segment].width[side].value(at.past);
    let wall = track.walls.at(at.segment, distance, side, line.length);
    if (minds_strips || wall.is_none()) && offset < edge + track.lay.strips_end(at.segment, distance, side) + 4.0 {
        return false;
    }
    if let Some(wall) = wall {
        let face = wall.offset_at(wall.range.past(distance, line.length)).0;
        if offset < face + wall_gap {
            return false;
        }
    }
    for stand in track.stands {
        let past = stand.range.past(distance + 4.0, line.length);
        let is_beside = past < stand.range.reach + 8.0 && offset > stand.offset - 4.0;
        if stand.side == side && is_beside && offset < stand.offset + stand.depth + 4.0 {
            return false;
        }
    }
    true
}

/// `dice` gives a number from 0 to 1 for each use.
fn tree(foot: Vec3, dice: &dyn Fn(u64) -> f64, builder: &mut Builder) {
    let turn = dice(0) * std::f64::consts::TAU;
    let size = 0.75 + 0.55 * dice(1);
    if dice(2) < 0.62 {
        let height = 11.5 * size;
        trunk(foot, 0.22 * size, 0.25 * height, turn, builder);
        let finish = NEEDLES.times(0.8 + 0.5 * dice(3));
        for (low, high, radius, open) in [(0.16, 0.66, 2.5, 0.7), (0.44, 1.0, 1.75, 1.0)] {
            let top = foot + UP * (high * height);
            ring(foot + UP * (low * height), radius * size, turn + 3.0 * low, 6, |a, b| {
                builder.face(&[a, b, top], finish.seeing(open));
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
        let angle = turn + TAU * i as f64 / 5.0;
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
        builder.face(&[bottom, lower[next], lower[i]], finish.seeing(0.5));
        builder.face(&[lower[i], lower[next], upper[i]], finish.times(shade).seeing(0.75));
        builder.face(&[lower[next], upper[next], upper[i]], finish.times(shade));
        builder.face(&[upper[i], upper[next], top], finish);
    }
}

/// Calls `each` with every side's two ends, counterclockwise from above.
fn ring(middle: Vec3, radius: f64, turn: f64, sides: usize, mut each: impl FnMut(Vec3, Vec3)) {
    let at = |i: usize| {
        let (sine, cosine) = elementary::sin_cos(turn + TAU * i as f64 / sides as f64);
        middle + vec3(radius * cosine, radius * sine, 0.0)
    };
    for i in 0..sides {
        each(at(i), at(i + 1));
    }
}

fn trunk(foot: Vec3, radius: f64, height: f64, turn: f64, builder: &mut Builder) {
    ring(foot - UP * 0.3, radius, turn, 3, |a, b| {
        let up = UP * (height + 0.3);
        builder.face(&[a, b, b + up, a + up], BARK);
    });
}
