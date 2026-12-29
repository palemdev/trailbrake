//! Rows of houses along a street. Each one is a box with a roof, and the windows and doors lie on its walls.

use super::Piece;
use super::build::{Builder, SHADE, chance};
use super::country;
use super::plots::{self, Plot};
use super::scene::{Houses, Scene};
use super::sea;
use super::trees;
use math::{UP, Vec3, ZERO, blend};
use tb_types::{Finish, Material};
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
    fn storey(self) -> f64 {
        match self {
            Style::Town => 3.0,
            Style::Warehouse => 2.9,
            Style::Hall => 4.6,
        }
    }
}

const PLASTERS: [[f64; 3]; 9] = [
    [0.68, 0.63, 0.52],
    [0.70, 0.52, 0.27],
    [0.56, 0.25, 0.16],
    [0.38, 0.47, 0.45],
    [0.73, 0.70, 0.64],
    [0.62, 0.43, 0.32],
    [0.33, 0.41, 0.52],
    [0.60, 0.57, 0.38],
    [0.48, 0.19, 0.13],
];
const BRICKS: [[f64; 3]; 4] = [[0.270, 0.098, 0.062], [0.215, 0.078, 0.052], [0.330, 0.140, 0.085], [0.180, 0.085, 0.065]];
const SHEETS: [[f64; 3]; 4] = [[0.30, 0.34, 0.37], [0.13, 0.23, 0.31], [0.42, 0.41, 0.38], [0.23, 0.10, 0.08]];
const TILES: [[f64; 3]; 4] = [[0.255, 0.085, 0.046], [0.200, 0.072, 0.044], [0.290, 0.120, 0.068], [0.070, 0.072, 0.080]];
const PANE: Finish = Finish::new(Material::Glass, [0.028, 0.036, 0.044]);
const FRAME: Finish = Finish::new(Material::Plain, [0.74, 0.73, 0.69]);
const TRIM: Finish = Finish::new(Material::Concrete, [0.50, 0.47, 0.41]);
const PLINTH: Finish = Finish::new(Material::Concrete, [0.23, 0.22, 0.205]);
const WOOD: Finish = Finish::new(Material::Plain, [0.095, 0.060, 0.040]);
const DOORS: [[f64; 3]; 4] = [[0.045, 0.110, 0.075], [0.125, 0.040, 0.030], [0.030, 0.065, 0.125], [0.110, 0.066, 0.036]];
/// Of old beams, of iron, and of what grows in the boxes under windows.
const TIMBER: Finish = Finish::new(Material::Plain, [0.085, 0.052, 0.034]);
const IRON: Finish = Finish::new(Material::Steel, [0.060, 0.064, 0.070]);
const LEAVES: Finish = Finish::new(Material::Plain, [0.050, 0.120, 0.030]);
const FLOWERS: [[f64; 3]; 3] = [[0.55, 0.035, 0.040], [0.62, 0.20, 0.28], [0.66, 0.42, 0.05]];
const SIGNS_OF_SHOPS: [[f64; 3]; 5] = [[0.035, 0.115, 0.070], [0.42, 0.045, 0.035], [0.045, 0.090, 0.220], [0.58, 0.38, 0.08], [0.070, 0.066, 0.060]];
const AWNINGS: [[f64; 3]; 4] = [[0.52, 0.055, 0.045], [0.055, 0.22, 0.13], [0.62, 0.54, 0.38], [0.06, 0.13, 0.30]];

/// One building, seen from the street: across to the right, up, and out of its front.
struct House {
    /// The middle of the front's foot.
    foot: Vec3,
    right: Vec3,
    out: Vec3,
    /// Half of its width.
    half: f64,
    depth: f64,
    /// Up to the eaves.
    high: f64,
    /// From the eaves to the ridge.
    roof: f64,
    /// How far its walls go down below the foot, since the ground isn't level.
    down: f64,
}

impl House {
    /// `back` is how far behind the front.
    fn at(&self, across: f64, up: f64, back: f64) -> Vec3 {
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

fn pick(colours: &[[f64; 3]], dice: f64) -> [f64; 3] {
    colours[((dice * colours.len() as f64) as usize).min(colours.len() - 1)]
}

/// `free` is from how high up one sees the left side and the right one.
fn build(house: &House, style: Style, floors: usize, [is_gabled, is_timbered]: [bool; 2], free: [f64; 2], dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    let shade = 0.85 + 0.25 * dice(10);
    let coat = match style {
        // White or yellowish between the beams.
        Style::Town if is_timbered => Finish::new(Material::Plain, PLASTERS[if dice(12) < 0.6 { 4 } else { 0 }]),
        Style::Town if dice(11) < 0.8 => Finish::new(Material::Plain, pick(&PLASTERS, dice(12))),
        Style::Hall if dice(11) < 0.6 => Finish::new(Material::Steel, pick(&SHEETS, dice(12))),
        _ => Finish::new(Material::Concrete, pick(&BRICKS, dice(12))),
    }
    .times(shade);
    let tiles = match style {
        Style::Hall => Finish::new(Material::Steel, [0.20, 0.205, 0.21]),
        _ => Finish::new(Material::Plain, pick(&TILES, dice(13))),
    };
    let at = |across: f64, up: f64, back: f64| house.at(across, up, back);
    let (half, depth, high, ridge) = (house.half, house.depth, house.high, house.high + house.roof);
    // Less sky gets to the foot of a wall, between the houses.
    let wall = |builder: &mut Builder, corners: [Vec3; 4]| {
        let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalized_or(UP);
        let shades = [0.55, 0.55, 0.95, 0.95];
        let mut points = [0; 4];
        for i in 0..4 {
            points[i] = builder.vertex(corners[i], normal, coat.seeing(shades[i]));
        }
        builder.quad(points[0], points[1], points[2], points[3]);
    };
    let low = -house.down;
    wall(walls, [at(-half, low, 0.0), at(half, low, 0.0), at(half, high, 0.0), at(-half, high, 0.0)]);
    wall(walls, [at(half, low, 0.0), at(half, low, depth), at(half, high, depth), at(half, high, 0.0)]);
    wall(walls, [at(half, low, depth), at(-half, low, depth), at(-half, high, depth), at(half, high, depth)]);
    wall(walls, [at(-half, low, depth), at(-half, low, 0.0), at(-half, high, 0.0), at(-half, high, depth)]);
    // The roof hangs over by `HANG`, but not into the neighbour.
    const HANG: f64 = 0.35;
    // Steps of brick or plaster hide the roof's front.
    let is_stepped = is_gabled && !is_timbered && style != Style::Hall && dice(14) < 0.42;
    if is_gabled {
        walls.face(&[at(-half, high, 0.0), at(half, high, 0.0), at(0.0, ridge, 0.0)], coat);
        walls.face(&[at(half, high, depth), at(-half, high, depth), at(0.0, ridge, depth)], coat);
        let (near, far) = (if is_stepped { 0.0 } else { -HANG }, depth + HANG);
        walls.face(&[at(half, high, near), at(half, high, far), at(0.0, ridge, far), at(0.0, ridge, near)], tiles);
        walls.face(&[at(-half, high, far), at(-half, high, near), at(0.0, ridge, near), at(0.0, ridge, far)], tiles);
        if !is_stepped {
            for side in [-1.0, 1.0] {
                // The board along the roof's edge.
                let (foot, top) = (at(side * half, high, near - 0.01), at(0.0, ridge, near - 0.01));
                let drop = UP * -0.28;
                let corners = if side < 0.0 { [foot + drop, top + drop, top, foot] } else { [top + drop, foot + drop, foot, top] };
                details.face(&corners, if style == Style::Hall { coat.times(0.7) } else { FRAME.times(0.9) });
            }
        }
    } else {
        let middle = 0.5 * depth;
        for side in [-1.0, 1.0] {
            let corners = [at(side * half, high, middle - side * middle), at(side * half, high, middle + side * middle), at(side * half, ridge, middle)];
            walls.face(&corners, coat);
        }
        let hang = high - HANG * house.roof / middle;
        walls.face(&[at(-half, hang, -HANG), at(half, hang, -HANG), at(half, ridge, middle), at(-half, ridge, middle)], tiles);
        walls.face(&[at(half, hang, depth + HANG), at(-half, hang, depth + HANG), at(-half, ridge, middle), at(half, ridge, middle)], tiles);
        // The gutter's side, and a dormer or two.
        details.face(&[at(-half, hang - 0.18, -HANG), at(half, hang - 0.18, -HANG), at(half, hang, -HANG), at(-half, hang, -HANG)], FRAME.times(0.8));
        let dormers = if dice(15) < 0.7 { (half / 2.6) as usize } else { 0 };
        for i in 0..dormers {
            let across = (2.0 * (i as f64 + 0.5) / dormers as f64 - 1.0) * half;
            dormer(house, across, middle, coat, tiles, walls, details);
        }
    }
    if is_stepped {
        steps(house, coat, walls);
    }
    if style != Style::Hall {
        let across = half * (0.35 + 0.3 * dice(16)) * if dice(17) < 0.5 { -1.0 } else { 1.0 };
        let back = depth * (0.3 + 0.4 * dice(18));
        let up = if is_gabled { ridge - house.roof * across.abs() / half } else { ridge - house.roof * (2.0 * back / depth - 1.0).abs() };
        walls.block(at(across, up - 0.5, back), house.right * 0.35, house.out * 0.3, 2.0, Finish::new(Material::Concrete, BRICKS[1]));
    }
    let look = Look::of(style, coat, is_timbered, dice);
    front(house, style, floors, [is_gabled, is_stepped], &look, dice, details);
    // Where a row ends or has a gap, or the neighbour is lower, one sees the sides.
    for (side, free) in [(-1.0, free[0]), (1.0, free[1])] {
        let on = |along: f64, up: f64, out: f64| at(side * (half + out), up, 0.5 * depth + side * along);
        flank(&on, 0.5 * depth, house, style, floors, free, &look, details);
    }
    // Whoever looks down on the town sees the backs.
    for floor in 0..floors {
        let count = ((2.0 * half - 1.0) / 2.6).max(1.0) as usize;
        for i in 0..count {
            let across = -(2.0 * (i as f64 + 0.5) / count as f64 - 1.0) * half;
            let up = 1.4 + floor as f64 * style.storey();
            window(&|x, y, out| at(across - x, up + y, depth + out), 0.5, 1.3, details);
        }
    }
}

/// A stepped gable stands so far before the wall below it, in m, and what lies on it too.
const STEPPED: f64 = 0.05;

/// A gable that goes up in steps in front of the roof.
fn steps(house: &House, coat: Finish, walls: &mut Builder) {
    const THICK: f64 = 0.42;
    let count = (house.half / 0.85).floor().max(3.0) as usize;
    for i in 0..count {
        let share = i as f64 / count as f64;
        let (low, high) = (house.high + house.roof * share, house.high + house.roof * (i as f64 + 1.0) / count as f64 + 0.55);
        let half = house.half * (1.0 - share);
        let at = |across: f64, up: f64, back: f64| house.at(across, up, back);
        let foot = if i == 0 { low - 0.02 } else { low + 0.55 };
        let (near, far) = (-STEPPED, THICK);
        walls.face(&[at(-half, foot, near), at(half, foot, near), at(half, high, near), at(-half, high, near)], coat);
        walls.face(&[at(half, foot, far), at(-half, foot, far), at(-half, high, far), at(half, high, far)], coat);
        for side in [-1.0, 1.0] {
            let (one, two) = if side > 0.0 { (near, far) } else { (far, near) };
            walls.face(&[at(side * half, foot, one), at(side * half, foot, two), at(side * half, high, two), at(side * half, high, one)], coat);
        }
        walls.face(&[at(-half, high, near), at(half, high, near), at(half, high, far), at(-half, high, far)], TRIM);
    }
}

/// A small house on the roof, with a window to the street.
fn dormer(house: &House, across: f64, middle: f64, coat: Finish, tiles: Finish, walls: &mut Builder, details: &mut Builder) {
    let slope = house.roof / middle;
    let (half, near) = (0.75, 0.55);
    let foot = house.high + slope * near;
    let (eaves, top) = (foot + 1.35, foot + 1.95);
    if top > house.high + house.roof - 0.3 {
        return;
    }
    let at = |aside: f64, up: f64, back: f64| house.at(across + aside, up, back);
    let back = |up: f64| (up - house.high) / slope;
    walls.face(&[at(-half, foot, near), at(half, foot, near), at(half, eaves, near), at(0.0, top, near), at(-half, eaves, near)], coat);
    walls.face(&[at(half, foot, near), at(half, eaves, back(eaves)), at(half, eaves, near)], coat);
    walls.face(&[at(-half, foot, near), at(-half, eaves, near), at(-half, eaves, back(eaves))], coat);
    let edge = near - 0.15;
    walls.face(&[at(half + 0.1, eaves - 0.08, edge), at(half + 0.1, eaves - 0.08, back(eaves)), at(0.0, top, back(top)), at(0.0, top, edge)], tiles);
    walls.face(&[at(-half - 0.1, eaves - 0.08, back(eaves)), at(-half - 0.1, eaves - 0.08, edge), at(0.0, top, edge), at(0.0, top, back(top))], tiles);
    window(&|x, y, out| at(x, foot + 0.2 + y, near - out), 0.45, 1.1, details);
}

/// Two panes in a white frame. `place` takes how far to the right, up from the sill and out of the wall.
fn window(place: &impl Fn(f64, f64, f64) -> Vec3, half: f64, high: f64, details: &mut Builder) {
    let mut sheet = |left: f64, low: f64, right: f64, top: f64, out: f64, finish: Finish| {
        details.face(&[place(left, low, out), place(right, low, out), place(right, top, out), place(left, top, out)], finish);
    };
    sheet(-half, 0.0, half, high, 0.03, FRAME);
    sheet(-half + 0.07, 0.07, -0.035, high - 0.07, 0.05, PANE);
    sheet(0.035, 0.07, half - 0.07, high - 0.07, 0.05, PANE);
}

/// What a house has on its front and its sides.
struct Look {
    plinth: Finish,
    /// Up to where the plinth goes, in m.
    foot: f64,
    shutter: Option<Finish>,
    /// Around the windows.
    surround: Option<Finish>,
    flowers: Option<Finish>,
    /// Between the floors.
    band: Option<Finish>,
    is_timbered: bool,
}

impl Look {
    /// How far a window goes to each side, with what is around it, in m.
    fn reach(&self) -> f64 {
        if self.shutter.is_some() { 0.95 } else if self.surround.is_some() { 0.7 } else { 0.55 }
    }

    fn of(style: Style, coat: Finish, is_timbered: bool, dice: &impl Fn(u64) -> f64) -> Look {
        let is_town = style == Style::Town;
        // Of dark stone, or the wall's own colour, but darker.
        let plinth = if is_town && dice(31) < 0.5 { coat.times(0.42) } else { PLINTH };
        let shutter = Finish::new(Material::Plain, pick(&DOORS, dice(24))).times(1.5);
        let has_shutters = !is_timbered && dice(23) < match style { Style::Town => 0.55, Style::Warehouse => 0.4, Style::Hall => 0.0 };
        Look {
            plinth: plinth.seeing(0.6),
            foot: if is_town { blend(0.55, 0.95, dice(32)) } else { 0.8 },
            shutter: if has_shutters { Some(shutter) } else { None },
            surround: if is_town && !is_timbered && !has_shutters && dice(33) < 0.7 { Some(if dice(34) < 0.5 { TRIM } else { coat.times(0.55) }) } else { None },
            flowers: if is_town && dice(35) < 0.3 { Some(Finish::new(Material::Plain, pick(&FLOWERS, dice(36)))) } else { None },
            band: if style == Style::Warehouse && dice(37) < 0.65 { Some(coat.times(if dice(38) < 0.5 { 1.7 } else { 0.55 })) } else { None },
            is_timbered,
        }
    }
}

/// A face on a wall. `on` takes how far to the right, up and out of the wall.
fn sheet(on: &impl Fn(f64, f64, f64) -> Vec3, [left, low, right, top]: [f64; 4], out: f64, finish: Finish, details: &mut Builder) {
    details.face(&[on(left, low, out), on(right, low, out), on(right, top, out), on(left, top, out)], finish);
}

/// A window with what belongs to it. `middle` is that of its sill.
fn opening(on: &impl Fn(f64, f64, f64) -> Vec3, [across, sill]: [f64; 2], [wide, high]: [f64; 2], look: &Look, details: &mut Builder) {
    if let Some(finish) = look.surround {
        sheet(on, [across - wide - 0.16, sill - 0.05, across + wide + 0.16, sill + high + 0.2], 0.018, finish, details);
    }
    window(&|x, y, out| on(across + x, sill + y, out), wide, high, details);
    sheet(on, [across - wide - 0.1, sill - 0.12, across + wide + 0.1, sill], 0.07, TRIM, details);
    if let Some(finish) = look.shutter {
        for side in [-1.0, 1.0] {
            let (one, two) = (across + side * (wide + 0.04), across + side * (wide + 0.42));
            sheet(on, [one.min(two), sill, one.max(two), sill + high], 0.05, finish, details);
        }
    }
}

/// A box with leaves and flowers before a window.
fn flowers(on: &impl Fn(f64, f64, f64) -> Vec3, [across, sill]: [f64; 2], wide: f64, finish: Finish, details: &mut Builder) {
    let (left, right) = (across - wide, across + wide);
    sheet(on, [left, sill - 0.16, right, sill + 0.03], 0.24, WOOD, details);
    sheet(on, [left, sill + 0.03, right, sill + 0.13], 0.25, LEAVES, details);
    sheet(on, [left, sill + 0.13, right, sill + 0.25], 0.24, finish, details);
    details.face(&[on(left, sill + 0.25, 0.24), on(right, sill + 0.25, 0.24), on(right, sill + 0.05, 0.06), on(left, sill + 0.05, 0.06)], LEAVES);
    let (low, top) = (sill - 0.16, sill + 0.05);
    details.face(&[on(left, low, 0.0), on(left, low, 0.24), on(left, top, 0.24), on(left, top, 0.0)], WOOD);
    details.face(&[on(right, low, 0.24), on(right, low, 0.0), on(right, top, 0.0), on(right, top, 0.24)], WOOD);
    details.face(&[on(left, low, 0.0), on(right, low, 0.0), on(right, low, 0.24), on(left, low, 0.24)], WOOD);
}

/// Beams around the windows of one floor, `half` to both sides. `posts` are between the windows, and `foot` is the floor.
fn beams(on: &impl Fn(f64, f64, f64) -> Vec3, half: f64, foot: f64, high: f64, posts: &[f64], details: &mut Builder) {
    const HALF: f64 = 0.085;
    const OUT: f64 = 0.024;
    sheet(on, [-half, foot - 0.12, half, foot + 0.12], OUT, TIMBER, details);
    sheet(on, [-half, foot + 0.66, half, foot + 0.78], OUT, TIMBER, details);
    for &post in posts {
        sheet(on, [post - HALF, foot + 0.12, post + HALF, foot + high - 0.12], OUT, TIMBER, details);
    }
    // Slanted ones below the windows, one way and the other.
    for (i, pair) in posts.windows(2).enumerate() {
        let (left, right) = (pair[0] + HALF, pair[1] - HALF);
        let (low, top) = (foot + 0.12, foot + 0.66);
        let wide = 0.16;
        let corners = if i % 2 == 0 {
            [on(left, low, OUT), on(left + wide, low, OUT), on(right, top, OUT), on(right - wide, top, OUT)]
        } else {
            [on(right - wide, low, OUT), on(right, low, OUT), on(left + wide, top, OUT), on(left, top, OUT)]
        };
        details.face(&corners, TIMBER);
    }
}

/// What lies on a side, whose middle `on` starts from. `free` is from how high up one sees it.
fn flank(on: &impl Fn(f64, f64, f64) -> Vec3, half: f64, house: &House, style: Style, floors: usize, free: f64, look: &Look, details: &mut Builder) {
    if free < look.foot {
        sheet(on, [-half, -house.down, half, look.foot], 0.035, look.plinth, details);
    }
    if style == Style::Hall {
        if free < house.high {
            sheet(on, [-half + 1.0, house.high - 1.3, half - 1.0, house.high - 0.6], 0.05, PANE, details);
        }
        return;
    }
    let storey = style.storey();
    let count = ((2.0 * half - 1.2) / 2.7).max(1.0) as usize;
    let gap = 2.0 * (half - 0.4) / count as f64;
    let posts: Vec<f64> = (0..=count).map(|i| (i as f64 - 0.5 * count as f64) * gap).collect();
    for floor in 0..floors {
        let foot = 0.5 + floor as f64 * storey;
        if free > foot + storey {
            continue;
        }
        if look.is_timbered && floor > 0 {
            beams(on, half, foot, storey, &posts, details);
        }
        if let Some(finish) = look.band.filter(|_| floor > 0) {
            sheet(on, [-half, foot - 0.1, half, foot + 0.12], 0.02, finish, details);
        }
        for i in 0..count {
            // One of them was walled up, or never made.
            if i == 1 && count > 2 && floor % 2 == 0 {
                continue;
            }
            opening(on, [(i as f64 + 0.5 - 0.5 * count as f64) * gap, foot + 0.9], [0.42, 1.25], look, details);
        }
    }
}

/// What lies on the side to the street.
fn front(house: &House, style: Style, floors: usize, [is_gabled, is_stepped]: [bool; 2], look: &Look, dice: &impl Fn(u64) -> f64, details: &mut Builder) {
    let half = house.half;
    let on = |across: f64, up: f64, out: f64| house.at(across, up, -out);
    let mut sheet = |left: f64, low: f64, right: f64, top: f64, out: f64, finish: Finish| {
        details.face(&[on(left, low, out), on(right, low, out), on(right, top, out), on(left, top, out)], finish);
    };
    sheet(-half, -house.down, half, look.foot, 0.035, look.plinth);
    let door = Finish::new(Material::Plain, pick(&DOORS, dice(20)));
    let storey = style.storey();
    if style == Style::Hall {
        // A large gate, small windows high up and a stripe.
        let gates = (half / 6.0).max(1.0) as usize;
        for i in 0..gates {
            let across = (2.0 * (i as f64 + 0.5) / gates as f64 - 1.0) * half;
            sheet(across - 2.3, 0.0, across + 2.3, 4.2, 0.05, door.times(1.6));
            for line in 1..6 {
                sheet(across - 2.3, 0.7 * line as f64, across + 2.3, 0.7 * line as f64 + 0.05, 0.07, WOOD.times(0.6));
            }
        }
        sheet(-half + 1.0, house.high - 0.9, half - 1.0, house.high - 0.2, 0.05, PANE);
        return;
    }
    let is_old = style == Style::Warehouse;
    let count = (((2.0 * half - 0.8) / if is_old { 2.3 } else { 2.05 }) as usize).max(2);
    let middle = |i: usize| (2.0 * (i as f64 + 0.5) / count as f64 - 1.0) * (half - 0.3);
    let entry = if is_old { count / 2 } else { (dice(21) * count as f64) as usize % count };
    let has_shop = !is_old && dice(22) < 0.4;
    let has_awning = has_shop && dice(26) < 0.7;
    let shutter = Finish::new(Material::Plain, pick(&DOORS, dice(24))).times(1.5);
    // Shades of the street's far side make the ground floor darker than the others.
    if has_shop {
        sheet(-half + 0.4, 0.55, half - 0.4, 2.55, 0.045, WOOD);
        if !has_awning {
            // A board as wide as the shop.
            let board = Finish::new(Material::Plain, pick(&SIGNS_OF_SHOPS, dice(39)));
            sheet(-half + 0.4, 2.6, half - 0.4, 3.06, 0.055, board);
            sheet(-half + 0.55, 2.68, half - 0.55, 2.72, 0.06, FRAME);
            sheet(-half + 0.55, 2.94, half - 0.55, 2.98, 0.06, FRAME);
        }
    }
    for i in 0..count {
        let across = middle(i);
        if i == entry {
            sheet(across - 0.68, 0.0, across + 0.68, 2.55, 0.05, TRIM);
            sheet(across - 0.52, 0.05, across + 0.52, 2.12, 0.07, door);
            sheet(across - 0.52, 2.17, across + 0.52, 2.45, 0.07, PANE);
        } else if has_shop {
            sheet(across - 0.88, 0.7, across + 0.88, 2.4, 0.065, PANE);
        }
    }
    // A band between the ground floor and those above.
    if !is_old && !look.is_timbered && dice(25) < 0.6 {
        sheet(-half, 0.45 + storey - 0.35, half, 0.45 + storey - 0.12, 0.06, TRIM);
    }
    // In a gable there is room for one floor more, and a small window under its top.
    let attic = if is_gabled { (house.roof / storey) as usize } else { 0 };
    for floor in 0..floors + attic {
        let before = if is_stepped && floor >= floors { STEPPED } else { 0.0 };
        let on = |across: f64, up: f64, out: f64| on(across, up, out + before);
        let sill = 0.5 + floor as f64 * storey + 0.85;
        let room = if floor < floors { half } else { half * (1.0 - (sill + 1.4 - house.high) / house.roof) - 0.15 };
        for i in 0..count {
            let across = middle(i);
            if across.abs() + look.reach() > room || (floor == 0 && (i == entry || has_shop)) {
                continue;
            }
            if is_old && i == entry {
                // Doors for goods, one above the other.
                details.face(&[on(across - 0.8, sill - 0.7, 0.05), on(across + 0.8, sill - 0.7, 0.05), on(across + 0.8, sill + 1.3, 0.05), on(across - 0.8, sill + 1.3, 0.05)], shutter);
                continue;
            }
            let (wide, high) = if is_old { (0.42, 1.05) } else { (0.5, 1.45) };
            opening(&on, [across, sill], [wide, high], look, details);
            if let Some(finish) = look.flowers.filter(|_| floor > 0 && floor < floors) {
                flowers(&on, [across, sill], wide, finish, details);
            }
        }
    }
    if look.is_timbered {
        let gap = 2.0 * (half - 0.3) / count as f64;
        let posts: Vec<f64> = (0..=count).map(|i| (i as f64 - 0.5 * count as f64) * gap).collect();
        for floor in 1..floors {
            beams(&on, half, 0.5 + floor as f64 * storey, storey, &posts, details);
        }
        // In the gable, one across below each floor.
        for floor in floors..=floors + attic {
            let up = 0.5 + floor as f64 * storey;
            let room = if is_gabled { half * (1.0 - (up + 0.12 - house.high) / house.roof).clamp(0.0, 1.0) } else { half };
            if room > 0.6 && (is_gabled || floor == floors) && up < house.high + if is_gabled { house.roof } else { -0.1 } {
                details.face(&[on(-room, up - 0.12, 0.024), on(room, up - 0.12, 0.024), on(room, up + 0.12, 0.024), on(-room, up + 0.12, 0.024)], TIMBER);
            }
        }
    }
    if let Some(finish) = look.band {
        for floor in 1..=floors {
            let up = 0.5 + floor as f64 * storey;
            // The highest one may be at the eaves, and above them a gable gets narrower.
            let top = (up + 0.12).min(house.high);
            details.face(&[on(-half, up - 0.1, 0.02), on(half, up - 0.1, 0.02), on(half, top, 0.02), on(-half, top, 0.02)], finish);
        }
    }
    if dice(40) < 0.75 {
        // A drainpipe at one end, from below the roof into the ground, with a square head.
        let across = (half - 0.16) * if dice(41) < 0.5 { -1.0 } else { 1.0 };
        let finish = if dice(42) < 0.6 { IRON } else { Finish::new(Material::Steel, [0.24, 0.25, 0.26]) };
        // Without a gable, the roof comes down over it.
        let top = if is_gabled { house.high } else { house.high - 0.4 * house.roof / (0.5 * house.depth) - 0.03 };
        details.bar(on(across, -house.down, 0.1), on(across, top - 0.1, 0.1), 0.05, finish);
        details.bar(on(across, top - 0.2, 0.12), on(across, top, 0.12), 0.11, finish);
    }
    if !is_old && (has_shop || dice(43) < 0.12) {
        // A sign that hangs over the pavement, to be read from along the street.
        let across = (half - 0.55) * if dice(41) < 0.5 { 1.0 } else { -1.0 };
        let finish = Finish::new(Material::Plain, pick(&SIGNS_OF_SHOPS, dice(44)));
        details.bar(on(across, 4.05, 0.0), on(across, 4.05, 1.05), 0.025, IRON);
        for side in [-1.0, 1.0] {
            let board = |low: f64, top: f64, near: f64, far: f64, thick: f64| {
                let (one, two) = if side > 0.0 { (far, near) } else { (near, far) };
                [on(across + side * thick, low, two), on(across + side * thick, low, one), on(across + side * thick, top, one), on(across + side * thick, top, two)]
            };
            details.face(&board(3.32, 4.03, 0.25, 0.97, 0.03), FRAME);
            details.face(&board(3.38, 3.96, 0.31, 0.91, 0.036), finish);
        }
    }
    if has_awning {
        // Cloth over the shop's windows, which one sees from both sides.
        let cloth = Finish::new(Material::Plain, pick(&AWNINGS, dice(27)));
        let (left, right) = (-half + 0.5, half - 0.5);
        details.face(&[on(left, 2.45, 1.25), on(right, 2.45, 1.25), on(right, 3.05, 0.06), on(left, 3.05, 0.06)], cloth);
        details.face(&[on(left, 2.22, 1.26), on(right, 2.22, 1.26), on(right, 2.45, 1.26), on(left, 2.45, 1.26)], cloth.times(0.85));
    }
    if is_old {
        // The beam that lifts the goods.
        let top = house.high + 0.62 * house.roof;
        details.bar(on(middle(entry), top, -0.2), on(middle(entry), top, 1.3), 0.09, WOOD);
    }
}
