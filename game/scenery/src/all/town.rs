//! Rows of houses along a street. Each one is a box with a roof, and the windows and doors lie on its walls.

use super::{Part, Piece};
use super::blocks;
use super::build::{Builder, Here, SHADE, chance};
use super::country;
use super::facade::{Detail, build, trimmings};
use super::plots::{self, Plot};
use super::scene::{Houses, Lane, Scene};
use super::taste::Taste;
use super::sea;
use super::sight::{Block, Sight};
use super::trees::{self, Tree};
use super::yards;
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
    /// Blocks of about 1900, with shops, bays and a mansard.
    City,
    /// Of our days, with much glass and flat roofs.
    Loft,
    /// By the sea, each by itself, with a veranda.
    Villa,
    /// A shipyard's halls, with roofs like a saw.
    Works,
    /// No houses, but containers. As many floors as they are high at most.
    Containers,
    /// Round ones for oil.
    Tanks,
    /// For the beach, small and bright.
    Huts,
    /// The old town's wall, with battlements and towers.
    Rampart,
    /// A fence and a lawn. With enough depth it is a park with trees.
    Garden,
}

impl Style {
    /// By its number in the file, from 1.
    pub const ALL: [Style; 12] = [
        Style::Town,
        Style::Warehouse,
        Style::Hall,
        Style::City,
        Style::Loft,
        Style::Villa,
        Style::Works,
        Style::Containers,
        Style::Tanks,
        Style::Huts,
        Style::Rampart,
        Style::Garden,
    ];

    /// The least and the most width in m.
    fn widths(self) -> (f64, f64) {
        match self {
            Style::Town => (6.8, 11.5),
            Style::Warehouse => (12.0, 17.0),
            Style::Hall => (22.0, 34.0),
            Style::City => (13.0, 20.0),
            Style::Loft => (17.0, 28.0),
            Style::Villa => (13.0, 16.5),
            Style::Works => (24.0, 36.0),
            Style::Containers => (13.2, 13.6),
            Style::Tanks => (14.0, 19.0),
            Style::Huts => (8.4, 11.2),
            Style::Rampart => (9.0, 11.0),
            Style::Garden => (10.0, 14.0),
        }
    }

    /// A quarter says how wide its own town houses are, and nothing about the rest.
    fn widths_in(self, taste: &Taste) -> (f64, f64) {
        if self == Style::Town { taste.widths.unwrap_or(self.widths()) } else { self.widths() }
    }

    /// One after another without a gap, and in line.
    fn is_closed(self) -> bool {
        matches!(self, Style::Rampart | Style::Garden)
    }

    /// How many floors it has is as its quarter says. Else it is as its row says.
    fn has_floors(self) -> bool {
        matches!(self, Style::Town | Style::Warehouse | Style::City | Style::Loft | Style::Villa)
    }

    /// From one floor to the next.
    pub fn storey(self) -> f64 {
        match self {
            Style::Town => 3.0,
            Style::Warehouse => 2.9,
            Style::Hall => 4.6,
            Style::City => blocks::CITY,
            Style::Loft => blocks::LOFT,
            Style::Villa => blocks::VILLA,
            Style::Works => 8.5,
            Style::Containers => yards::BOX,
            Style::Tanks => 4.0,
            Style::Huts => 2.4,
            Style::Rampart => 5.6,
            Style::Garden => 1.0,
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
    style: Style,
    taste: &'static Taste,
    detail: Detail,
    /// The neighbours whose colour and whose shape it has, by the `index` of the first of them.
    kin: [i64; 2],
}

impl Lot {
    pub fn is_garden(&self) -> bool {
        self.style == Style::Garden
    }

    /// What it hides: nothing behind a lawn, and up to the eaves behind a house.
    fn block(&self) -> Block {
        let top = if self.is_garden() { f64::NEG_INFINITY } else { self.house.foot.z + self.house.high };
        Block { middle: self.house.at(0.0, 0.0, 0.5 * self.house.depth), sides: [self.house.right * self.house.half, self.house.out * (0.5 * self.house.depth)], top }
    }

    /// `number` is that of its block in `sight`, too. Without that, one sees none of its sides.
    fn here(&self, number: usize, sight: Option<&Sight>) -> Here {
        let House { out, right, half, depth, high, .. } = self.house;
        let seen = [(0.0, 0.0, out, right * half), (half, 0.5 * depth, right, out * (0.5 * depth)), (0.0, depth, out * -1.0, right * half), (-half, 0.5 * depth, right * -1.0, out * (0.5 * depth))]
            .map(|(across, back, way, along)| sight.is_some_and(|sight| sight.sees(number, self.house.at(across, 0.0, back), along, way, high)));
        Here { number, kind: self.kind(), out, right, seen }
    }

    fn kind(&self) -> &'static str {
        match self.style {
            Style::Town if self.is_timbered => "timbered",
            Style::Town => "town",
            Style::Warehouse => "warehouse",
            Style::Hall => "hall",
            Style::City => "city",
            Style::Loft => "loft",
            Style::Villa => "villa",
            Style::Works => "works",
            Style::Containers => "containers",
            Style::Tanks => "tanks",
            Style::Huts => "huts",
            Style::Rampart => "rampart",
            Style::Garden => "garden",
        }
    }

    fn dice(&self, use_of: u64) -> f64 {
        // Scans: about as far from the neighbours as can be, so that two of five, side by side in a list, never come three times
        // in a row, and one of three never twice. The steps are the golden section and the root of 2.
        if let 58 | 59 = use_of {
            let step = if use_of == 58 { 0.618_034 } else { 0.414_214 };
            return (dice(0, self.row, use_of) + step * self.index as f64).fract();
        }
        let who = match use_of {
            11 | 12 => self.kin[0],
            13 | 14 => self.kin[1],
            _ => self.index,
        };
        dice(who, self.row, use_of)
    }
}

fn dice(index: i64, row: usize, use_of: u64) -> f64 {
    chance(index, row as i64, 500 + use_of)
}

pub(super) fn houses(track: &Parts, scene: &Scene, for_kits: bool, pieces: &mut Vec<Piece>) {
    let lots = lots(track, scene);
    // In the order of the file, so that a house has the same number each time.
    let numbers: Vec<(usize, i64)> = lots.iter().map(|lot| (lot.row, lot.index)).collect();
    let sight = for_kits.then(|| Sight::new(&track.lay.line, lots.iter().map(Lot::block).collect()));
    for number in 0..scene.houses.len() + scene.lanes.len() {
        let mine: Vec<&Lot> = lots.iter().filter(|lot| lot.row == number).collect();
        for some in mine.chunks(TOGETHER) {
            // The walls throw shadows. What lies on them doesn't have to.
            let (mut walls, mut details, mut shade) = (Builder::new(), Builder::new(), Builder::new());
            // What only photographs show.
            let (mut photo_walls, mut photo) = (Builder::new(), Builder::new());
            for lot in some {
                let here = lot.here(numbers.iter().position(|&number| number == (lot.row, lot.index)).unwrap_or(0), sight.as_ref());
                walls.note_house(lot.house.foot, here, [2.0 * lot.house.half, lot.house.high, lot.house.depth]);
                // The glass of modern houses is a part of their walls.
                let here = if lot.style == Style::Loft { None } else { Some(here) };
                walls.at_house(here);
                details.at_house(here);
                // What is on a side that a neighbour hides, nobody sees.
                let free = [-1.0, 1.0].map(|side| {
                    mine.iter().filter(|other| other.index != lot.index).filter_map(|other| lot.house.covered(side, &other.house)).fold(-lot.house.down, f64::max)
                });
                build(&lot.house, lot.style, lot.floors, [lot.is_gabled, lot.is_timbered], free, (lot.taste, lot.detail), &|use_of: u64| lot.dice(use_of), [&mut walls, &mut details, &mut photo_walls, &mut photo]);
                if lot.detail == Detail::Whole {
                    trimmings(&lot.house, lot.style, lot.is_gabled, free, lot.taste, &|use_of: u64| lot.dice(use_of), &mut photo);
                }
                // Where a neighbour's front or back goes on, so does its shade.
                let goes_on = [(-1.0, 0.6), (1.0, 0.6), (1.0, lot.house.depth - 0.6), (-1.0, lot.house.depth - 0.6)]
                    .map(|(side, back)| mine.iter().any(|other| other.index != lot.index && lot.house.touches(side, back, &other.house)));
                if !lot.is_garden() {
                    // The shade goes with the huts, or it would lie bare on the sand where others take their place.
                    let part = if lot.style == Style::Huts { Part::HUTS } else { 0 };
                    shade.as_part(part, |shade| foot_shade(track, &lot.house, free, goes_on, shade));
                }
                if details.triangles() > MANY {
                    std::mem::replace(&mut details, Builder::new()).finish_flat(pieces);
                }
                if photo.triangles() > MANY {
                    std::mem::replace(&mut photo, Builder::new()).finish_photo(false, pieces);
                }
            }
            walls.finish(pieces);
            details.finish_flat(pieces);
            photo_walls.finish_photo(true, pieces);
            photo.finish_photo(false, pieces);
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
/// other one gets less deep or is left out. Lanes have their place before all rows, which leave them open.
pub(super) fn lots(track: &Parts, scene: &Scene) -> Vec<Lot> {
    let mut before = plots::landmarks(track, scene);
    let ways: Vec<Option<Way>> = scene.lanes.iter().map(|lane| Way::of(track, lane)).collect();
    before.extend(ways.iter().flatten().map(Way::plot));
    let mut lots = Vec::new();
    for (number, (lane, way)) in scene.lanes.iter().zip(&ways).enumerate() {
        if let Some(way) = way {
            beside_lane(track, scene, lane, way, scene.houses.len() + number, &before, &mut lots);
        }
    }
    for (number, row) in scene.houses.iter().enumerate() {
        street(track, scene, row, number, &before, &mut lots);
    }
    lots
}

/// Where a lane or a square is.
struct Way {
    /// In the middle, at the wall's face.
    foot: Vec3,
    /// Along the road, and away from it. Both are level.
    along: Vec3,
    away: Vec3,
    half: f64,
    deep: f64,
}

impl Way {
    fn of(track: &Parts, lane: &Lane) -> Option<Way> {
        let at = track.lay.line.frame_at(lane.at);
        let face = country::wall(track, lane.at, lane.side)?;
        let point = |offset: f64| {
            let (x, y) = at.point(SIGNS[lane.side] * offset * at.level);
            math::vec3(x, y, 0.0)
        };
        let foot = point(face);
        let away = (point(face + 10.0) - foot).normalized_or(math::LEFT);
        Some(Way { foot, along: away.cross(UP), away, half: 0.5 * lane.wide, deep: lane.deep })
    }

    fn plot(&self) -> Plot {
        let half = 0.5 * self.deep;
        Plot { middle: self.foot + self.away * half, sides: [self.along * self.half, self.away * half] }
    }
}

/// Houses on both sides of a lane, from behind the road's own on, and some at its end that look back to the road. They are
/// like those of the first row there.
fn beside_lane(track: &Parts, scene: &Scene, lane: &Lane, way: &Way, number: usize, before: &[Plot], lots: &mut Vec<Lot>) {
    let whole = track.lay.line.length;
    let rows = scene.houses.iter().filter(|row| !row.style.is_closed() && row.side == lane.side && row.range.holds(lane.at, whole));
    let Some(row) = rows.min_by(|a, b| a.offset.total_cmp(&b.offset)) else { return };
    let taste = scene.taste(lane.at, lane.side, whole);
    let (narrow, wide) = row.style.widths_in(taste);
    // From where, which way, and how far. From the lane, each row goes to the right.
    let first = row.offset + 1.1 * row.depth + taste.back + 0.5;
    let near = way.foot + way.away * first;
    let far = way.foot + way.away * way.deep;
    let edge = way.along * (way.half + 0.1);
    let more = way.along * 12.0;
    let sides = [(far - edge, near - edge), (near + edge, far + edge), (far + edge + more, far - edge - more)];
    let mut index = 0;
    for (index_of_side, (from, to)) in sides.into_iter().enumerate() {
        // Seen from the lane, what is at its left has to go to the right in the same way as at its end.
        let (from, to) = if (to - from).cross(UP).dot(way.foot + way.away * (0.5 * way.deep) - from) < 0.0 { (to, from) } else { (from, to) };
        let reach = (to - from).length();
        // A short lane ends before it is past the road's own houses.
        if first >= way.deep && index_of_side < 2 {
            continue;
        }
        let ahead = (to - from).normalized_or(math::FORWARD);
        let mut past = 0.0;
        while past < reach - narrow {
            index += 1;
            let width = blend(narrow, wide, dice(index, number, 0)).min(reach - past);
            let [left, right] = [past, past + width].map(|along| {
                let place = from + ahead * along;
                country::ground(track, place.x, place.y)
            });
            past += width;
            let site = Site { left, right, kin: [index; 2], depth: 10.0_f64.min(row.depth), floors: row.floors, style: row.style, taste, detail: Detail::Whole };
            settle(track, scene, &site, (number, index), before, lots);
        }
    }
}

/// The ground of all lanes and squares.
pub(super) fn lane_plots(track: &Parts, scene: &Scene) -> Vec<Plot> {
    scene.lanes.iter().filter_map(|lane| Way::of(track, lane)).map(|way| way.plot()).collect()
}

/// A gap in a row of town houses that is at least so wide in m is a square with trees.
const SQUARE: f64 = 20.0;

/// Beeches in two lines on each square, along its houses.
pub(super) fn square_trees(track: &Parts, scene: &Scene, plots: &[Plot]) -> Vec<Tree> {
    let whole = track.lay.line.length;
    let mut all = Vec::new();
    for lane in scene.lanes.iter().filter(|lane| lane.wide >= SQUARE) {
        let is_of_town = scene.houses.iter().any(|row| row.style == Style::Town && row.side == lane.side && row.range.holds(lane.at, whole));
        let Some(way) = Way::of(track, lane).filter(|_| is_of_town) else { continue };
        let count = ((way.deep - 8.0) / 8.5).max(1.0) as i64;
        for i in 0..2 * count {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let place = way.foot + way.along * (side * (way.half - 6.5)) + way.away * (7.0 + 8.5 * (i / 2) as f64);
            let bright = 0.92 + 0.16 * chance(i, 3, 700);
            let turn = std::f64::consts::TAU * chance(i, 1, 700);
            let tree = Tree { kind: trees::BEECH + (i / 2 % 2) as usize, foot: country::ground(track, place.x, place.y), turn, size: 0.55 + 0.1 * chance(i, 2, 700), tint: [bright; 3] };
            if trees::has_room(track, place.x, place.y, trees::WALL_GAP) && plots::is_free(plots, place.x, place.y, 0.6 * trees::reach(&tree)) {
                all.push(tree);
            }
        }
    }
    all
}

/// Beeches on the lawns that are deep enough: a park.
pub(super) fn park_trees(track: &Parts, scene: &Scene, plots: &[Plot]) -> Vec<Tree> {
    let mut all = Vec::new();
    for lot in lots(track, scene).iter().filter(|lot| lot.is_garden() && lot.house.depth > 14.0) {
        let count = ((lot.house.depth - 7.0) / 9.0).ceil() as i64;
        for i in 0..count {
            let dice = |use_of: u64| chance(lot.index * 16 + i, lot.row as i64, 720 + use_of);
            let place = lot.house.at((dice(0) - 0.5) * lot.house.half, 0.12, 6.0 + 9.0 * i as f64 + 2.0 * dice(1));
            let bright = 0.9 + 0.2 * dice(3);
            let tree = Tree { kind: trees::BEECH + (dice(4) < 0.5) as usize, foot: place, turn: std::f64::consts::TAU * dice(5), size: 0.7 + 0.25 * dice(2), tint: [bright; 3] };
            if trees::has_room(track, place.x, place.y, trees::WALL_GAP) && plots::is_free(plots, place.x, place.y, 0.6 * trees::reach(&tree)) {
                all.push(tree);
            }
        }
    }
    all
}

/// How many rows of houses stand before this one at a place.
fn rows_before(scene: &Scene, row: &Houses, distance: f64, whole: f64) -> usize {
    scene.houses.iter().filter(|other| other.side == row.side && other.style != Style::Garden && other.offset < row.offset && other.range.holds(distance, whole)).count()
}

/// Whether a corner turns to this side near here. The walls are low, so who drives would look across it through a gap.
fn is_inside(track: &Parts, distance: f64, side: usize) -> bool {
    let line = &track.lay.line;
    (-6..=6).any(|i| SIGNS[side] * line.frame_at(line.wrapped(distance + 10.0 * i as f64)).curvature > 0.004)
}

fn street(track: &Parts, scene: &Scene, row: &Houses, number: usize, before: &[Plot], lots: &mut Vec<Lot>) {
    let line = &track.lay.line;
    let sign = SIGNS[row.side];
    let mut past = 0.0;
    let mut index = 0;
    // The first of the neighbours who belong together, and how many of them are still to come.
    let (mut first, mut to_come) = (0, 0);
    while past < row.range.reach {
        index += 1;
        let dice = |use_of: u64| dice(index, number, use_of);
        // Two quarters mix a little where they meet.
        let here = line.wrapped(row.range.from + past + 24.0 * (dice(50) - 0.5));
        let taste = scene.taste(here, row.side, line.length);
        if to_come == 0 {
            if index > 1 && !row.style.is_closed() && dice(51) < taste.gaps.0 && !is_inside(track, here, row.side) {
                past += blend(taste.gaps.1, taste.gaps.2, dice(52));
            }
            first = index;
            to_come = blend(taste.together.0, taste.together.1 + 0.999, dice(53)) as usize;
        }
        to_come = to_come.saturating_sub(1);
        let of_first = |use_of: u64| self::dice(first, number, use_of);
        let kin = [(54, taste.one_colour), (55, taste.one_shape)].map(|(use_of, share)| if of_first(use_of) < share && dice(56) >= taste.odd { first } else { index });
        let (narrow, wide) = row.style.widths_in(taste);
        let width = blend(narrow, wide, dice(0));
        let start = line.wrapped(row.range.from + past);
        // In a bend, the houses' side is shorter or longer than the road.
        let offset = |distance: f64| country::wall(track, distance, row.side).map(|face| face + row.offset + if row.style.is_closed() { 0.0 } else { taste.back * dice(57) });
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
        let detail = if rows_before(scene, row, middle, line.length) < 2 { Detail::Whole } else { Detail::Little };
        let site = Site { left, right, kin, depth: row.depth, floors: row.floors, style: row.style, taste, detail };
        settle(track, scene, &site, (number, index), before, lots);
    }
}

/// Where a house is to stand, and what is known of it.
struct Site {
    /// The ends of its front, as one sees them from the street.
    left: Vec3,
    right: Vec3,
    kin: [i64; 2],
    depth: f64,
    floors: usize,
    style: Style,
    taste: &'static Taste,
    detail: Detail,
}

/// Puts a house there if it has room.
fn settle(track: &Parts, scene: &Scene, site: &Site, (number, index): (usize, i64), before: &[Plot], lots: &mut Vec<Lot>) {
    let Site { style, taste, kin, .. } = *site;
    let dice = |use_of: u64| dice(index, number, use_of);
    let of_kin = |use_of: u64| self::dice(kin[1], number, use_of);
    let way = site.right - site.left;
    let across = math::vec3(way.x, way.y, 0.0).normalized_or(math::FORWARD);
    let out = across.cross(UP);
    let half = 0.5 * way.length();
    let foot = (site.left + site.right) * 0.5;
    let plot = |depth: f64| Plot { middle: foot - out * (0.5 * depth), sides: [across * half, out * (0.5 * depth)] };
    let is_free = |plot: &Plot| before.iter().chain(lots.iter().map(|lot: &Lot| &lot.plot)).all(|other| plot.overlap(other) < TOUCH);
    let whole = if style.is_closed() { site.depth } else { site.depth * (0.9 + 0.2 * dice(1)) };
    let Some(depth) = [1.0, 0.75, 0.55].into_iter().map(|share| share * whole).find(|&depth| is_free(&plot(depth))) else { return };
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    // A villa stands behind its veranda.
    let mut has_room = half > 2.5 && (style != Style::Villa || depth > 7.0);
    for back in [0.0, 0.5, 1.0] {
        for aside in [-1.0, 0.0, 1.0] {
            let place = foot + across * (aside * half) - out * (back * depth);
            let ground = country::ground(track, place.x, place.y).z;
            low = low.min(ground);
            high = if back == 0.0 || style == Style::Garden { high.max(ground) } else { high };
            has_room &= trees::has_room_for_house(track, place.x, place.y, WALL_GAP) && sea::inland(&scene.shores, place.x, place.y) > SEA_GAP;
        }
    }
    if !has_room {
        return;
    }
    let (least, most) = taste.floors;
    let more = if style.has_floors() { (of_kin(2) * (most - least + 1.0)).floor() + least } else { 0.0 };
    let floors = (site.floors as f64 + more).max(1.0);
    let steep = match style {
        Style::Town => blend(taste.steep.0, taste.steep.1, of_kin(3)),
        Style::Warehouse => blend(0.8, 1.1, of_kin(3)),
        _ => 0.32,
    };
    let is_gabled = match style {
        Style::Town => of_kin(4) < taste.gabled,
        _ => true,
    };
    let roof = match style {
        Style::Town | Style::Warehouse | Style::Hall => steep * if is_gabled { half } else { (0.5 * depth).min(4.5) },
        // Some have a flat one.
        Style::City if of_kin(4) < 0.68 => 3.3,
        Style::Villa => blend(3.4, 4.8, of_kin(3)),
        Style::Works => yards::TEETH,
        _ => 0.0,
    };
    let house = House {
        foot: math::vec3(foot.x, foot.y, high),
        right: across,
        out,
        half,
        depth,
        high: 0.5 + floors * style.storey() + 0.35 * of_kin(5),
        roof,
        down: high - low + 0.5,
    };
    let is_timbered = style == Style::Town && dice(30) < taste.timbered;
    lots.push(Lot { row: number, index, house, floors: floors as usize, is_gabled, is_timbered, plot: plot(depth), style, taste, detail: site.detail, kin });
}
