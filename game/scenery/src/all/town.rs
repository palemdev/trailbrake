//! Rows of houses along a street. Each one is a box with a roof, and the windows and doors lie on its walls.

use super::Piece;
use super::build::{Builder, SHADE, chance};
use super::country;
use super::facade::build;
use super::plots::{self, Plot};
use super::scene::{Houses, Scene};
use super::sea;
use super::trees;
use math::{UP, Vec3, ZERO, blend};
use track::parts::{Parts, SIGNS};

/// How a row's houses are built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Style {
    /// Narrow, with plaster in many colours and gables of all kinds.
    Town,
    /// Old warehouses of brick, with a gable to the street, rows of small windows and doors for goods above each other.
    Warehouse,
    /// Low halls of steel and brick.
    Hall,
}

impl Style {
    /// By its number in the file, from 1.
    pub const ALL: [Style; 3] = [Style::Town, Style::Warehouse, Style::Hall];

    /// The least and the most width in m.
    fn widths(self) -> (f64, f64) {
        match self {
            Style::Town => (6.8, 11.5),
            Style::Warehouse => (12.0, 17.0),
            Style::Hall => (22.0, 34.0),
        }
    }

    /// From one floor to the next.
    pub fn storey(self) -> f64 {
        match self {
            Style::Town => 3.0,
            Style::Warehouse => 2.9,
            Style::Hall => 4.6,
        }
    }
}

/// One building, seen from the street: across to the right, up, and out of its front.
pub(super) struct House {
    /// The middle of the front's foot.
    pub foot: Vec3,
    pub right: Vec3,
    pub out: Vec3,
    /// Half of its width.
    pub half: f64,
    pub depth: f64,
    /// Up to the eaves.
    pub high: f64,
    /// From the eaves to the ridge.
    pub roof: f64,
    /// How far its walls go down below the foot, since the ground isn't level.
    pub down: f64,
}

impl House {
    /// `back` is how far behind the front.
    pub fn at(&self, across: f64, up: f64, back: f64) -> Vec3 {
        self.foot + self.right * across + UP * up - self.out * back
    }

    /// Whether another house stands right beside this one's side, so far behind its front.
    fn touches(&self, side: f64, back: f64, other: &House) -> bool {
        let way = self.at(side * (self.half + 0.4), 0.0, back) - other.foot;
        let behind = ZERO - way;
        way.dot(other.right).abs() < other.half + 0.2 && behind.dot(other.out) > -0.6 && behind.dot(other.out) < other.depth + 0.2
    }

    /// Up to where another house hides this one's side, above this one's foot. `None` if it stands free there.
    fn covered(&self, side: f64, other: &House) -> Option<f64> {
        if self.touches(side, 0.6, other) && self.touches(side, self.depth - 0.6, other) { Some(other.foot.z + other.high - self.foot.z) } else { None }
    }
}

/// So many houses are in one mesh.
const TOGETHER: usize = 5;
/// With more triangles than this, what lies on their walls goes on in another mesh.
const MANY: usize = 2500;
/// The least room between a house and a wall of the track, and between a house and the sea, in m.
const WALL_GAP: f64 = 3.0;
const SEA_GAP: f64 = 4.0;

/// Neighbours in a bend may go so far into each other, in m, where nobody sees it.
const TOUCH: f64 = 0.4;

/// How far the shade at their feet lies above the ground, in m, whose mesh is coarser away from the track.
const SHADE_ABOVE: f64 = 0.07;

/// A house with its place, before it is built.
pub(super) struct Lot {
    /// Of its row, from 0.
    pub row: usize,
    /// In its row, for its dice.
    index: i64,
    house: House,
    floors: usize,
    is_gabled: bool,
    /// Beams are to be seen in its walls.
    is_timbered: bool,
    pub plot: Plot,
}

fn dice(index: i64, row: usize, use_of: u64) -> f64 {
    chance(index, row as i64, 500 + use_of)
}

pub(super) fn houses(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    let lots = lots(track, scene);
    for (number, row) in scene.houses.iter().enumerate() {
        let mine: Vec<&Lot> = lots.iter().filter(|lot| lot.row == number).collect();
        for some in mine.chunks(TOGETHER) {
            // The walls throw shadows. What lies on them doesn't have to.
            let (mut walls, mut details, mut shade) = (Builder::new(), Builder::new(), Builder::new());
            for lot in some {
                // What is on a side that a neighbour hides, nobody sees.
                let free = [-1.0, 1.0].map(|side| {
                    mine.iter().filter(|other| other.index != lot.index).filter_map(|other| lot.house.covered(side, &other.house)).fold(-lot.house.down, f64::max)
                });
                build(&lot.house, row.style, lot.floors, [lot.is_gabled, lot.is_timbered], free, &|use_of: u64| dice(lot.index, number, use_of), &mut walls, &mut details);
                // Where a neighbour's front or back goes on, so does its shade.
                let goes_on = [(-1.0, 0.6), (1.0, 0.6), (1.0, lot.house.depth - 0.6), (-1.0, lot.house.depth - 0.6)]
                    .map(|(side, back)| mine.iter().any(|other| other.index != lot.index && lot.house.touches(side, back, &other.house)));
                foot_shade(track, &lot.house, free, goes_on, &mut shade);
                if details.triangles() > MANY {
                    std::mem::replace(&mut details, Builder::new()).finish_flat(pieces);
                }
            }
            walls.finish(pieces);
            details.finish_flat(pieces);
            shade.finish_net(pieces);
        }
    }
}

/// On the ground round a house, but not where a neighbour stands. `free` is as for `build`, and `goes_on` says at which
/// corners the row of houses does.
fn foot_shade(track: &Parts, house: &House, free: [f64; 2], goes_on: [bool; 4], builder: &mut Builder) {
    let (half, depth) = (house.half, house.depth);
    // Round the house, counterclockwise from above: the front, its right side, the back and the left one.
    let corners = [(-half, 0.0), (half, 0.0), (half, depth), (-half, depth)];
    let out = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let is_free = [true, free[1] <= 0.0, true, free[0] <= 0.0];
    for i in 0..4 {
        if !is_free[i] {
            continue;
        }
        let j = (i + 1) % 4;
        let count = ((corners[j].0 - corners[i].0).abs().max((corners[j].1 - corners[i].1).abs()) / 3.0).ceil().max(1.0) as usize;
        // The front and the back get wider away from the house only at a free corner.
        let wider = [i, j].map(|corner| if i % 2 == 0 && goes_on[corner] { 0.0 } else { out[corner].0 });
        let point = |step: usize, away: f64| {
            let share = step as f64 / count as f64;
            let across = blend(corners[i].0 + away * wider[0], corners[j].0 + away * wider[1], share);
            let back = blend(corners[i].1 + away * out[i].1, corners[j].1 + away * out[j].1, share);
            let place = house.at(across, 0.0, back);
            country::ground(track, place.x, place.y)
        };
        for step in 0..count {
            builder.shade(SHADE.map(|(away, _)| [point(step + 1, away), point(step, away)]), SHADE_ABOVE);
        }
    }
}

/// All houses that have room. Of two that would cut into each other, the one that comes first in the file stays, and the
/// other one gets less deep or is left out.
pub(super) fn lots(track: &Parts, scene: &Scene) -> Vec<Lot> {
    let before = plots::landmarks(track, scene);
    let mut lots = Vec::new();
    for (number, row) in scene.houses.iter().enumerate() {
        street(track, scene, row, number, &before, &mut lots);
    }
    lots
}

fn street(track: &Parts, scene: &Scene, row: &Houses, number: usize, before: &[Plot], lots: &mut Vec<Lot>) {
    let line = &track.lay.line;
    let sign = SIGNS[row.side];
    let (narrow, wide) = row.style.widths();
    let mut past = 0.0;
    let mut index = 0;
    while past < row.range.reach {
        index += 1;
        let dice = |use_of: u64| dice(index, number, use_of);
        let width = blend(narrow, wide, dice(0));
        let start = line.wrapped(row.range.from + past);
        // In a bend, the houses' side is shorter or longer than the road.
        let offset = |distance: f64| country::wall(track, distance, row.side).map(|face| face + row.offset);
        let Some(near) = offset(start) else {
            past += width;
            continue;
        };
        let stretch = (1.0 - sign * near * line.frame_at(line.wrapped(start + 0.5 * width)).curvature).max(0.25);
        let reach = width / stretch;
        past += reach;
        if past > row.range.reach + 0.3 * reach {
            break;
        }
        let end = line.wrapped(start + reach);
        let middle = line.wrapped(start + 0.5 * reach);
        // As far back as the wall is anywhere before it.
        let (Some(half_way), Some(far)) = (offset(middle), offset(end)) else { continue };
        let front = near.max(half_way).max(far);
        let corner = |distance: f64| {
            let at = line.frame_at(distance);
            let (x, y) = at.point(sign * front * at.level);
            country::ground(track, x, y)
        };
        let (a, b) = (corner(start), corner(end));
        // From the street, the way of the road goes to the right for houses on the left.
        let (left, right) = if row.side == 0 { (a, b) } else { (b, a) };
        let way = right - left;
        let across = math::vec3(way.x, way.y, 0.0).normalized_or(math::FORWARD);
        let out = across.cross(UP);
        let half = 0.5 * way.length();
        let foot = (a + b) * 0.5;
        let plot = |depth: f64| Plot { middle: foot - out * (0.5 * depth), sides: [across * half, out * (0.5 * depth)] };
        let is_free = |plot: &Plot| before.iter().chain(lots.iter().map(|lot: &Lot| &lot.plot)).all(|other| plot.overlap(other) < TOUCH);
        let whole = row.depth * (0.9 + 0.2 * dice(1));
        let Some(depth) = [1.0, 0.75, 0.55].into_iter().map(|share| share * whole).find(|&depth| is_free(&plot(depth))) else { continue };
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut has_room = half > 2.5;
        for back in [0.0, 0.5, 1.0] {
            for aside in [-1.0, 0.0, 1.0] {
                let place = foot + across * (aside * half) - out * (back * depth);
                let ground = country::ground(track, place.x, place.y).z;
                low = low.min(ground);
                high = if back == 0.0 { high.max(ground) } else { high };
                has_room &= trees::has_room_for_house(track, place.x, place.y, WALL_GAP) && sea::inland(&scene.shores, place.x, place.y) > SEA_GAP;
            }
        }
        if !has_room {
            continue;
        }
        let floors = (row.floors as f64 + if row.style == Style::Hall { 0.0 } else { (dice(2) * 3.0).floor() - 1.0 }).max(1.0);
        let steep = match row.style {
            Style::Town => blend(1.0, 1.45, dice(3)),
            Style::Warehouse => blend(0.8, 1.1, dice(3)),
            Style::Hall => 0.32,
        };
        let is_gabled = match row.style {
            Style::Town => dice(4) < 0.62,
            _ => true,
        };
        let house = House {
            foot: math::vec3(foot.x, foot.y, high),
            right: across,
            out,
            half,
            depth,
            high: 0.5 + floors * row.style.storey() + 0.35 * dice(5),
            roof: steep * if is_gabled { half } else { (0.5 * depth).min(4.5) },
            down: high - low + 0.5,
        };
        lots.push(Lot { row: number, index, house, floors: floors as usize, is_gabled, is_timbered: row.style == Style::Town && dice(30) < 0.2, plot: plot(depth) });
    }
}
