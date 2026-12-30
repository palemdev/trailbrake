//! What one sees of a house: its walls and its roof, and the windows, doors, beams and signs that lie on them.

use super::Part;
use super::blocks;
use super::build::Builder;
use super::site::{Body, Site};
use super::scans::{BRICK_SOOTY, PLANKS_PAINTED, ROOF_METAL, STEEL_CORRUGATED, STEEL_PAINTED, STONE_DRESSED, STONE_GRANITE, TIMBER_BEAM};
use super::taste::{Taste, bricked, roofed, scanned};
use super::town::{House, Style};
use super::yards;
use math::{UP, Vec3, blend};
use tb_types::{Finish, Material};

const SHEETS: [[f64; 3]; 4] = [[0.30, 0.34, 0.37], [0.13, 0.23, 0.31], [0.42, 0.41, 0.38], [0.23, 0.10, 0.08]];
const PANE: Finish = Finish::new(Material::Glass, [0.028, 0.036, 0.044]);
const FRAME: Finish = Finish::new(Material::Plain, [0.74, 0.73, 0.69]);
const TRIM: Finish = Finish::new(Material::Concrete, [0.50, 0.47, 0.41]).scanned(STONE_DRESSED);
const PLINTH: Finish = Finish::new(Material::Concrete, [0.23, 0.22, 0.205]).scanned(STONE_GRANITE);
const WOOD: Finish = Finish::new(Material::Plain, [0.095, 0.060, 0.040]);
const CHIMNEY: Finish = Finish::new(Material::Concrete, [0.215, 0.078, 0.052]).scanned(BRICK_SOOTY);
/// White boards along the edge of a roof.
const BOARD: Finish = FRAME.scanned(PLANKS_PAINTED);
pub(super) const DOORS: [[f64; 3]; 4] = [[0.045, 0.110, 0.075], [0.125, 0.040, 0.030], [0.030, 0.065, 0.125], [0.110, 0.066, 0.036]];
/// Of old beams, of iron, and of what grows in the boxes under windows.
const TIMBER: Finish = Finish::new(Material::Plain, [0.085, 0.052, 0.034]).scanned(TIMBER_BEAM);
const IRON: Finish = Finish::new(Material::Steel, [0.060, 0.064, 0.070]);
const LEAVES: Finish = Finish::new(Material::Plain, [0.050, 0.120, 0.030]);
pub(super) const FLOWERS: [[f64; 3]; 3] = [[0.55, 0.035, 0.040], [0.62, 0.20, 0.28], [0.66, 0.42, 0.05]];
pub(super) const SIGNS_OF_SHOPS: [[f64; 3]; 5] = [[0.035, 0.115, 0.070], [0.42, 0.045, 0.035], [0.045, 0.090, 0.220], [0.58, 0.38, 0.08], [0.070, 0.066, 0.060]];
pub(super) const AWNINGS: [[f64; 3]; 4] = [[0.52, 0.055, 0.045], [0.055, 0.22, 0.13], [0.62, 0.54, 0.38], [0.06, 0.13, 0.30]];

pub(super) fn pick(colours: &[[f64; 3]], dice: f64) -> [f64; 3] {
    colours[((dice * colours.len() as f64) as usize).min(colours.len() - 1)]
}

/// How much of a house one sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Detail {
    Whole,
    /// It stands behind another row, so its windows are plain and nothing else lies on its walls.
    Little,
}

/// `free` is from how high up one sees the left side and the right one. The last two of the builders are for walls and details that only photographs show.
pub(super) fn build(house: &House, style: Style, floors: usize, [is_gabled, is_timbered]: [bool; 2], free: [f64; 2], (taste, detail): (&Taste, Detail), dice: &impl Fn(u64) -> f64, [walls, details, photo_walls, photo]: [&mut Builder; 4]) {
    if !matches!(style, Style::Town | Style::Warehouse | Style::Hall) {
        let site = Site { foot: house.foot, ahead: house.out, left: house.right, size: 1.0 };
        let body = Body { site, half: house.half, depth: house.depth, high: house.high, down: house.down, free };
        match style {
            Style::City => blocks::city(&body, floors, house.roof, taste, dice, walls, details),
            Style::Loft => blocks::loft(&body, floors, dice, walls, details, photo),
            Style::Villa => blocks::villa(&body, floors, house.roof, taste, dice, walls, details),
            Style::Works => yards::works(&body, dice, [walls, details, photo_walls, photo]),
            Style::Containers => details.as_part(Part::CONTAINERS, |details| yards::containers(&body, floors, dice, walls, details)),
            Style::Tanks => yards::tanks(&body, dice, walls, details),
            Style::Huts => walls.as_part(Part::HUTS, |walls| details.as_part(Part::HUTS, |details| yards::huts(&body, dice, walls, details))),
            Style::Rampart => yards::rampart(&body, dice, walls, details),
            _ => yards::garden(&body, taste, dice, walls, details),
        }
        return;
    }
    let shade = 0.85 + 0.25 * dice(10);
    let coat = match style {
        Style::Town if is_timbered => Finish::new(Material::Plain, pick(taste.between, dice(12))),
        Style::Town if dice(11) < taste.plastered => Finish::new(Material::Plain, pick(taste.plasters, dice(12))),
        Style::Hall if dice(11) < 0.6 => Finish::new(Material::Steel, pick(&SHEETS, dice(12))),
        _ => Finish::new(Material::Concrete, pick(taste.bricks, dice(12))),
    }
    .times(shade);
    let coat = match coat.material {
        Material::Plain if is_timbered => scanned(coat, taste.scans.between, dice(58)),
        Material::Plain => scanned(coat, taste.scans.plasters, dice(58)),
        Material::Concrete => bricked(coat, &taste.scans, dice(58)),
        _ => coat.scanned(STEEL_CORRUGATED),
    };
    let tiles = match style {
        Style::Hall => Finish::new(Material::Steel, [0.20, 0.205, 0.21]).scanned(ROOF_METAL),
        _ => roofed(Finish::new(Material::Plain, pick(taste.tiles, dice(13))), &taste.scans, dice(59)),
    };
    let at = |across: f64, up: f64, back: f64| house.at(across, up, back);
    let (half, depth, high, ridge) = (house.half, house.depth, house.high, house.high + house.roof);
    // Less sky gets to the foot of a wall, between the houses.
    // `Vertex::place` says how far below the eaves it is, so that Photo lets the rain draw dirt down from there: `EAVES` less that
    // many m. No other quality looks at a place below 0. At the edge of a far wall a pixel's middle may be some m beyond it, so
    // `EAVES` is far below 0 itself.
    const EAVES: f64 = -1000.0;
    let wall = |builder: &mut Builder, corners: [Vec3; 4], has_eaves: bool| {
        let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalized_or(UP);
        let shades = [0.55, 0.55, 0.95, 0.95];
        let mut points = [0; 4];
        for i in 0..4 {
            points[i] = builder.vertex(corners[i], normal, coat.seeing(shades[i]));
        }
        if has_eaves {
            for i in 0..4 {
                builder.place(points[i], [0.0, if i < 2 { EAVES - house.down - house.high } else { EAVES }]);
            }
        }
        builder.quad(points[0], points[1], points[2], points[3]);
    };
    let low = -house.down;
    wall(walls, [at(-half, low, 0.0), at(half, low, 0.0), at(half, high, 0.0), at(-half, high, 0.0)], !is_gabled);
    wall(walls, [at(half, low, 0.0), at(half, low, depth), at(half, high, depth), at(half, high, 0.0)], is_gabled);
    wall(walls, [at(half, low, depth), at(-half, low, depth), at(-half, high, depth), at(half, high, depth)], !is_gabled);
    wall(walls, [at(-half, low, depth), at(-half, low, 0.0), at(-half, high, 0.0), at(-half, high, depth)], is_gabled);
    // The roof hangs over by `HANG`, but not into the neighbour.
    const HANG: f64 = 0.35;
    // Steps of brick or plaster hide the roof's front.
    let is_stepped = is_gabled && !is_timbered && style != Style::Hall && dice(14) < taste.stepped;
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
                details.face(&corners, if style == Style::Hall { coat.times(0.7) } else { BOARD.times(0.9) });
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
        details.face(&[at(-half, hang - 0.18, -HANG), at(half, hang - 0.18, -HANG), at(half, hang, -HANG), at(-half, hang, -HANG)], BOARD.times(0.8));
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
        walls.block(at(across, up - 0.5, back), house.out * 0.3, house.right * 0.35, 2.0, CHIMNEY);
    }
    if detail == Detail::Little {
        plain_windows(house, style, floors, is_timbered, details);
        return;
    }
    let look = Look::of(style, coat, is_timbered, taste, dice);
    front(house, style, floors, [is_gabled, is_stepped], &look, taste, dice, details);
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

/// What only Photo shows of a house, besides all else: round gutters below its eaves, and caps along its ridge. `free` is as for
/// `build`.
pub(super) fn trimmings(house: &House, style: Style, is_gabled: bool, free: [f64; 2], taste: &Taste, dice: &impl Fn(u64) -> f64, photo: &mut Builder) {
    if !matches!(style, Style::Town | Style::Warehouse) {
        return;
    }
    const HANG: f64 = 0.35;
    const ZINC: Finish = Finish::new(Material::Steel, [0.30, 0.31, 0.31]).scanned(STEEL_PAINTED);
    /// Of a gutter, from the roof's edge out and up, in m.
    const ROUND: [(f64, f64); 5] = [(0.0, -0.05), (0.03, -0.12), (0.08, -0.14), (0.13, -0.10), (0.15, 0.0)];
    let at = |across: f64, up: f64, back: f64| house.at(across, up, back);
    let (half, depth, high, ridge) = (house.half, house.depth, house.high, house.high + house.roof);
    // From its left end to its right one, as seen from where its roof looks to.
    let mut gutter = |left: Vec3, right: Vec3, out: Vec3| {
        for pair in ROUND.windows(2) {
            let [low, top] = [pair[0], pair[1]].map(|(aside, up)| out * aside + UP * up);
            photo.face(&[left + low, right + low, right + top, left + top], ZINC);
        }
    };
    if is_gabled {
        for (side, free) in [(-1.0, free[0]), (1.0, free[1])] {
            if free < high - 0.5 {
                let (near, far) = (at(side * half, high, 0.0), at(side * half, high, depth));
                let (left, right) = if side > 0.0 { (near, far) } else { (far, near) };
                gutter(left, right, house.right * side);
            }
        }
    } else {
        let hang = high - HANG * house.roof / (0.5 * depth);
        gutter(at(-half, hang, -HANG), at(half, hang, -HANG), house.out);
        gutter(at(half, hang, depth + HANG), at(-half, hang, depth + HANG), house.out * -1.0);
    }
    let tiles = roofed(Finish::new(Material::Plain, pick(taste.tiles, dice(13))), &taste.scans, dice(59)).times(0.85);
    // Round enough from the street: a bar that stands on its edge.
    let (from, to) = if is_gabled { (at(0.0, ridge, 0.0), at(0.0, ridge, depth)) } else { (at(-half, ridge, 0.5 * depth), at(half, ridge, 0.5 * depth)) };
    photo.bar(from, to, 0.07, tiles);
}

/// Those of a house that one sees only between or above others, on its front and its back.
fn plain_windows(house: &House, style: Style, floors: usize, is_timbered: bool, details: &mut Builder) {
    if style == Style::Hall {
        return;
    }
    let count = ((2.0 * house.half - 0.8) / 2.3).max(1.0) as usize;
    for side in [1.0, -1.0] {
        let on = |across: f64, up: f64, out: f64| house.at(side * across, up, if side > 0.0 { -out } else { house.depth + out });
        for floor in 0..floors {
            let foot = 0.5 + floor as f64 * style.storey();
            for i in 0..count {
                let across = (2.0 * (i as f64 + 0.5) / count as f64 - 1.0) * (house.half - 0.3);
                details.on_wall((Part::WINDOWS, "window"), &on, [across, foot + 0.85], [1.04, 1.4, 0.06], None, |details| {
                    sheet(&on, [across - 0.52, foot + 0.85, across + 0.52, foot + 2.25], 0.03, FRAME, details);
                    sheet(&on, [across - 0.44, foot + 0.93, across + 0.44, foot + 2.17], 0.06, PANE, details);
                });
            }
            if is_timbered && floor > 0 {
                sheet(&on, [-house.half, foot - 0.12, house.half, foot + 0.12], 0.024, TIMBER, details);
            }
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
    details.on_wall((Part::WINDOWS, "window"), place, [0.0, 0.0], [2.0 * half, high, 0.05], None, |details| {
        sheet(place, [-half, 0.0, half, high], 0.03, FRAME, details);
        sheet(place, [-half + 0.07, 0.07, -0.035, high - 0.07], 0.05, PANE, details);
        sheet(place, [0.035, 0.07, half - 0.07, high - 0.07], 0.05, PANE, details);
    });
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

    fn of(style: Style, coat: Finish, is_timbered: bool, taste: &Taste, dice: &impl Fn(u64) -> f64) -> Look {
        let is_town = style == Style::Town;
        // Of dark stone, or the wall's own colour, but darker.
        let plinth = if is_town && dice(31) < 0.5 { coat.times(0.42) } else { PLINTH };
        let shutter = Finish::new(Material::Plain, pick(&DOORS, dice(24))).times(1.5);
        let has_shutters = !is_timbered && dice(23) < match style { Style::Town => taste.shutters, Style::Warehouse => 0.4 * taste.shutters / 0.55, _ => 0.0 };
        Look {
            plinth: plinth.seeing(0.6),
            foot: if is_town { blend(0.55, 0.95, dice(32)) } else { 0.8 },
            shutter: if has_shutters { Some(shutter) } else { None },
            surround: if is_town && !is_timbered && !has_shutters && dice(33) < 0.7 { Some(if dice(34) < 0.5 { TRIM } else { coat.times(0.55) }) } else { None },
            flowers: if is_town && dice(35) < taste.flowers { Some(Finish::new(Material::Plain, pick(&FLOWERS, dice(36)))) } else { None },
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
    let shutters = look.shutter.map(|finish| finish.colour);
    details.on_wall((Part::WINDOWS, "window"), on, [across, sill], [2.0 * wide, high, 0.07], shutters, |details| framed(on, [across, sill], [wide, high], look, details));
}

fn framed(on: &impl Fn(f64, f64, f64) -> Vec3, [across, sill]: [f64; 2], [wide, high]: [f64; 2], look: &Look, details: &mut Builder) {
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
            details.on_wall((Part::WINDOWS, "window"), on, [0.0, house.high - 1.3], [2.0 * half - 2.0, 0.7, 0.05], None, |details| sheet(on, [-half + 1.0, house.high - 1.3, half - 1.0, house.high - 0.6], 0.05, PANE, details));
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
fn front(house: &House, style: Style, floors: usize, [is_gabled, is_stepped]: [bool; 2], look: &Look, taste: &Taste, dice: &impl Fn(u64) -> f64, details: &mut Builder) {
    let half = house.half;
    let on = |across: f64, up: f64, out: f64| house.at(across, up, -out);
    sheet(&on, [-half, -house.down, half, look.foot], 0.035, look.plinth, details);
    let door = Finish::new(Material::Plain, pick(&DOORS, dice(20)));
    let storey = style.storey();
    if style == Style::Hall {
        // A large gate, small windows high up and a stripe.
        let gates = (half / 6.0).max(1.0) as usize;
        for i in 0..gates {
            let across = (2.0 * (i as f64 + 0.5) / gates as f64 - 1.0) * half;
            details.on_wall((Part::WINDOWS, "gate"), &on, [across, 0.0], [4.6, 4.2, 0.07], Some(door.times(1.6).colour), |details| {
                sheet(&on, [across - 2.3, 0.0, across + 2.3, 4.2], 0.05, door.times(1.6), details);
                for line in 1..6 {
                    sheet(&on, [across - 2.3, 0.7 * line as f64, across + 2.3, 0.7 * line as f64 + 0.05], 0.07, WOOD.times(0.6), details);
                }
            });
        }
        details.on_wall((Part::WINDOWS, "window"), &on, [0.0, house.high - 0.9], [2.0 * half - 2.0, 0.7, 0.05], None, |details| sheet(&on, [-half + 1.0, house.high - 0.9, half - 1.0, house.high - 0.2], 0.05, PANE, details));
        return;
    }
    let is_old = style == Style::Warehouse;
    let count = (((2.0 * half - 0.8) / if is_old { 2.3 } else { 2.05 }) as usize).max(2);
    let middle = |i: usize| (2.0 * (i as f64 + 0.5) / count as f64 - 1.0) * (half - 0.3);
    let entry = if is_old { count / 2 } else { (dice(21) * count as f64) as usize % count };
    let has_shop = !is_old && dice(22) < taste.shops;
    let has_awning = has_shop && dice(26) < 0.7;
    let shutter = Finish::new(Material::Plain, pick(&DOORS, dice(24))).times(1.5);
    // Shades of the street's far side make the ground floor darker than the others.
    if has_shop {
        details.on_wall((Part::SHOPS, "front"), &on, [0.0, 0.55], [2.0 * half - 0.8, 2.0, 0.045], None, |details| sheet(&on, [-half + 0.4, 0.55, half - 0.4, 2.55], 0.045, WOOD, details));
        if !has_awning {
            // A board as wide as the shop.
            let board = Finish::new(Material::Plain, pick(&SIGNS_OF_SHOPS, dice(39)));
            details.on_wall((Part::SHOPS, "board"), &on, [0.0, 2.6], [2.0 * half - 0.8, 0.46, 0.06], Some(board.colour), |details| {
                sheet(&on, [-half + 0.4, 2.6, half - 0.4, 3.06], 0.055, board, details);
                sheet(&on, [-half + 0.55, 2.68, half - 0.55, 2.72], 0.06, FRAME, details);
                sheet(&on, [-half + 0.55, 2.94, half - 0.55, 2.98], 0.06, FRAME, details);
            });
        }
    }
    for i in 0..count {
        let across = middle(i);
        if i == entry {
            let part = if has_shop { Part::SHOPS } else { Part::WINDOWS };
            details.on_wall((part, "door"), &on, [across, 0.05], [1.04, 2.07, 0.07], Some(door.colour), |details| {
                sheet(&on, [across - 0.68, 0.0, across + 0.68, 2.55], 0.05, TRIM, details);
                sheet(&on, [across - 0.52, 0.05, across + 0.52, 2.12], 0.07, door, details);
            });
            details.on_wall((part, "light above a door"), &on, [across, 2.17], [1.04, 0.28, 0.07], None, |details| sheet(&on, [across - 0.52, 2.17, across + 0.52, 2.45], 0.07, PANE, details));
        } else if has_shop {
            details.on_wall((Part::SHOPS, "pane"), &on, [across, 0.7], [1.76, 1.7, 0.065], None, |details| sheet(&on, [across - 0.88, 0.7, across + 0.88, 2.4], 0.065, PANE, details));
        }
    }
    // A band between the ground floor and those above.
    if !is_old && !look.is_timbered && dice(25) < 0.6 {
        sheet(&on, [-half, 0.45 + storey - 0.35, half, 0.45 + storey - 0.12], 0.06, TRIM, details);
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
                details.on_wall((Part::WINDOWS, "goods door"), &on, [across, sill - 0.7], [1.6, 2.0, 0.05], Some(shutter.colour), |details| sheet(&on, [across - 0.8, sill - 0.7, across + 0.8, sill + 1.3], 0.05, shutter, details));
                continue;
            }
            let (wide, high) = if is_old { (0.42, 1.05) } else { (0.5, 1.45) };
            opening(&on, [across, sill], [wide, high], look, details);
            if let Some(finish) = look.flowers.filter(|_| floor > 0 && floor < floors) {
                details.on_wall((Part::WINDOWS, "window box"), &on, [across, sill - 0.16], [2.0 * wide, 0.41, 0.25], Some(finish.colour), |details| flowers(&on, [across, sill], wide, finish, details));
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
        let finish = if dice(42) < 0.6 { IRON } else { Finish::new(Material::Steel, [0.24, 0.25, 0.26]).scanned(STEEL_PAINTED) };
        // Without a gable, the roof comes down over it.
        let top = if is_gabled { house.high } else { house.high - 0.4 * house.roof / (0.5 * house.depth) - 0.03 };
        details.bar(on(across, -house.down, 0.1), on(across, top - 0.1, 0.1), 0.05, finish);
        details.bar(on(across, top - 0.2, 0.12), on(across, top, 0.12), 0.11, finish);
    }
    if !is_old && (has_shop || dice(43) < 0.12) {
        // A sign that hangs over the pavement, to be read from along the street.
        let across = (half - 0.55) * if dice(41) < 0.5 { 1.0 } else { -1.0 };
        let finish = Finish::new(Material::Plain, pick(&SIGNS_OF_SHOPS, dice(44)));
        details.on_wall((Part::SHOPS, "sign"), &on, [across, 3.32], [0.072, 0.76, 1.05], Some(finish.colour), |details| {
            details.bar(on(across, 4.05, 0.0), on(across, 4.05, 1.05), 0.025, IRON);
            for side in [-1.0, 1.0] {
                let board = |low: f64, top: f64, near: f64, far: f64, thick: f64| {
                    let (one, two) = if side > 0.0 { (far, near) } else { (near, far) };
                    [on(across + side * thick, low, two), on(across + side * thick, low, one), on(across + side * thick, top, one), on(across + side * thick, top, two)]
                };
                details.face(&board(3.32, 4.03, 0.25, 0.97, 0.03), FRAME);
                details.face(&board(3.38, 3.96, 0.31, 0.91, 0.036), finish);
            }
        });
    }
    if has_awning {
        // Cloth over the shop's windows, which one sees from both sides.
        let cloth = Finish::new(Material::Plain, pick(&AWNINGS, dice(27)));
        let (left, right) = (-half + 0.5, half - 0.5);
        details.on_wall((Part::SHOPS, "awning"), &on, [0.0, 2.22], [right - left, 0.83, 1.26], Some(cloth.colour), |details| {
            details.face(&[on(left, 2.45, 1.25), on(right, 2.45, 1.25), on(right, 3.05, 0.06), on(left, 3.05, 0.06)], cloth);
            details.face(&[on(left, 2.22, 1.26), on(right, 2.22, 1.26), on(right, 2.45, 1.26), on(left, 2.45, 1.26)], cloth.times(0.85));
        });
    }
    if is_old {
        // The beam that lifts the goods.
        let top = house.high + 0.62 * house.roof;
        details.bar(on(middle(entry), top, -0.2), on(middle(entry), top, 1.3), 0.09, WOOD);
    }
}
