//! Houses of later times than the old town's: blocks of about 1900, modern ones of glass and concrete, and villas by the
//! sea. `dice` is always the same for the same use of it.

use super::Part;
use super::build::Builder;
use super::facade::{AWNINGS, DOORS, FLOWERS, SIGNS_OF_SHOPS, pick};
use super::glazing::{Behind, Glazing, balustrade};
use super::scans::{BRICK_DARK, BRICK_NEW, CONCRETE_CLEAN, STEEL_PAINTED};
use super::site::{BACK, Body, FRONT, Grid, LEFT, PANE, RIGHT, Site};
use super::scans::{BRICK_SOOTY, CONCRETE_STAINED, COPPER_GREEN, PLANKS_PAINTED, STONE_DRESSED};
use super::taste::{Taste, bricked, roofed, scanned};
use math::blend;
use tb_types::{Finish, Material};

const TRIM: Finish = Finish::new(Material::Concrete, [0.60, 0.56, 0.48]).scanned(STONE_DRESSED);
const WHITE: Finish = Finish::new(Material::Plain, [0.76, 0.75, 0.71]).scanned(PLANKS_PAINTED);
const IRON: Finish = Finish::new(Material::Steel, [0.045, 0.048, 0.054]);
const COPPER: Finish = Finish::new(Material::Steel, [0.150, 0.330, 0.260]).scanned(COPPER_GREEN);
const FLAT: Finish = Finish::new(Material::Concrete, [0.17, 0.17, 0.17]).scanned(CONCRETE_STAINED);
/// How the glass of a balcony looks from the street, which has no holes.
const RAIL: Finish = Finish::new(Material::Glass, [0.150, 0.190, 0.200]);

/// How high the ground floor of a block of 1900 is, and each floor above it, in m.
pub(super) const CITY: f64 = 3.5;
pub(super) const LOFT: f64 = 3.3;
pub(super) const VILLA: f64 = 3.3;
/// A villa stands so far behind its plot's front in m. Its veranda is there.
const VERANDA: f64 = 2.4;

/// A block of about 1900: shops below a cornice, high windows with bays and balconies, and a mansard with dormers or a
/// flat roof.
pub(super) fn city(body: &Body, floors: usize, roof: f64, taste: &Taste, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    let shade = 0.88 + 0.2 * dice(10);
    let is_brick = dice(11) >= taste.plastered;
    let coat = if is_brick {
        bricked(Finish::new(Material::Concrete, pick(taste.bricks, dice(12))), &taste.scans, dice(58))
    } else {
        scanned(Finish::new(Material::Plain, pick(taste.plasters, dice(12))), taste.scans.plasters, dice(58))
    }
    .times(shade);
    let trim = if is_brick || dice(34) < 0.5 { TRIM } else { coat.times(1.25) };
    let tiles = roofed(Finish::new(Material::Steel, pick(taste.tiles, dice(13))), &taste.scans, dice(59));
    let (half, high) = (body.half, body.high);
    let first = 0.5 + CITY;
    body.walls(high, coat, walls);
    // Stone below, with a shop between each two piers.
    body.sheet(FRONT, [-half, -body.down, half, first], 0.04, trim.times(0.62).seeing(0.8), details);
    let bays = ((2.0 * half) / 3.4).floor().max(2.0) as usize;
    let gap = 2.0 * half / bays as f64;
    let entry = ((dice(21) * bays as f64) as usize).min(bays - 1);
    let has_shops = dice(22) < taste.shops + 0.35;
    let board = Finish::new(Material::Plain, pick(&SIGNS_OF_SHOPS, dice(39)));
    let cloth = Finish::new(Material::Plain, pick(&AWNINGS, dice(27)));
    let front = |across: f64, up: f64, out: f64| body.on(FRONT, across, up, out);
    for i in 0..bays {
        let across = (i as f64 + 0.5 - 0.5 * bays as f64) * gap;
        if i == entry {
            let door = Finish::new(Material::Plain, pick(&DOORS, dice(20)));
            details.on_wall((Part::WINDOWS, "door"), &front, [across, 0.05], [1.6, 2.4, 0.08], Some(door.colour), |details| {
                body.sheet(FRONT, [across - 1.1, 0.0, across + 1.1, 3.3], 0.06, trim, details);
                body.sheet(FRONT, [across - 0.8, 0.05, across + 0.8, 2.45], 0.08, door, details);
            });
            details.on_wall((Part::WINDOWS, "light above a door"), &front, [across, 2.55], [1.6, 0.55, 0.08], None, |details| body.sheet(FRONT, [across - 0.8, 2.55, across + 0.8, 3.1], 0.08, PANE, details));
        } else if has_shops {
            details.on_wall((Part::SHOPS, "front"), &front, [across, 0.45], [gap - 0.6, 2.55, 0.06], None, |details| body.sheet(FRONT, [across - 0.5 * gap + 0.3, 0.45, across + 0.5 * gap - 0.3, 3.0], 0.06, IRON, details));
            details.on_wall((Part::SHOPS, "pane"), &front, [across, 0.75], [gap - 0.84, 2.15, 0.08], None, |details| body.sheet(FRONT, [across - 0.5 * gap + 0.42, 0.75, across + 0.5 * gap - 0.42, 2.9], 0.08, PANE, details));
            details.on_wall((Part::SHOPS, "board"), &front, [across, 3.05], [gap - 0.6, 0.55, 0.09], Some(board.colour), |details| body.sheet(FRONT, [across - 0.5 * gap + 0.3, 3.05, across + 0.5 * gap - 0.3, 3.6], 0.09, board, details));
            if dice(26) < 0.5 {
                let (left, right) = (across - 0.5 * gap + 0.35, across + 0.5 * gap - 0.35);
                details.on_wall((Part::SHOPS, "awning"), &front, [across, 2.26], [right - left, 0.79, 1.3], Some(cloth.colour), |details| {
                    details.face(&[body.on(FRONT, left, 2.5, 1.3), body.on(FRONT, right, 2.5, 1.3), body.on(FRONT, right, 3.05, 0.1), body.on(FRONT, left, 3.05, 0.1)], cloth);
                    body.sheet(FRONT, [left, 2.26, right, 2.5], 1.3, cloth.times(0.85), details);
                });
            }
        } else {
            body.window(FRONT, [across, 1.1], [0.65, 1.9], trim, details);
        }
    }
    body.front_ledge(first, 0.28, 0.35, trim, walls);
    // Bays go up from the first floor, at both ends or in the middle.
    let count = ((2.0 * half - 0.6) / 2.35).floor().max(3.0) as usize;
    let place = |i: usize| (i as f64 + 0.5 - 0.5 * count as f64) * (2.0 * half - 0.6) / count as f64;
    let kind = (dice(14) * 4.0) as usize;
    let above = floors.saturating_sub(1);
    let bay_at = |i: usize| match kind {
        _ if above == 0 => false,
        0 => i == 1 || i + 2 == count,
        1 => i == count / 2,
        _ => false,
    };
    const OUT: f64 = 0.85;
    // The highest floor is over the bays.
    let bay_top = first + CITY * above.saturating_sub(1).max(1) as f64 - 0.1;
    for i in (0..count).filter(|&i| bay_at(i)) {
        let up = first + 0.35;
        body.site.slab(walls, [0.5 * OUT - 0.05, place(i), up], OUT + 0.1, 2.2, bay_top - up, coat.times(1.06));
        body.site.slab(walls, [0.5 * OUT, place(i), bay_top], OUT + 0.25, 2.45, 0.22, trim);
    }
    for floor in 0..above {
        let sill = first + CITY * floor as f64 + 0.75;
        let tall = if floor + 1 == above && above > 1 { 1.7 } else { 2.15 };
        for i in 0..count {
            let across = place(i);
            let out = if bay_at(i) && sill + tall < bay_top { OUT } else { 0.0 };
            let sheet = |[left, low, right, top]: [f64; 4], before: f64, finish: Finish, details: &mut Builder| {
                body.sheet(FRONT, [left, low, right, top], out + before, finish, details);
            };
            let place = |across: f64, up: f64, before: f64| front(across, up, out + before);
            details.on_wall((Part::WINDOWS, "window"), &place, [across, sill], [1.12, tall, 0.05], None, |details| {
                sheet([across - 0.78, sill - 0.12, across + 0.78, sill + tall + 0.32], 0.03, trim, details);
                sheet([across - 0.56, sill, across - 0.03, sill + tall], 0.05, PANE, details);
                sheet([across + 0.03, sill, across + 0.56, sill + tall], 0.05, PANE, details);
                if floor == 0 || floor + 2 == above {
                    // Something over the window, which throws no shadow from afar.
                    sheet([across - 0.9, sill + tall + 0.32, across + 0.9, sill + tall + 0.46], 0.12, trim.times(1.1), details);
                }
            });
            if kind >= 2 && out == 0.0 && (i + floor) % 2 == 0 && floor + 1 < above {
                let up = sill - 0.62;
                body.site.slab(walls, [0.45, across, up], 1.0, 2.1, 0.16, trim.times(0.9));
                let site = body.site.moved(0.92, across, up + 0.16);
                site.railing(details, [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.95, 0.22, IRON);
                for side in [-1.0, 1.0] {
                    site.railing(details, [0.0, side, 0.0], [-0.9, side, 0.0], 0.95, 0.3, IRON);
                }
            }
        }
        if floor > 0 {
            body.sheet(FRONT, [-half, first + CITY * floor as f64 - 0.02, half, first + CITY * floor as f64 + 0.16], 0.025, trim, details);
        }
    }
    let grid = Grid { sill: 1.3, storey: CITY, floors, gap: 3.1, half: 0.5, high: 1.8, frame: trim };
    for wall in [RIGHT, BACK, LEFT] {
        body.windows(wall, &grid, details);
    }
    body.front_ledge(high - 0.35, 0.5, 0.6, trim, walls);
    if roof > 0.5 {
        mansard(body, roof, coat, tiles, bays, trim, walls, details);
    } else {
        // A low wall round a flat roof.
        body.walls_from(high, high + 1.0, coat.times(1.05), walls);
        body.flat_roof(high + 0.6, FLAT, walls);
        body.front_ledge(high + 1.0, 0.16, 0.12, trim, walls);
        body.site.block(walls, [-0.6 * body.depth, 0.4 * half * (2.0 * dice(16) - 1.0), high], 3.0, 4.0, 2.6, coat.times(0.8));
    }
    // A round tower where the row ends.
    let end = if body.free[1] < 0.5 * high { 1.0 } else { -1.0 };
    if body.free[0].min(body.free[1]) < 0.5 * high && dice(60) < 0.6 {
        let middle = [-1.5, end * (half - 1.5)];
        let top = high + 1.6;
        body.site.round(walls, middle, 12, &[(first + 0.3, 0.9, trim), (first + 1.0, 2.0, coat), (top, 2.0, trim), (top + 0.3, 2.35, trim), (top + 0.31, 2.2, COPPER), (top + 1.9, 1.7, COPPER), (top + 3.4, 0.55, COPPER), (top + 5.2, 0.05, COPPER)]);
        for floor in 0..above {
            for turn in 0..3 {
                let (sine, cosine) = elementary::sin_cos(turn as f64 * 0.95 - if end > 0.0 { 0.35 } else { 1.55 });
                let up = first + CITY * floor as f64 + 0.8;
                let round = |across: f64, up: f64, out: f64| body.site.at(middle[0] + (2.0 + out) * cosine - across * sine, middle[1] + (2.0 + out) * sine + across * cosine, up);
                details.on_wall((Part::WINDOWS, "window"), &round, [0.0, up], [0.66, 1.9, 0.08], None, |details| {
                    body.site.bar(details, [middle[0] + 1.75 * cosine, middle[1] + 1.75 * sine, up], [middle[0] + 1.75 * cosine, middle[1] + 1.75 * sine, up + 1.9], 0.33, PANE);
                });
            }
        }
    }
}

/// Steep in front and behind, flat above, with a dormer over each shop.
fn mansard(body: &Body, roof: f64, coat: Finish, tiles: Finish, bays: usize, trim: Finish, walls: &mut Builder, details: &mut Builder) {
    let (half, depth, high) = (body.half, body.depth, body.high);
    const IN: f64 = 1.25;
    let top = high + roof;
    walls.face(&[body.at(-half, high, 0.0), body.at(half, high, 0.0), body.at(half, top, IN), body.at(-half, top, IN)], tiles);
    walls.face(&[body.at(half, high, depth), body.at(-half, high, depth), body.at(-half, top, depth - IN), body.at(half, top, depth - IN)], tiles);
    walls.face(&[body.at(half, high, 0.0), body.at(half, high, depth), body.at(half, top, depth - IN), body.at(half, top, IN)], coat);
    walls.face(&[body.at(-half, high, depth), body.at(-half, high, 0.0), body.at(-half, top, IN), body.at(-half, top, depth - IN)], coat);
    walls.face(&[body.at(-half, top, IN), body.at(half, top, IN), body.at(half, top, depth - IN), body.at(-half, top, depth - IN)], tiles.times(0.8));
    for i in 0..bays {
        let across = (i as f64 + 0.5 - 0.5 * bays as f64) * 2.0 * half / bays as f64;
        body.site.block(walls, [-0.95, across, high + 0.35], 1.5, 1.7, 2.1, trim);
        body.site.block(walls, [-0.95, across, high + 2.45], 1.75, 1.95, 0.16, tiles);
        let site = body.site.moved(-0.2, 0.0, 0.0);
        let dormer = Body::new(site, half, 1.0, high, 0.0);
        dormer.window(FRONT, [across, high + 0.7], [0.5, 1.5], trim.times(0.9), details);
    }
    for side in [-1.0, 1.0] {
        body.site.block(walls, [-0.5 * depth, side * (half - 0.6), top - 0.5], 1.8, 0.7, 2.0, Finish::new(Material::Concrete, [0.215, 0.078, 0.052]).scanned(BRICK_SOOTY));
    }
}

/// A house of our days: a frame with large windows, a front of glass, or white bands with balconies.
pub(super) fn loft(body: &Body, floors: usize, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder, photo: &mut Builder) {
    const COATS: [[f64; 3]; 5] = [[0.62, 0.61, 0.58], [0.120, 0.075, 0.058], [0.235, 0.095, 0.045], [0.30, 0.31, 0.32], [0.090, 0.095, 0.105]];
    const SCANS: [u8; 5] = [CONCRETE_CLEAN, BRICK_DARK, BRICK_NEW, CONCRETE_CLEAN, BRICK_DARK];
    let (half, high) = (body.half, body.high);
    let kind = ((dice(14) * 3.0) as usize).min(2);
    let coat = match kind {
        1 => Finish::new(Material::Steel, [0.16, 0.19, 0.21]).scanned(STEEL_PAINTED),
        2 => Finish::new(Material::Plain, [0.72, 0.71, 0.68]).scanned(CONCRETE_CLEAN),
        _ => Finish::new(Material::Concrete, pick(&COATS, dice(12))).scanned(SCANS[((dice(12) * 5.0) as usize).min(4)]),
    };
    let dark = Finish::new(Material::Steel, [0.040, 0.043, 0.048]).scanned(STEEL_PAINTED);
    body.walls(high, coat, walls);
    body.walls_from(high, high + 0.7, coat, walls);
    body.flat_roof(high + 0.3, FLAT, walls);
    // The highest floor stands back.
    let inner = Body::new(body.site.moved(-3.0, 0.0, high), half - 2.2, (body.depth - 5.0).max(4.0), 3.1, 0.0);
    inner.walls(3.1, dark, walls);
    inner.site.slab(walls, [-0.5 * inner.depth, 0.0, 3.1], inner.depth + 1.6, 2.0 * inner.half + 1.6, 0.3, coat);
    for wall in [FRONT, BACK] {
        inner.sheet(wall, [-inner.half + 0.3, 0.2, inner.half - 0.3, 2.9], 0.03, PANE, details);
        if wall == FRONT {
            let across = [-inner.half + 0.3, inner.half - 0.3];
            Glazing { wall, across, up: [0.2, 2.9], step: 1.9, frame: dark, behind: Behind::Rooms, number: 90 }.build(&inner, dice, photo);
        }
    }
    let posts = |wall: usize, step: f64, low: f64, top: f64, finish: Finish, details: &mut Builder| {
        let half = body.half_of(wall);
        let count = (2.0 * half / step).round().max(1.0) as usize;
        for i in 0..count + 1 {
            let across = (2.0 * i as f64 / count as f64 - 1.0) * (half - 0.06);
            body.sheet(wall, [across - 0.06, low, across + 0.06, top], 0.08, finish, details);
        }
    };
    // A lobby of glass, or shops.
    body.sheet(FRONT, [-half + 0.5, 0.1, half - 0.5, 0.3 + LOFT], 0.04, PANE, details);
    for i in 0..((half / 1.6) as usize) {
        let across = -half + 0.5 + 3.2 * i as f64;
        body.sheet(FRONT, [across, 0.0, across + 0.35, 0.3 + LOFT], 0.06, coat.times(0.8), details);
        body.site.block(photo, [0.12, across + 0.175, 0.0], 0.24, 0.35, 0.3 + LOFT, coat.times(0.8));
    }
    Glazing { wall: FRONT, across: [-half + 0.5, half - 0.5], up: [0.1, 0.3 + LOFT], step: 1.6, frame: dark, behind: Behind::Lobby, number: 91 }.build(body, dice, photo);
    let level = |floor: usize| 0.5 + LOFT * floor as f64;
    for wall in [FRONT, BACK, RIGHT, LEFT] {
        let half = body.half_of(wall);
        let first = if wall == FRONT { 1 } else { 0 };
        let hidden = match wall { RIGHT => body.free[1], LEFT => body.free[0], _ => -body.down };
        for floor in (first..floors).filter(|&floor| level(floor) >= hidden) {
            let low = level(floor);
            let number = (wall * 20 + floor) as u64;
            // Nobody sees the backs from near.
            let is_near = wall != BACK;
            match kind {
                1 => {
                    body.sheet(wall, [-half + 0.15, low + 0.12, half - 0.15, low + LOFT - 0.12], 0.04, PANE, details);
                    if is_near {
                        // As many as there are posts.
                        let count = (2.0 * half / 1.6).round().max(1.0);
                        let glazing = Glazing { wall, across: [-half + 0.06, half - 0.06], up: [low + 0.12, low + LOFT - 0.12], step: (2.0 * half - 0.12) / count, frame: coat, behind: Behind::Rooms, number };
                        glazing.build(body, dice, photo);
                        glazing.floor_edge(body, [low + LOFT - 0.12, low + LOFT + 0.12], photo);
                    }
                }
                2 => {
                    body.sheet(wall, [-half + 0.6, low + 0.7, half - 0.6, low + LOFT - 0.45], 0.04, PANE, details);
                    if is_near {
                        Glazing { wall, across: [-half + 0.6, half - 0.6], up: [low + 0.7, low + LOFT - 0.45], step: 1.7, frame: dark, behind: Behind::Rooms, number }.build(body, dice, photo);
                    }
                }
                _ => {
                    let count = ((2.0 * half - 0.8) / 3.3).floor().max(1.0);
                    for i in 0..count as usize {
                        let across = (i as f64 + 0.5 - 0.5 * count) * (2.0 * half - 0.8) / count;
                        // Not all are above each other.
                        let aside = if floor % 2 == 0 { -0.25 } else { 0.25 };
                        body.window(wall, [across + aside, low + 0.45], [1.15, 2.35], dark, details);
                        if is_near {
                            let middle = across + aside;
                            let number = 100 + number * 12 + i as u64;
                            Glazing { wall, across: [middle - 1.15, middle + 1.15], up: [low + 0.45, low + 2.8], step: 1.15, frame: dark, behind: Behind::Rooms, number }.build(body, dice, photo);
                        }
                    }
                }
            }
        }
        if kind == 1 && level(floors) > hidden {
            posts(wall, 1.6, hidden.max(level(first)), high, coat, details);
        }
    }
    // Balconies on the front.
    for floor in 1..floors {
        let up = level(floor) + 0.05;
        let wide = 2.0 * half;
        let some: &[(f64, f64)] = match kind {
            2 => &[(0.0, 0.94)],
            0 if floor % 2 == 0 => &[(-0.31, 0.2), (0.17, 0.2)],
            0 => &[(-0.12, 0.2), (0.33, 0.2)],
            _ => &[],
        };
        for &(middle, share) in some {
            let (across, wide) = (middle * wide, share * wide);
            body.site.slab(walls, [0.7, across, up - 0.2], 1.6, wide, 0.22, coat.times(1.05));
            let (near, reach) = (1.42, 0.5 * wide - 0.05);
            let site = &body.site;
            for (from, to) in [([near, -reach], [near, reach]), ([0.0, -reach], [near, -reach]), ([near, reach], [0.0, reach])] {
                let (a, b) = (site.at(from[0], across + from[1], up), site.at(to[0], across + to[1], up));
                let top = math::UP * (1.0 * site.size);
                details.face(&[a, b, b + top, a + top], RAIL);
                details.face(&[b, a, a + top, b + top], RAIL);
                balustrade(site, [from[0], across + from[1], up], [to[0], across + to[1], up], 1.03, photo);
            }
        }
    }
}

/// By the sea: a veranda with a balcony on it, high windows, a roof that hangs over, and a turret or a gable.
pub(super) fn villa(whole: &Body, floors: usize, roof: f64, taste: &Taste, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    let half = whole.half - 0.9;
    let body = Body { site: whole.site.moved(-VERANDA, 0.0, 0.0), half, depth: whole.depth - VERANDA - 0.6, high: whole.high, down: whole.down, free: [-whole.down; 2] };
    let coat = scanned(Finish::new(Material::Plain, pick(taste.plasters, dice(12))), taste.scans.plasters, dice(58)).times(0.95 + 0.1 * dice(10));
    let tiles = roofed(Finish::new(Material::Plain, pick(taste.tiles, dice(13))), &taste.scans, dice(59));
    let shutter = Finish::new(Material::Plain, pick(&[[0.10, 0.24, 0.34], [0.09, 0.26, 0.19], [0.40, 0.09, 0.07], [0.20, 0.22, 0.24]], dice(24)));
    let high = body.high;
    body.walls(high, coat, walls);
    body.hipped_roof(roof, 0.65, tiles, WHITE, walls);
    body.sheet(FRONT, [-half, -body.down, half, 0.5], 0.03, TRIM.times(0.6), details);
    let grid = Grid { sill: 1.3, storey: VILLA, floors, gap: 2.8, half: 0.5, high: 1.6, frame: WHITE };
    for wall in [RIGHT, BACK, LEFT] {
        body.windows(wall, &grid, details);
    }
    // To the front, doors of glass on each floor.
    let count = ((2.0 * half) / 2.3).floor().max(3.0);
    for floor in 0..floors {
        for i in 0..count as usize {
            let across = (i as f64 + 0.5 - 0.5 * count) * 2.0 * half / count;
            let sill = 0.6 + VILLA * floor as f64;
            body.shuttered(FRONT, [across, sill], [0.52, 2.2], WHITE, if dice(23) < 0.7 { Some((0.84, shutter)) } else { None }, details);
        }
    }
    // The veranda, over the whole width or a part of it, with a roof that one can stand on.
    let (from, to) = if dice(61) < 0.5 { (-half, half) } else if dice(17) < 0.5 { (-half, 0.25 * half) } else { (-0.25 * half, half) };
    let (middle, wide) = (0.5 * (from + to), to - from);
    let up = 0.5 + VILLA - 0.35;
    body.site.block(walls, [0.5 * VERANDA, middle, -body.down], VERANDA, wide, body.down + 0.5, TRIM.times(0.75));
    body.site.slab(walls, [0.5 * VERANDA, middle, up], VERANDA + 0.2, wide + 0.3, 0.3, WHITE);
    let posts = (wide / 2.4).round().max(2.0) as usize;
    for i in 0..posts + 1 {
        let across = blend(from + 0.12, to - 0.12, i as f64 / posts as f64);
        body.site.bar(details, [VERANDA - 0.15, across, 0.5], [VERANDA - 0.15, across, up], 0.08, WHITE);
    }
    for (low, high) in [(0.5, 0.85), (up + 0.3, 0.95)] {
        body.site.railing(details, [VERANDA - 0.12, from + 0.1, low], [VERANDA - 0.12, to - 0.1, low], high, 0.24, WHITE);
        for end in [from + 0.1, to - 0.1] {
            body.site.railing(details, [0.0, end, low], [VERANDA - 0.12, end, low], high, 0.3, WHITE);
        }
    }
    if dice(62) < 0.5 {
        // Boxes with flowers along the balcony.
        let finish = Finish::new(Material::Plain, pick(&FLOWERS, dice(36)));
        let rail = |across: f64, up: f64, out: f64| body.on(FRONT, across, up, VERANDA + out);
        details.on_wall((Part::WINDOWS, "window box"), &rail, [middle, up + 0.75], [wide - 0.4, 0.3, 0.22], Some(finish.colour), |details| {
            body.site.block(details, [VERANDA - 0.02, middle, up + 0.75], 0.22, wide - 0.4, 0.3, finish);
        });
    }
    let shape = dice(14);
    if shape < 0.45 {
        // A turret with a pointed roof, at a corner of the front.
        let side = if dice(41) < 0.5 { -1.0 } else { 1.0 };
        let middle = [0.1, side * (half - 0.9)];
        let top = high + 1.7;
        body.site.round(walls, middle, 12, &[(-body.down, 1.75, coat), (top, 1.75, WHITE), (top + 0.05, 2.25, tiles), (top + 4.6, 0.05, tiles)]);
        for floor in 0..floors + 1 {
            for turn in 0..3 {
                let (sine, cosine) = elementary::sin_cos((turn as f64 - 1.0) * 0.9 + 0.35 * side);
                let place = [middle[0] + 1.55 * cosine, middle[1] + 1.55 * sine];
                // The highest ones are above the eaves.
                let (low, tall) = if floor == floors { (high + 0.3, 1.0) } else { (1.2 + VILLA * floor as f64, 1.7) };
                let round = |across: f64, up: f64, out: f64| body.site.at(middle[0] + (1.75 + out) * cosine - across * sine, middle[1] + (1.75 + out) * sine + across * cosine, up);
                details.on_wall((Part::WINDOWS, "window"), &round, [0.0, low], [0.6, tall, 0.1], None, |details| {
                    body.site.bar(details, [place[0], place[1], low], [place[0], place[1], low + tall], 0.3, PANE);
                });
            }
        }
    } else if shape < 0.8 {
        // A gable in the middle, with a window under it.
        let (wide, tall) = (2.3, (0.85 * roof).min(3.4));
        let near = -0.1;
        let back = 0.65 + tall / roof * half.min(0.5 * body.depth);
        walls.face(&[body.at(-wide, high, near), body.at(wide, high, near), body.at(0.0, high + tall, near)], coat);
        walls.face(&[body.at(wide + 0.3, high - 0.3, near - 0.3), body.at(wide + 0.3, high - 0.3, back), body.at(0.0, high + tall + 0.1, back), body.at(0.0, high + tall + 0.1, near - 0.3)], tiles);
        walls.face(&[body.at(-wide - 0.3, high - 0.3, back), body.at(-wide - 0.3, high - 0.3, near - 0.3), body.at(0.0, high + tall + 0.1, near - 0.3), body.at(0.0, high + tall + 0.1, back)], tiles);
        let front = Body::new(Site { foot: body.at(0.0, 0.0, near), ..body.site }, wide, 1.0, high, 0.0);
        front.window(FRONT, [0.0, high + 0.5], [0.5, 1.2], WHITE, details);
    }
    let across = half * (0.3 + 0.3 * dice(16)) * if dice(17) < 0.5 { -1.0 } else { 1.0 };
    body.site.block(walls, [-0.6 * body.depth, across, high + 0.4 * roof], 0.7, 0.7, 0.6 * roof + 0.9, WHITE.times(0.85));
}
