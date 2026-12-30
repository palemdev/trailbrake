//! What makes the land beside a track a place of its own: rows of vines, steep banks and a chapel. All of it stands behind
//! the walls, where no car gets.

use super::{CHURCHES, Part, Piece};
use super::build::{Builder, Coat, Here, chance, noise};
use super::furniture::axes;
use super::plots::{self, Plot};
use super::scans::{GLASS, PLANKS_PAINTED, PLASTER_ROUGH, STONE_BLOCKS, TILES_CLAY, TILES_SLATE};
use super::scene::{Bank, Scene, Vines};
use super::terraces::{Slab, Terraces};
use super::trees::{self, OAK, Tree};
use math::{UP, Vec3, smooth_step, vec3};
use tb_types::{Finish, Material};
use track::parts::{Parts, SIGNS};

const VINE: Finish = Finish::new(Material::Leaves, [0.085, 0.165, 0.026]);
const WOOD: Finish = Finish::new(Material::Plain, [0.105, 0.082, 0.060]);
const EARTH: Finish = Finish::new(Material::Dirt, [0.200, 0.140, 0.085]);
const GRASS: Finish = Finish::new(Material::Grass, [0.105, 0.178, 0.038]);
/// Where one branch with leaves is on the first sheet: left, top, right and bottom.
const SPRAYS: [[f64; 4]; 2] = [[0.005, 0.505, 0.245, 0.745], [0.255, 0.505, 0.495, 0.745]];
/// From one row of vines to the next, and from one plant to the next, in m.
const ROWS: f64 = 2.4;
const PLANTS: f64 = 1.25;
/// Each mesh has this much of a row.
const GROUP: usize = 240;
/// From here to here above the ground there are leaves, in m. From the road one looks up at them. If they began higher,
/// the ends of the rows would look like trees with trunks.
const LEAVES: [f64; 2] = [0.1, 1.75];

/// How far along the track a place is, and how far from the centreline, both in m. The left is positive.
type Spot = [f64; 2];

/// The ground that wheels know, and how high a bank is on it.
fn heights(track: &Parts, scene: &Scene, x: f64, y: f64) -> (f64, f64) {
    let found = track.lay.line.search(x, y);
    let spot = [found.at.segment as f64 * track.lay.line.step + found.at.past, found.across / found.at.level];
    (track.lay.lie(&found.at, found.across).height, rise_at(track, scene, spot, x, y))
}

/// The ground without banks.
pub(super) fn ground(track: &Parts, x: f64, y: f64) -> Vec3 {
    let found = track.lay.line.search(x, y);
    vec3(x, y, track.lay.lie(&found.at, found.across).height)
}

/// The ground, with the banks on it.
pub(super) fn land(track: &Parts, scene: &Scene, x: f64, y: f64) -> Vec3 {
    let (ground, rise) = heights(track, scene, x, y);
    vec3(x, y, ground + rise)
}

pub(super) fn vines(track: &Parts, scene: &Scene, terraces: &Terraces, pieces: &mut Vec<Piece>) {
    for (number, field) in scene.vines.iter().enumerate() {
        rows(track, scene, terraces, field, number as i64, pieces);
    }
}

/// The rows are straight and go away from the road, as it is in the middle of the field, turned by `turn`.
fn rows(track: &Parts, scene: &Scene, terraces: &Terraces, field: &Vines, number: i64, pieces: &mut Vec<Piece>) {
    let line = &track.lay.line;
    let sign = SIGNS[field.side];
    let middle = line.frame_at(line.wrapped(field.range.from + 0.5 * field.range.reach));
    let (ahead, left) = axes(&middle);
    let (sine, cosine) = elementary::sin_cos(field.turn * std::f64::consts::PI / 180.0);
    let along = left * (sign * cosine) + ahead * sine;
    let across = vec3(along.y, -along.x, 0.0);
    let (x, y) = middle.point(0.0);
    let from = vec3(x, y, 0.0);
    let (wide, long) = (0.5 * field.range.reach + Vines::ASIDE, field.offset + field.depth + Vines::BEYOND);
    let is_in = |x: f64, y: f64| {
        let found = line.search(x, y);
        let offset = found.across * sign / found.at.level;
        let distance = found.at.segment as f64 * line.step + found.at.past;
        field.range.holds(distance, line.length)
            && offset > field.offset
            && offset < field.offset + field.depth
            && trees::has_room(track, x, y, 3.0)
            && !is_past_top(track, scene, [distance, offset * sign])
    };
    let mut meshes = Meshes::new();
    let count = (wide / ROWS) as i64;
    for row in -count..count + 1 {
        let side = across * (row as f64 * ROWS);
        // Where its plants stand, as far as nothing is between them.
        let mut feet: Vec<Vec3> = Vec::new();
        let first = -((Vines::ASIDE / PLANTS) as i64);
        for step in first..(long / PLANTS) as i64 + 1 {
            let place = from + side + along * (step as f64 * PLANTS);
            if step < (long / PLANTS) as i64 && is_in(place.x, place.y) {
                feet.push(terraces.land(track, scene, place.x, place.y));
                continue;
            }
            // A few plants alone would be bushes.
            if feet.len() > 4 {
                let dice = |plant: usize, use_of: u64| chance(row * 4096 + step - plant as i64, number, 300 + use_of);
                meshes.row(&feet, across, &dice, pieces);
            }
            feet.clear();
        }
    }
    meshes.finish(pieces);
}

/// What rows of vines are made of.
struct Meshes {
    woods: Builder,
    leaves: Builder,
    earth: Builder,
    plants: usize,
}

impl Meshes {
    fn new() -> Meshes {
        Meshes { woods: Builder::new(), leaves: Builder::new(), earth: Builder::new(), plants: 0 }
    }

    /// Kits bring the bare soil, too.
    fn finish(mut self, pieces: &mut Vec<Piece>) {
        self.woods.mark(Part::VINES);
        self.leaves.mark(Part::VINES);
        self.earth.mark(Part::VINES);
        self.woods.finish(pieces);
        self.leaves.finish_sheet(pieces);
        self.earth.finish_flat(pieces);
    }

    /// One row, with a post at every fourth plant. None is at an end, where it would look like a tree's trunk. `across` is level and a metre long.
    fn row(&mut self, feet: &[Vec3], across: Vec3, dice: &dyn Fn(usize, u64) -> f64, pieces: &mut Vec<Piece>) {
        let last = feet.len() - 1;
        for (i, &foot) in feet.iter().enumerate() {
            if i % 4 == 2 {
                self.woods.bar(foot - UP * 0.3, foot + UP * 1.6, 0.03, WOOD.times(0.8 + 0.5 * dice(i, 0)));
            }
            if i == 0 || i == last {
                let ahead = if i == 0 { feet[0] - feet[1] } else { foot - feet[i - 1] };
                self.end(foot, vec3(ahead.x, ahead.y, 0.0).normalized_or(UP), across, &|use_of| dice(i, use_of));
            }
            if i == last {
                break;
            }
            let next = feet[i + 1];
            self.plant(foot, next, across, &|use_of| dice(i, use_of));
            let way = next - foot;
            self.woods.note_vine((foot + next) * 0.5, across, [way.length(), LEAVES[1], 0.9]);
            // Bare soil below the vines, and grass between two rows.
            let (a, b) = (across * 0.45, UP * 0.05);
            let found = [foot + a + b, foot - a + b, next - a + b, next + a + b].map(|corner| self.earth.coated(corner, UP, Coat::plain(EARTH)));
            self.earth.quad(found[0], found[3], found[2], found[1]);
            self.plants += 1;
            if self.plants >= GROUP {
                std::mem::replace(self, Meshes::new()).finish(pieces);
            }
        }
    }

    /// Leaves over the end of a row, `ahead` of its last plant. They hide the core.
    fn end(&mut self, foot: Vec3, ahead: Vec3, across: Vec3, dice: &dyn Fn(u64) -> f64) {
        let [low, high] = LEAVES;
        let left = UP.cross(ahead);
        let side = if left.dot(across) < 0.0 { -across } else { across };
        for i in 0..3 {
            let tier = i as f64;
            let use_of = 80 + 10 * i;
            let at = foot + ahead * (0.08 + 0.05 * dice(use_of)) + UP * (low + tier * 0.25 * (high - low));
            let (half, up) = (side * (0.34 + 0.08 * dice(use_of + 1)), UP * (0.58 * (high - low)) - ahead * 0.06);
            let tint = VINE.times(0.8 + 0.4 * dice(use_of + 2));
            self.branch([at - half, at + half, at + half + up, at - half + up], (ahead + UP * 0.5).normalized_or(UP), tint, tier, &|more| dice(use_of + more));
        }
    }

    /// A picture of a branch on a square, whose corners are counterclockwise as seen from outside and begin below. `tier` is
    /// 0 for the lowest ones, which see the least of the sky.
    fn branch(&mut self, corners: [Vec3; 4], normal: Vec3, tint: Finish, tier: f64, dice: &dyn Fn(u64) -> f64) {
        let [mut l, t, mut r, b] = SPRAYS[(dice(4) * 2.0) as usize % 2];
        if dice(5) < 0.5 {
            std::mem::swap(&mut l, &mut r);
        }
        let places = [[l, b], [r, b], [r, t], [l, t]];
        let mut found = [0; 4];
        for k in 0..4 {
            let sky = if k < 2 { 0.5 + 0.2 * tier } else { 0.65 + 0.17 * tier };
            found[k] = self.leaves.on_sheet(corners[k], normal, tint.seeing(sky), 0, places[k]);
        }
        self.leaves.quad(found[0], found[1], found[2], found[3]);
    }

    /// The leaves between two places of a row: a dark core, so that a row stays closed from afar, and branches around it.
    fn plant(&mut self, from: Vec3, to: Vec3, across: Vec3, dice: &dyn Fn(u64) -> f64) {
        let [low, high] = LEAVES;
        let middle = (from + to) * 0.5;
        let (base, top) = (UP * (low + 0.1 + 0.1 * dice(1)), UP * (high - 0.4 + 0.15 * dice(2)));
        let shade = VINE.times(0.6);
        for side in [-1.0, 1.0] {
            let a = across * (0.13 * side);
            let mut corners = [from + a + base, to + a + base, to + a + top, from + a + top];
            if side > 0.0 {
                corners.reverse();
            }
            self.woods.face(&corners, shade.seeing(0.6));
        }
        let a = across * 0.13;
        self.woods.face(&[from - a + top, to - a + top, to + a + top, from + a + top], shade);
        // Three branches above each other on each side.
        let run = (to - from) * 0.5;
        let high_one = (high - low) * 0.5;
        for i in 0..6 {
            let (side, tier) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f64);
            let use_of = 10 + 10 * i as u64;
            let at = middle + run * (0.8 * (dice(use_of) - 0.5)) + UP * (low + tier * 0.5 * high_one + 0.12 * (dice(use_of + 3) - 0.5));
            let half = run * (0.95 + 0.3 * dice(use_of + 1));
            let out = across * (side * (0.17 + 0.12 * dice(use_of + 2)));
            // The upper ones lean over the top.
            let up = UP * (high_one * 1.15) + across * (side * (0.08 - 0.09 * tier));
            let warm = dice(use_of + 6);
            let tint = VINE.times(0.8 + 0.5 * dice(use_of + 7)).mixed(Finish::new(Material::Leaves, [0.20, 0.19, 0.03]), 0.35 * warm * warm);
            // From outside, the way of the row goes to the right on the side of `across`, and to the left on the other.
            let half = half * side;
            let corners = [at - half + out, at + half + out, at + half + out + up, at - half + out + up];
            self.branch(corners, (across * side + UP * 0.7).normalized_or(UP), tint, tier, &|more| dice(use_of + more));
        }
    }
}

/// Between the wall's face and a bank's foot, in m.
const VERGE: f64 = 1.0;
/// How level a bank's top is, in m, and how far it takes to begin and end along the road.
const LEVEL: f64 = 5.0;
const ENDS: f64 = 28.0;

/// Its height `out` m behind the wall's face and `past` m after its beginning.
fn profile(bank: &Bank, past: f64, out: f64) -> f64 {
    let high = bank.height;
    let far = ENDS.max(1.3 * bank.wide);
    let ends = smooth_step(0.0, far, past) * (1.0 - smooth_step(bank.range.reach - far, bank.range.reach, past));
    // Quickly at the foot, and rounded at the top.
    let share = math::clamp((out - VERGE) / bank.wide, 0.0, 1.0);
    let front = share * (1.6 - 0.6 * share * share);
    let top = VERGE + bank.wide + LEVEL;
    ends * high * front * (1.0 - smooth_step(top, top + 4.0 * high, out))
}

fn reach(bank: &Bank) -> f64 {
    VERGE + bank.wide + 4.0 * bank.height + LEVEL
}

/// A wall's face there, from the centreline.
pub(super) fn wall(track: &Parts, distance: f64, side: usize) -> Option<f64> {
    let line = &track.lay.line;
    let distance = line.wrapped(distance);
    let wall = track.walls.at(line.split(distance).0, distance, side, line.length)?;
    Some(wall.offset_at(wall.range.past(distance, line.length)).0)
}

/// How far a place is behind the wall's face on its side of the road, in m. Without a wall, a car may get there.
pub(super) fn behind_wall(track: &Parts, x: f64, y: f64) -> f64 {
    let line = &track.lay.line;
    let found = line.search(x, y);
    let side = usize::from(found.across < 0.0);
    wall(track, found.at.segment as f64 * line.step + found.at.past, side).map_or(0.0, |face| (found.across.abs() / found.at.level - face).max(0.0))
}

/// Each bank there, with how far the place is after its beginning and behind the wall's face, in m.
fn banks_at(track: &Parts, scene: &Scene, spot: Spot, mut each: impl FnMut(&Bank, f64, f64)) {
    let line = &track.lay.line;
    let [distance, across] = spot;
    for bank in &scene.banks {
        let offset = across * SIGNS[bank.side];
        if offset <= 0.0 || !bank.range.holds(distance, line.length) {
            continue;
        }
        if let Some(face) = wall(track, distance, bank.side) {
            each(bank, bank.range.past(distance, line.length), offset - face);
        }
    }
}

fn rise_at(track: &Parts, scene: &Scene, spot: Spot, x: f64, y: f64) -> f64 {
    let mut most: f64 = 0.0;
    banks_at(track, scene, spot, |bank, past, out| {
        // A slope for vines is even, and a steep one has furrows.
        let steep = math::clamp(1.4 * bank.height / bank.wide - 0.6, 0.0, 1.0);
        let ragged = 1.0 + steep * (0.5 * (noise(x, y, 11.0, 77) - 0.5) + 0.35 * (noise(x, y, 3.5, 80) - 0.5));
        most = most.max(profile(bank, past, out) * ragged);
    });
    most
}

/// Whether it is where a bank gets flat towards its top, or behind that. A row of vines that went on would bend over the
/// top, and stand as an arch against the sky.
fn is_past_top(track: &Parts, scene: &Scene, spot: Spot) -> bool {
    let mut is_past = false;
    banks_at(track, scene, spot, |bank, _, out| is_past |= out > VERGE + 0.68 * bank.wide);
    is_past
}

pub(super) fn banks(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for bank in &scene.banks {
        slope(track, scene, bank, pieces);
    }
}

/// Where it is steep, one sees the earth.
pub(super) fn grass(point: Vec3, normal: Vec3) -> Coat {
    let (x, y) = (point.x, point.y);
    let steep = smooth_step(0.45, 1.1, normal.x.hypot(normal.y) / normal.z.max(0.01));
    let bare = steep * (0.35 + 0.65 * smooth_step(0.35, 0.65, noise(x, y, 6.0, 78)));
    let finish = GRASS.times(0.85 + 0.3 * noise(x, y, 17.0, 79));
    Coat { finish, place: [0.0; 2], over: (Material::Dirt, 0.9 * bare) }
}

/// A grid of points, whose rows go away from the road.
fn slope(track: &Parts, scene: &Scene, bank: &Bank, pieces: &mut Vec<Piece>) {
    /// So many rows are in one mesh.
    const LONG: usize = 28;
    let line = &track.lay.line;
    // One that rises gently is even, so it needs fewer points.
    let step = if bank.wide > 4.0 * bank.height || bank.wide > 20.0 { 3.0 } else { 1.5 };
    let steps = (bank.range.reach / step).ceil().max(1.0) as usize;
    let columns = ((reach(bank) / 0.7) as usize).clamp(1, 70);
    let mut grid: Vec<Option<Vec<Vec3>>> = Vec::with_capacity(steps + 1);
    for i in 0..steps + 1 {
        let distance = line.wrapped(bank.range.from + bank.range.reach * i as f64 / steps as f64);
        let Some(face) = wall(track, distance, bank.side) else {
            grid.push(None);
            continue;
        };
        let at = line.frame_at(distance);
        let mut row = Vec::with_capacity(columns + 1);
        for j in 0..columns + 1 {
            let out = 0.5 + j as f64 * (reach(bank) - 0.5) / columns as f64;
            let (x, y) = at.point(SIGNS[bank.side] * (face + out) * at.level);
            let (ground, rise) = heights(track, scene, x, y);
            // Where nothing rises, it is just below the ground.
            row.push(vec3(x, y, ground + rise - 0.25 * (1.0 - smooth_step(0.0, 0.4, rise))));
        }
        grid.push(Some(row));
    }
    // From the points around, so that two meshes meet without an edge.
    let point = |i: usize, j: usize| grid[i].as_ref().map(|row| row[j]);
    let normal = |i: usize, j: usize, here: Vec3| {
        let along = point((i + 1).min(steps), j).unwrap_or(here) - point(i.max(1) - 1, j).unwrap_or(here);
        let out = point(i, (j + 1).min(columns)).unwrap_or(here) - point(i, j.max(1) - 1).unwrap_or(here);
        let normal = along.cross(out).normalized_or(UP);
        if normal.z < 0.0 { -normal } else { normal }
    };
    for first in (0..steps).step_by(LONG) {
        let mut builder = Builder::new();
        let mut last: Option<Vec<u32>> = None;
        for i in first..(first + LONG).min(steps) + 1 {
            let Some(points) = &grid[i] else {
                last = None;
                continue;
            };
            let mut row = Vec::with_capacity(columns + 1);
            for (j, &point) in points.iter().enumerate() {
                let normal = normal(i, j, point);
                row.push(builder.coated(point, normal, grass(point, normal)));
            }
            if let Some(last) = &last {
                for j in 0..columns {
                    let (a, b, c, d) = (last[j], row[j], row[j + 1], last[j + 1]);
                    if bank.side == 0 { builder.quad(a, b, c, d) } else { builder.quad(d, c, b, a) }
                }
            }
            last = Some(row);
        }
        builder.finish(pieces);
    }
}

const PLASTER: Finish = Finish::new(Material::Plain, [0.72, 0.69, 0.61]);
const STONE: Finish = Finish::new(Material::Concrete, [0.36, 0.33, 0.28]).scanned(STONE_BLOCKS);
const TILES: Finish = Finish::new(Material::Plain, [0.225, 0.085, 0.050]).scanned(TILES_CLAY);
const SLATE: Finish = Finish::new(Material::Steel, [0.055, 0.062, 0.072]).scanned(TILES_SLATE);
const PANE: Finish = Finish::new(Material::Glass, [0.03, 0.04, 0.05]).scanned(GLASS);
const DOOR: Finish = Finish::new(Material::Plain, [0.100, 0.045, 0.022]).scanned(PLANKS_PAINTED);
const GOLD: Finish = Finish::new(Material::Metal, [0.80, 0.52, 0.16]);

/// How far its plinth goes down into a slope.
const PLINTH: f64 = 3.0;

/// Where it stands, with its axes: `front` is the way that its door looks.
struct Site {
    foot: Vec3,
    front: Vec3,
    left: Vec3,
    size: f64,
}

impl Site {
    fn at(&self, front: f64, left: f64, up: f64) -> Vec3 {
        self.foot + (self.front * front + self.left * left + UP * up) * self.size
    }
}

/// Only chapels that have room there.
fn sites(track: &Parts, scene: &Scene) -> Vec<Site> {
    let line = &track.lay.line;
    let mut sites = Vec::new();
    for chapel in &scene.chapels {
        let at = line.frame_at(line.wrapped(chapel.at));
        let (x, y) = at.point(SIGNS[chapel.side] * chapel.offset * at.level);
        let (sine, cosine) = elementary::sin_cos(chapel.turn * std::f64::consts::PI / 180.0);
        let front = vec3(cosine, sine, 0.0);
        let site = Site { foot: land(track, scene, x, y), front, left: vec3(-sine, cosine, 0.0), size: chapel.size };
        // Its corners, its door and the middle of its sides.
        let has_room = [-11.5, -3.0, 5.3].iter().all(|&front| {
            [-3.8, 0.0, 3.8].iter().all(|&left| {
                let place = site.at(front, left, 0.0);
                trees::has_room(track, place.x, place.y, 1.0)
            })
        });
        if has_room {
            sites.push(site);
        }
    }
    sites
}

/// Where they stand, tower and nave together.
pub(super) fn chapel_plots(track: &Parts, scene: &Scene) -> Vec<Plot> {
    let plot = |site: &Site| Plot { middle: site.at(-3.85, 0.0, 0.0), sides: [site.front * (7.7 * site.size), site.left * (3.8 * site.size)] };
    sites(track, scene).iter().map(plot).collect()
}

/// The ground that they need.
pub(super) fn slabs(track: &Parts, scene: &Scene) -> Vec<Slab> {
    chapel_plots(track, scene).into_iter().zip(sites(track, scene)).map(|(plot, site)| Slab { plot, tilt: 0.0, deep: PLINTH * site.size }).collect()
}

/// Old oaks beside it.
pub(super) fn chapel_trees(track: &Parts, scene: &Scene, terraces: &Terraces, plots: &[Plot]) -> Vec<Tree> {
    let mut trees = Vec::new();
    for site in sites(track, scene) {
        for (i, (front, left, size)) in [(-3.0, 11.5, 1.35), (-14.0, -8.0, 1.15), (-4.0, -11.5, 0.95)].into_iter().enumerate() {
            let place = site.at(front, left, 0.0);
            let tree = Tree { kind: OAK + i % 2, foot: terraces.land(track, scene, place.x, place.y), turn: 1.7 * i as f64, size: size * site.size.sqrt(), tint: [1.0; 3] };
            // They are large, so only the outer part of a crown may be over a roof.
            if trees::has_room(track, place.x, place.y, trees::WALL_GAP) && plots::is_free(plots, place.x, place.y, 0.6 * trees::reach(&tree)) {
                trees.push(tree);
            }
        }
    }
    trees
}

pub(super) fn chapels(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for (number, site) in sites(track, scene).into_iter().enumerate() {
        let mut builder = Builder::new();
        builder.at_house(Some(Here::alone(CHURCHES + number, "church", site.front, site.left)));
        builder.as_part(Part::CHAPEL, |builder| {
            // From its door to the end of its nave.
            builder.note((Part::CHAPEL, "chapel"), site.at(3.3, 0.0, 0.0), site.front, [6.6, 18.3, 14.3].map(|long| long * site.size), None);
            chapel(&site, builder);
        });
        builder.finish(pieces);
    }
}

fn chapel(site: &Site, builder: &mut Builder) {
    // A cathedral is of stone.
    let wall = PLASTER.scanned(if site.size > 2.0 { STONE_BLOCKS } else { PLASTER_ROUGH });
    let (front, left, up) = (site.front * site.size, site.left * site.size, UP * site.size);
    let block = |builder: &mut Builder, at: (f64, f64, f64), long: f64, wide: f64, high: f64, finish: Finish| {
        builder.block(site.at(at.0, at.1, at.2), front * (0.5 * long), left * (0.5 * wide), high * site.size, finish);
    };
    // The nave from -11 to 0, and the tower before it. A plinth of stone goes into the slope.
    const EAVES: f64 = 4.6;
    const RIDGE: f64 = 8.2;
    block(builder, (-5.5, 0.0, -PLINTH), 11.3, 6.9, PLINTH + 0.7, STONE);
    block(builder, (-5.5, 0.0, 0.7), 11.0, 6.6, EAVES - 0.7, wall);
    for end in [-11.0, 0.0] {
        let corners = [site.at(end, -3.3, EAVES), site.at(end, 3.3, EAVES), site.at(end, 0.0, RIDGE - 0.12)];
        if end == 0.0 { builder.face(&corners, wall) } else { builder.face(&[corners[1], corners[0], corners[2]], wall) }
    }
    // Its roof hangs over by half a metre, and is 15 cm thick.
    for side in [-1.0, 1.0] {
        let (low, wide) = (EAVES - 0.45, 3.75 * side);
        let points = [site.at(-11.5, wide, low), site.at(0.3, wide, low), site.at(0.3, 0.0, RIDGE), site.at(-11.5, 0.0, RIDGE)];
        let mut upper = points;
        if side > 0.0 {
            upper.reverse();
        }
        builder.face(&upper, TILES);
        let lower = [upper[3] - up * 0.15, upper[2] - up * 0.15, upper[1] - up * 0.15, upper[0] - up * 0.15];
        builder.face(&lower, WOOD);
        for (a, b) in [(points[0], points[1]), (points[1], points[2]), (points[3], points[0])] {
            let (a, b) = if side > 0.0 { (b, a) } else { (a, b) };
            builder.face(&[a - up * 0.15, b - up * 0.15, b, a], WOOD);
        }
    }
    // Windows with round heads, three on each side.
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let middle = -2.4 - 3.1 * i as f64;
            arch(builder, site.size, |across, up, out| site.at(middle - across * side, side * (3.3 + out), up), 1.7, 0.42, 2.1);
        }
    }
    // The tower, with a pointed roof.
    const TOWER: f64 = 10.4;
    block(builder, (1.5, 0.0, -PLINTH), 3.9, 3.9, PLINTH + 0.7, STONE);
    block(builder, (1.5, 0.0, 0.7), 3.6, 3.6, TOWER - 0.7, wall);
    for (up, more) in [(6.6, 0.12), (TOWER - 0.15, 0.22)] {
        block(builder, (1.5, 0.0, up), 3.6 + 2.0 * more, 3.6 + 2.0 * more, 0.2, STONE);
    }
    let corner = |i: usize, wide: f64, up: f64| {
        let (a, b) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][i % 4];
        site.at(1.5 + a * wide, b * wide, up)
    };
    for i in 0..4 {
        // First flat, and then steep.
        let ring = [(2.25, TOWER), (1.35, TOWER + 1.3), (0.0, TOWER + 6.6)];
        for pair in ring.windows(2) {
            let ((low, a), (high, b)) = (pair[0], pair[1]);
            let points = [corner(i, low, a), corner(i + 1, low, a), corner(i + 1, high, b), corner(i, high, b)];
            if high > 0.0 { builder.face(&points, SLATE) } else { builder.face(&points[..3], SLATE) }
        }
        let (ahead, wide) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][i];
        let sound = |across: f64, up: f64, out: f64| {
            let far = 1.8 + out;
            site.at(1.5 + ahead * far - wide * across, wide * far + ahead * across, up)
        };
        arch(builder, site.size, sound, 7.6, 0.45, 1.5);
    }
    // The door, two steps before it, and a cross on top.
    let door = |across: f64, up: f64, out: f64| site.at(3.3 + out, across, up);
    shape(builder, door, 0.75, 0.78, 1.75, 0.02, STONE);
    shape(builder, door, 0.75, 0.62, 1.65, 0.05, DOOR);
    block(builder, (3.9, 0.0, -PLINTH), 1.4, 2.4, PLINTH + 0.72, STONE);
    block(builder, (4.8, 0.0, -PLINTH), 1.0, 2.8, PLINTH + 0.35, STONE);
    let top = site.at(1.5, 0.0, TOWER + 6.5);
    builder.bar(top, top + up * 1.3, 0.045 * site.size, GOLD);
    builder.bar(top + up * 0.85 - left * 0.35, top + up * 0.85 + left * 0.35, 0.045 * site.size, GOLD);
}

/// A window in a frame of stone. `place` takes how far to the side, up and out of the wall, in m of a church of the size 1.
fn arch(builder: &mut Builder, size: f64, place: impl Fn(f64, f64, f64) -> Vec3, low: f64, half: f64, high: f64) {
    builder.window_within("arch", &place, [0.0, low], [2.0 * half, high - 0.1, 0.05].map(|long| long * size), |builder| {
        shape(builder, &place, low - 0.12, half + 0.14, high + 0.02, 0.03, STONE);
        shape(builder, &place, low, half, high - 0.1, 0.05, PANE);
    });
}

/// A flat shape with a round head: `half` wide to each side, and `high` up to where the head begins.
fn shape(builder: &mut Builder, place: impl Fn(f64, f64, f64) -> Vec3, low: f64, half: f64, high: f64, out: f64, finish: Finish) {
    const PARTS: usize = 8;
    let mut corners = vec![place(-half, low, out), place(half, low, out)];
    for i in 0..PARTS + 1 {
        let (sine, cosine) = elementary::sin_cos(std::f64::consts::PI * i as f64 / PARTS as f64);
        corners.push(place(half * cosine, low + high - half + half * sine, out));
    }
    builder.face(&corners, finish);
}
