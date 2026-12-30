//! Large buildings that there is one of, so that one knows from afar where one is. They are landmarks, as in `harbour`.

use super::Part;
use super::build::Builder;
use super::harbour::containers;
use super::scans::{
    BOARDS_LEVEL, BRICK_OLD, CLOTH, CONCRETE_STAINED, COPPER_GREEN, HULL_PAINT, PLANKS_GREY, PLASTER_SMOOTH, STEEL_PAINTED, STONE_DRESSED,
    STONE_GRANITE, TILES_CLAY, TILES_SLATE,
};
use super::site::{BACK, Body, FRONT, Grid, LEFT, PANE, RIGHT, Site};
use super::yards::{RUBBLE, crown};
use math::blend;
use tb_types::{Finish, Material};

const WHITE: Finish = Finish::new(Material::Plain, [0.78, 0.77, 0.73]).scanned(PLASTER_SMOOTH);
/// The same white on steel.
const ENAMEL: Finish = WHITE.scanned(STEEL_PAINTED);
const STONE: Finish = Finish::new(Material::Concrete, [0.50, 0.44, 0.34]).scanned(STONE_DRESSED);
const PALE: Finish = Finish::new(Material::Concrete, [0.62, 0.58, 0.49]).scanned(STONE_DRESSED);
const GREY: Finish = Finish::new(Material::Concrete, [0.40, 0.40, 0.385]).scanned(CONCRETE_STAINED);
const BRICK: Finish = Finish::new(Material::Concrete, [0.270, 0.094, 0.058]).scanned(BRICK_OLD);
const TILES: Finish = Finish::new(Material::Plain, [0.230, 0.078, 0.044]).scanned(TILES_CLAY);
const SLATE: Finish = Finish::new(Material::Steel, [0.055, 0.062, 0.072]).scanned(TILES_SLATE);
const COPPER: Finish = Finish::new(Material::Steel, [0.150, 0.330, 0.260]).scanned(COPPER_GREEN);
const DARK: Finish = Finish::new(Material::Steel, [0.035, 0.038, 0.044]).scanned(STEEL_PAINTED);
const WOOD: Finish = Finish::new(Material::Plain, [0.150, 0.100, 0.062]).scanned(PLANKS_GREY);
const TURF: Finish = Finish::new(Material::Grass, [0.070, 0.115, 0.034]);
const ROCK: Finish = Finish::new(Material::Concrete, [0.255, 0.235, 0.200]).scanned(STONE_GRANITE);
const GOLD: Finish = Finish::new(Material::Metal, [0.80, 0.56, 0.18]);
const PI: f64 = std::f64::consts::PI;

/// A round clock on each side of a tower of this width.
fn clocks(site: &Site, half: f64, up: f64, radius: f64, builder: &mut Builder) {
    for quarter in 0..4 {
        let side = site.turned(quarter);
        let disc = |radius: f64, out: f64, finish: Finish, builder: &mut Builder| {
            let corners: Vec<math::Vec3> = (0..16)
                .map(|i| {
                    let (sine, cosine) = elementary::sin_cos(i as f64 * PI / 8.0);
                    side.at(half + out, radius * cosine, up + radius * sine)
                })
                .collect();
            builder.face(&corners, finish);
        };
        disc(radius * 1.14, 0.04, DARK, builder);
        disc(radius, 0.07, WHITE, builder);
        for (across, high) in [(0.42, 0.40), (-0.12, 0.72)] {
            side.bar(builder, [half + 0.12, 0.0, up], [half + 0.12, radius * across, up + radius * high], 0.05 * radius, DARK);
        }
    }
}

/// Its front has the gate. The hill is part of it.
pub(super) fn castle(site: &Site, builder: &mut Builder) {
    const TOP: f64 = 11.0;
    site.round(builder, [0.0, 0.0], 22, &[(-9.0, 40.0, TURF), (0.0, 36.0, TURF), (5.0, 30.5, TURF), (8.5, 24.5, ROCK), (TOP, 21.5, TURF), (TOP + 0.01, 0.0, TURF)]);
    let yard = site.moved(0.0, 0.0, TOP);
    // Four walls between four towers.
    const HALF: f64 = 14.0;
    const HIGH: f64 = 7.5;
    for quarter in 0..4 {
        let side = yard.turned(quarter);
        side.block(builder, [HALF, 0.0, -3.0], 1.6, 2.0 * HALF, HIGH + 3.0, RUBBLE);
        side.slab(builder, [HALF + 0.3, 0.0, HIGH - 0.1], 1.6, 2.0 * HALF, 0.5, RUBBLE.times(1.12));
        for i in 0..11 {
            side.block(builder, [HALF + 0.85, (i as f64 - 5.0) * 2.3, HIGH + 0.4], 0.5, 1.3, 1.0, RUBBLE.times(1.05));
        }
        let corner = [HALF, HALF];
        let high = [15.0, 12.0, 17.5, 12.5][quarter];
        let radius = [3.6, 3.2, 3.8, 3.2][quarter];
        side.round(builder, corner, 16, &[(-6.0, radius + 0.7, RUBBLE.times(0.85)), (0.0, radius, RUBBLE), (high - 1.0, radius, RUBBLE.times(1.1)), (high - 0.4, radius + 0.5, RUBBLE.times(1.1)), (high + 0.4, radius + 0.5, RUBBLE), (high + 0.41, 0.0, RUBBLE)]);
        if quarter % 2 == 0 {
            side.round(builder, corner, 16, &[(high + 0.3, radius + 0.8, TILES), (high + 8.0, 0.05, TILES)]);
            side.bar(builder, [corner[0], corner[1], high + 7.8], [corner[0], corner[1], high + 10.0], 0.05, DARK);
        } else {
            crown(&side.moved(corner[0], corner[1], high + 0.4), radius + 0.2, 10, builder);
        }
        for up in [3.5, 8.0] {
            side.block(builder, [corner[0] + radius - 0.1, corner[1], up], 0.3, 0.35, 1.5, DARK);
            side.block(builder, [corner[0], corner[1] + radius - 0.1, up], 0.35, 0.3, 1.5, DARK);
        }
    }
    // The gate, between two small towers.
    for left in [-3.0, 3.0] {
        yard.round(builder, [HALF + 0.8, left], 12, &[(-4.0, 1.9, RUBBLE), (9.5, 1.9, RUBBLE.times(1.1)), (10.0, 2.2, TILES), (14.0, 0.05, TILES)]);
    }
    yard.block(builder, [HALF + 0.7, 0.0, 0.0], 0.8, 3.0, 4.6, WOOD);
    // The keep: large, square, and with a turret that looks far.
    let keep = Body::new(yard.moved(3.5, 5.0, 0.0), 5.6, 11.2, 23.0, 3.0);
    keep.walls(23.0, RUBBLE.times(1.08), builder);
    keep.ledge(22.4, 1.3, 0.5, RUBBLE.times(1.15), builder);
    for quarter in 0..4 {
        let side = keep.site.moved(-5.6, 0.0, 0.0).turned(quarter);
        for i in 0..5 {
            side.block(builder, [5.85, (i as f64 - 2.0) * 2.55, 23.7], 0.5, 1.4, 1.2, RUBBLE.times(1.1));
        }
    }
    let slits = Grid { sill: 5.0, storey: 4.4, floors: 4, gap: 3.2, half: 0.38, high: 1.7, frame: PALE };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        keep.windows(wall, &slits, builder);
    }
    yard.round(builder, [-5.3, 8.3], 12, &[(18.0, 0.8, RUBBLE), (20.0, 2.0, RUBBLE), (29.0, 2.0, RUBBLE.times(1.1)), (29.4, 2.4, TILES), (35.0, 0.05, TILES)]);
    yard.bar(builder, [-5.3, 8.3, 34.6], [-5.3, 8.3, 38.0], 0.06, DARK);
    // The hall, white below a steep roof.
    let hall = Body::new(yard.moved(8.0, -7.0, 0.0), 4.6, 17.0, 11.0, 3.0);
    hall.walls(11.0, WHITE.times(0.92), builder);
    hall.hipped_roof(6.5, 0.4, TILES, WOOD, builder);
    let grid = Grid { sill: 2.0, storey: 4.0, floors: 2, gap: 2.8, half: 0.5, high: 2.0, frame: STONE };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        hall.windows(wall, &grid, builder);
    }
}

/// Of brick and pale stone. Its front has the arcade and the tower.
pub(super) fn town_hall(site: &Site, builder: &mut Builder) {
    let body = Body::new(site.moved(7.0, 0.0, 0.0), 16.0, 15.0, 13.0, 3.0);
    body.walls(13.0, BRICK, builder);
    // The roof's ridge goes along the front.
    let (half, depth) = (body.half, body.depth);
    let ridge = 20.5;
    builder.face(&[body.at(-half, 13.0, 0.0), body.at(half, 13.0, 0.0), body.at(half, ridge, 0.5 * depth), body.at(-half, ridge, 0.5 * depth)], COPPER);
    builder.face(&[body.at(half, 13.0, depth), body.at(-half, 13.0, depth), body.at(-half, ridge, 0.5 * depth), body.at(half, ridge, 0.5 * depth)], COPPER);
    builder.face(&[body.at(half, 13.0, 0.0), body.at(half, 13.0, depth), body.at(half, ridge, 0.5 * depth)], BRICK);
    builder.face(&[body.at(-half, 13.0, depth), body.at(-half, 13.0, 0.0), body.at(-half, ridge, 0.5 * depth)], BRICK);
    // An arcade before the ground floor.
    body.site.slab(builder, [1.2, 0.0, 4.6], 2.6, 2.0 * half, 0.7, PALE);
    body.sheet(FRONT, [-half, 0.0, half, 4.6], 0.03, DARK, builder);
    for i in 0..9 {
        let across = (i as f64 - 4.0) * 3.9;
        body.site.block(builder, [2.1, across, -3.0], 0.8, 0.9, 7.6, PALE);
        if i > 0 {
            // The arch between two pillars, in three straight parts.
            let left = across - 3.9 + 0.45;
            let right = across - 0.45;
            for (from, to) in [((left, 3.0), (left + 0.8, 4.2)), ((right, 3.0), (right - 0.8, 4.2))] {
                let (a, b) = (body.on(FRONT, from.0, from.1, 2.45), body.on(FRONT, to.0, to.1, 2.45));
                let (c, d) = (body.on(FRONT, to.0, 4.62, 2.45), body.on(FRONT, from.0, 4.62, 2.45));
                if from.0 < to.0 { builder.face(&[a, b, c, d], PALE) } else { builder.face(&[b, a, d, c], PALE) }
            }
        }
    }
    let grid = Grid { sill: 6.2, storey: 3.9, floors: 2, gap: 2.2, half: 0.58, high: 2.5, frame: PALE };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        body.windows(wall, &grid, builder);
        let half = body.half_of(wall);
        body.sheet(wall, [-half, 9.35, half, 9.65], 0.06, PALE, builder);
    }
    // Two gables that go up in steps, on both sides of the tower.
    for middle in [-10.4, 10.4] {
        for step in 0..6 {
            let wide = 5.2 * (1.0 - step as f64 / 6.0);
            body.site.block(builder, [0.15, middle, 13.0 + 1.35 * step as f64], 0.7, 2.0 * wide, 1.45, BRICK);
            body.site.block(builder, [0.15, middle, 14.4 + 1.35 * step as f64], 0.8, 2.0 * wide + 0.1, 0.16, PALE);
        }
        body.window(FRONT, [middle, 14.2], [0.6, 2.2], PALE, builder);
    }
    let tower = Body::new(body.site.moved(1.2, 0.0, 0.0), 3.3, 6.6, 27.0, 3.0);
    tower.walls(27.0, BRICK.times(0.95), builder);
    for up in [5.3, 13.2, 20.0] {
        tower.ledge(up, 0.4, 0.2, PALE, builder);
    }
    let slits = Grid { sill: 7.0, storey: 4.2, floors: 3, gap: 2.6, half: 0.45, high: 2.2, frame: PALE };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        tower.windows(wall, &slits, builder);
    }
    let middle = tower.site.moved(-3.3, 0.0, 0.0);
    clocks(&middle, 3.3, 23.4, 1.9, builder);
    tower.ledge(26.4, 0.8, 0.5, PALE, builder);
    middle.round(builder, [0.0, 0.0], 8, &[(27.0, 3.2, COPPER), (29.0, 2.0, PALE), (32.0, 2.0, COPPER), (32.3, 2.4, COPPER), (34.0, 1.2, COPPER), (39.5, 0.05, COPPER)]);
    middle.bar(builder, [0.0, 0.0, 39.0], [0.0, 0.0, 41.5], 0.06, GOLD);
}

/// Columns before its front, and a dome with a clock below it.
pub(super) fn customs_house(site: &Site, builder: &mut Builder) {
    let body = Body::new(site.moved(7.0, 0.0, 0.0), 19.0, 17.0, 14.0, 3.0);
    body.walls(14.0, STONE, builder);
    body.flat_roof(14.6, GREY, builder);
    body.ledge(13.4, 0.9, 0.6, PALE, builder);
    body.ledge(4.7, 0.4, 0.2, PALE, builder);
    let grid = Grid { sill: 1.4, storey: 4.6, floors: 1, gap: 3.0, half: 0.6, high: 2.2, frame: PALE };
    let high = Grid { sill: 6.0, storey: 4.0, floors: 2, high: 2.4, ..grid };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        body.windows(wall, &grid, builder);
        body.windows(wall, &high, builder);
    }
    // Stairs, six columns, and a gable on them.
    for step in 0..5 {
        let more = 0.45 * (4 - step) as f64;
        body.site.block(builder, [1.9, 0.0, -3.0], 3.8 + 2.0 * more, 15.0 + 2.0 * more, 3.35 + 0.3 * step as f64, PALE.times(0.85));
    }
    for i in 0..6 {
        let across = (i as f64 - 2.5) * 2.6;
        body.site.round(builder, [3.0, across], 12, &[(1.5, 0.75, PALE), (1.9, 0.6, PALE), (11.2, 0.5, PALE), (11.6, 0.8, PALE), (11.9, 0.8, PALE)]);
    }
    body.site.slab(builder, [1.8, 0.0, 11.9], 4.0, 15.6, 1.3, PALE);
    let (near, back) = (-3.8, 1.0);
    builder.face(&[body.at(-7.9, 13.2, near), body.at(7.9, 13.2, near), body.at(0.0, 16.4, near)], PALE);
    builder.face(&[body.at(-7.0, 13.5, near - 0.03), body.at(7.0, 13.5, near - 0.03), body.at(0.0, 16.0, near - 0.03)], STONE.times(0.8));
    builder.face(&[body.at(8.1, 13.2, near - 0.2), body.at(8.1, 13.2, back), body.at(0.0, 16.6, back), body.at(0.0, 16.6, near - 0.2)], COPPER);
    builder.face(&[body.at(-8.1, 13.2, back), body.at(-8.1, 13.2, near - 0.2), body.at(0.0, 16.6, near - 0.2), body.at(0.0, 16.6, back)], COPPER);
    // The drum with its columns, the dome, and a lantern.
    let middle = body.site.moved(-8.5, 0.0, 0.0);
    middle.block(builder, [0.0, 0.0, 14.0], 13.0, 13.0, 3.4, STONE);
    clocks(&middle, 6.5, 0.0 + 15.9, 1.15, builder);
    middle.round(builder, [0.0, 0.0], 24, &[(17.4, 5.2, STONE), (22.0, 5.2, PALE), (22.4, 5.9, PALE), (22.9, 5.9, COPPER), (23.0, 5.5, COPPER), (25.4, 5.0, COPPER), (27.4, 3.9, COPPER), (28.9, 2.3, COPPER), (29.4, 1.3, PALE), (31.4, 1.3, COPPER), (33.0, 0.1, GOLD), (35.0, 0.03, GOLD)]);
    for i in 0..12 {
        let (sine, cosine) = elementary::sin_cos((i as f64 + 0.5) * PI / 6.0);
        middle.bar(builder, [5.5 * cosine, 5.5 * sine, 17.4], [5.5 * cosine, 5.5 * sine, 22.0], 0.3, PALE);
        let (sine, cosine) = elementary::sin_cos(i as f64 * PI / 6.0);
        let wall = |across: f64, up: f64, out: f64| middle.at((5.2 + out) * cosine - across * sine, (5.2 + out) * sine + across * cosine, up);
        builder.on_wall((Part::WINDOWS, "window"), &wall, [0.0, 18.3], [1.0, 2.9, 0.05].map(|long| long * site.size), None, |builder| {
            middle.bar(builder, [4.85 * cosine, 4.85 * sine, 18.3], [4.85 * cosine, 4.85 * sine, 21.2], 0.5, PANE);
        });
    }
}

/// Long and white, with balconies along each floor. It looks at the sea. `photo` is for what only photographs show.
pub(super) fn hotel(site: &Site, builder: &mut Builder, photo: &mut Builder) {
    const FLOORS: usize = 5;
    const STOREY: f64 = 3.6;
    let high = 1.0 + STOREY * FLOORS as f64;
    let body = Body::new(site.moved(6.0, 0.0, 0.0), 22.0, 13.0, high, 4.0);
    body.walls(high, WHITE, builder);
    body.sheet(FRONT, [-22.0, -4.0, 22.0, 1.0], 0.04, PALE.times(0.7), builder);
    // A steep roof of slate with round-topped dormers, and awnings in one colour.
    let top = high + 4.2;
    let (half, depth) = (body.half, body.depth);
    builder.face(&[body.at(-half, high, 0.0), body.at(half, high, 0.0), body.at(half, top, 1.8), body.at(-half, top, 1.8)], SLATE);
    builder.face(&[body.at(half, high, depth), body.at(-half, high, depth), body.at(-half, top, depth - 1.8), body.at(half, top, depth - 1.8)], SLATE);
    builder.face(&[body.at(-half, top, 1.8), body.at(half, top, 1.8), body.at(half, top, depth - 1.8), body.at(-half, top, depth - 1.8)], SLATE);
    body.ledge(high - 0.3, 0.5, 0.5, PALE, builder);
    let cloth = Finish::new(Material::Plain, [0.10, 0.28, 0.42]).scanned(CLOTH);
    let count = 14;
    let place = |i: usize| (i as f64 - 0.5 * (count as f64 - 1.0)) * 2.55;
    for floor in 0..FLOORS {
        let sill = 1.1 + STOREY * floor as f64;
        for i in 0..count {
            let across = place(i);
            if across.abs() < 3.9 {
                continue;
            }
            body.window(FRONT, [across, sill], [0.62, 2.4], PALE, builder);
            if floor == 0 || (floor + i) % 3 == 0 {
                let (left, right) = (across - 0.95, across + 0.95);
                builder.face(&[body.on(FRONT, left, sill + 1.9, 1.1), body.on(FRONT, right, sill + 1.9, 1.1), body.on(FRONT, right, sill + 2.6, 0.08), body.on(FRONT, left, sill + 2.6, 0.08)], cloth);
                body.sheet(FRONT, [left, sill + 1.65, right, sill + 1.9], 1.1, WHITE, builder);
            }
        }
        if floor > 0 {
            for side in [-1.0, 1.0] {
                let (from, to) = (side * 4.2, side * 18.0);
                body.site.slab(builder, [0.6, 0.5 * (from + to), sill - 0.3], 1.3, 13.8, 0.18, PALE);
                body.site.railing(builder, [1.2, from.min(to), sill - 0.12], [1.2, from.max(to), sill - 0.12], 1.0, 0.26, DARK);
            }
        }
    }
    for i in 0..count {
        body.site.block(builder, [-0.9, place(i), high + 0.4], 1.5, 1.5, 2.2, WHITE);
        let dormer = Body::new(body.site.moved(-0.15, 0.0, 0.0), 1.0, 1.0, 1.0, 0.0);
        dormer.window(FRONT, [place(i), high + 0.7], [0.42, 1.5], PALE, builder);
    }
    let grid = Grid { sill: 2.0, storey: STOREY, floors: FLOORS, gap: 2.9, half: 0.55, high: 1.9, frame: PALE };
    for wall in [RIGHT, BACK, LEFT] {
        body.windows(wall, &grid, builder);
    }
    // The middle stands out, with the entrance below a roof of glass and iron.
    let front = Body::new(body.site.moved(1.6, 0.0, 0.0), 4.0, 6.0, high + 3.2, 4.0);
    front.walls(front.high, WHITE.times(1.02), builder);
    front.ledge(front.high, 0.5, 0.4, PALE, builder);
    front.site.round(builder, [-3.0, 0.0], 16, &[(front.high + 0.5, 3.5, SLATE), (front.high + 2.6, 3.0, SLATE), (front.high + 4.2, 1.4, SLATE), (front.high + 5.0, 0.1, SLATE)]);
    let tall = Grid { sill: 5.0, storey: STOREY, floors: FLOORS - 1, gap: 2.2, half: 0.6, high: 2.6, frame: PALE };
    front.windows(FRONT, &tall, builder);
    let wall = |across: f64, up: f64, out: f64| front.on(FRONT, across, up, out);
    builder.on_wall((Part::WINDOWS, "entrance"), &wall, [0.0, 0.0], [4.8, 3.4, 0.05].map(|long| long * site.size), None, |builder| {
        front.sheet(FRONT, [-2.4, 0.0, 2.4, 3.4], 0.04, PANE, builder);
    });
    front.site.slab(builder, [1.4, 0.0, 3.7], 3.0, 7.0, 0.22, DARK);
    for left in [-3.2, 3.2] {
        front.site.bar(builder, [2.6, left, 0.0], [2.6, left, 3.7], 0.09, DARK);
    }
    // Two round towers at the ends, with domes.
    for side in [-1.0, 1.0] {
        let middle = [-1.6, side * 20.4];
        body.site.round(builder, middle, 18, &[(-4.0, 3.6, PALE.times(0.7)), (1.0, 3.4, WHITE), (high + 1.0, 3.4, PALE), (high + 1.3, 3.9, PALE), (high + 1.8, 3.9, SLATE), (high + 3.6, 3.5, SLATE), (high + 5.8, 2.0, SLATE), (high + 6.6, 0.7, WHITE), (high + 8.0, 0.7, SLATE), (high + 9.4, 0.05, GOLD)]);
        for floor in 0..FLOORS {
            for turn in 0..5 {
                let (sine, cosine) = elementary::sin_cos((turn as f64 - 2.0) * 0.62 + 0.3 * side);
                let up = 2.0 + STOREY * floor as f64;
                // A kit's window lies on the nearest of the tower's 18 flat faces, which the post of glass sticks out of.
                let (left, ahead) = elementary::sin_cos((40.0 * (turn as f64 - 2.0) + 30.0 * side) * PI / 180.0);
                let wall = |across: f64, up: f64, out: f64| body.site.at(middle[0] + (3.35 + out) * ahead - across * left, middle[1] + (3.35 + out) * left + across * ahead, up);
                builder.on_wall((Part::WINDOWS, "window"), &wall, [0.0, up], [0.84, 2.0, 0.05].map(|long| long * site.size), None, |builder| {
                    body.site.bar(builder, [middle[0] + 3.15 * cosine, middle[1] + 3.15 * sine, up], [middle[0] + 3.15 * cosine, middle[1] + 3.15 * sine, up + 2.0], 0.42, PANE);
                });
            }
        }
    }
    // Flags on the roof, which one sees from both sides.
    for (i, across) in [-13.0, -6.5, 6.5, 13.0].into_iter().enumerate() {
        let colour = [[0.08, 0.22, 0.48], [0.62, 0.07, 0.05], [0.75, 0.55, 0.08], [0.10, 0.36, 0.20]][i];
        body.site.bar(builder, [-3.0, across, top], [-3.0, across, top + 5.5], 0.05, WHITE);
        let [a, b, c, d] = [(0.0, 4.0), (2.3, 3.8), (2.3, 5.2), (0.0, 5.4)].map(|(left, up)| body.site.at(-3.0, across + left, top + up));
        builder.as_part(Part::PLAIN, |builder| {
            builder.face(&[a, b, c, d], Finish::new(Material::Plain, colour));
            builder.face(&[b, a, d, c], Finish::new(Material::Plain, colour));
        });
        flag(&body.site.moved(-3.0, across, top + 4.0), photo);
    }
}

/// The hotel's own, in the wind to the left: navy with a band of cream, so that nobody takes it for a marshal's.
fn flag(site: &Site, builder: &mut Builder) {
    const NAVY: Finish = Finish::new(Material::Plain, [0.050, 0.070, 0.120]).scanned(CLOTH);
    const CREAM: Finish = Finish::new(Material::Plain, [0.500, 0.460, 0.370]).scanned(CLOTH);
    // How far along, to the side and down each fold is.
    const FOLDS: [(f64, f64, f64); 5] = [(0.0, 0.0, 0.0), (0.6, 0.13, 0.03), (1.2, -0.10, 0.09), (1.75, 0.11, 0.15), (2.3, -0.04, 0.24)];
    for (low, high, finish) in [(0.0, 0.5, NAVY), (0.5, 0.9, CREAM), (0.9, 1.4, NAVY)] {
        for pair in FOLDS.windows(2) {
            let on = |(along, aside, down): (f64, f64, f64), up: f64| site.at(aside, along, up - down);
            let [a, b, c, d] = [on(pair[0], low), on(pair[1], low), on(pair[1], high), on(pair[0], high)];
            builder.face(&[a, b, c, d], finish);
            builder.face(&[b, a, d, c], finish);
        }
    }
}

/// The ship's bow is ahead. The crane goes over it on rails.
pub(super) fn dock(site: &Site, builder: &mut Builder) {
    let red = Finish::new(Material::Steel, [0.330, 0.085, 0.045]).scanned(HULL_PAINT);
    let primer = Finish::new(Material::Steel, [0.36, 0.37, 0.36]).scanned(HULL_PAINT);
    let ship = site.moved(-2.0, 0.0, 2.2);
    let frames = [(-30.0, 6.5, 13.0), (-22.0, 8.6, 11.8), (12.0, 8.6, 11.8), (20.0, 7.6, 13.0), (27.0, 4.6, 14.4), (33.0, 0.2, 16.0)];
    ship.hull(builder, &frames, 5.0, red, primer);
    // Blocks below it, and plates that are only primed.
    for i in 0..9 {
        site.block(builder, [-28.0 + 6.4 * i as f64, 0.0, -4.0], 1.6, 9.0, 5.6, WOOD);
    }
    ship.block(builder, [-20.0, 0.0, 11.8], 11.0, 13.0, 6.5, ENAMEL.times(0.85));
    ship.block(builder, [-21.0, 0.0, 18.3], 7.0, 10.0, 2.8, primer);
    ship.block(builder, [-20.0, 0.0, 14.8], 11.1, 11.0, 0.9, PANE);
    ship.block(builder, [6.0, 0.0, 11.8], 9.0, 10.0, 1.4, red.times(1.2));
    // Scaffolds along both sides. Those of the kits take their place in photographs.
    builder.as_part(Part::PLAIN, |builder| {
        for side in [-1.0, 1.0] {
            for i in 0..10 {
                let ahead = -29.0 + 5.4 * i as f64;
                for out in [10.0, 11.6] {
                    site.bar(builder, [ahead, side * out, -2.0], [ahead, side * out, 14.5], 0.07, GREY);
                }
            }
            for level in 0..4 {
                let up = 3.2 + 3.4 * level as f64;
                site.slab(builder, [-4.7, side * 10.8, up], 49.0, 1.5, 0.12, WOOD);
                site.bar(builder, [-29.0, side * 11.6, up + 1.0], [19.6, side * 11.6, up + 1.0], 0.05, GREY);
            }
        }
    });
    // The crane, in the shipyard's yellow.
    let yellow = Finish::new(Material::Steel, [0.62, 0.40, 0.035]).scanned(STEEL_PAINTED);
    let at = 4.0;
    const HIGH: f64 = 40.0;
    for side in [-1.0, 1.0] {
        for ahead in [-7.0, 7.0] {
            site.bar(builder, [at + ahead, side * 17.0, 0.6], [at + 0.45 * ahead, side * 15.5, HIGH], 0.75, yellow);
            site.block(builder, [at + ahead, side * 17.0, -2.0], 4.0, 1.8, 3.4, DARK);
        }
        site.bar(builder, [at - 6.2, side * 16.7, 8.0], [at + 6.2, side * 16.7, 8.0], 0.45, yellow);
        site.bar(builder, [at - 4.9, side * 16.2, 22.0], [at + 4.9, side * 16.2, 22.0], 0.4, yellow);
    }
    for ahead in [-3.0, 3.0] {
        site.slab(builder, [at + ahead, 0.0, HIGH], 1.8, 39.0, 4.2, yellow);
    }
    // Stripes at its ends, the trolley with its cab, and a part of the ship on its ropes.
    for side in [-1.0, 1.0] {
        site.block(builder, [at, side * 18.4, HIGH + 0.3], 8.2, 0.9, 3.6, DARK);
    }
    site.block(builder, [at, 4.0, HIGH + 4.2], 9.0, 5.0, 2.6, ENAMEL);
    site.slab(builder, [at, 4.0, HIGH - 2.6], 3.0, 3.0, 2.4, PANE);
    for (ahead, left) in [(-1.6, 1.0), (1.6, 1.0), (-1.6, 7.0), (1.6, 7.0)] {
        site.bar(builder, [at + ahead, left, 28.5], [at + ahead, left, HIGH], 0.06, DARK);
    }
    site.slab(builder, [at, 4.0, 24.0], 7.0, 8.5, 4.6, red);
}

/// Its arm goes ahead over a ship, and back over the containers behind it.
pub(super) fn gantry(site: &Site, dice: &impl Fn(u64) -> f64, builder: &mut Builder) {
    let paint = Finish::new(Material::Steel, [[0.055, 0.17, 0.33], [0.50, 0.075, 0.045], [0.60, 0.62, 0.60]][((dice(0) * 3.0) as usize).min(2)]).scanned(STEEL_PAINTED);
    const HIGH: f64 = 27.0;
    const TIP: f64 = 45.0;
    for left in [-8.0, 8.0] {
        for ahead in [-8.5, 8.5] {
            site.bar(builder, [ahead, left, 1.0], [ahead, left, if ahead > 0.0 { TIP } else { HIGH + 2.0 }], 0.55, paint);
            site.block(builder, [ahead, left, -1.0], 2.0, 3.4, 2.4, DARK);
        }
        site.bar(builder, [-8.5, left, 11.0], [8.5, left, 11.0], 0.5, paint);
        site.bar(builder, [-8.5, left, HIGH], [8.5, left, 11.0], 0.28, paint);
        // Ties from the top to both ends of the arm.
        for (ahead, thick) in [(24.0, 0.13), (38.0, 0.13)] {
            site.bar(builder, [8.5, 0.35 * left, TIP], [ahead, 0.35 * left, HIGH + 2.0], thick, paint);
        }
        site.bar(builder, [8.5, 0.35 * left, TIP], [-14.0, 0.35 * left, HIGH + 2.0], 0.16, paint);
        // The arm.
        site.slab(builder, [12.0, 0.35 * left, HIGH], 62.0, 1.1, 2.0, paint);
    }
    for (ahead, up) in [(-8.5, HIGH), (8.5, HIGH), (8.5, TIP - 0.6), (-8.5, 11.0)] {
        site.bar(builder, [ahead, -8.0, up], [ahead, 8.0, up], 0.45, paint);
    }
    for i in 0..13 {
        let ahead = -18.0 + 5.0 * i as f64;
        site.bar(builder, [ahead, -2.8, HIGH + 1.0], [ahead, 2.8, HIGH + 1.0], 0.16, paint);
    }
    // The house with its motors, the cab, and a container on its ropes.
    site.block(builder, [-12.0, 0.0, HIGH + 2.0], 9.0, 6.0, 4.0, ENAMEL);
    let at = blend(-4.0, 14.0, dice(1));
    site.slab(builder, [at, 3.2, HIGH - 3.0], 2.4, 2.2, 2.6, PANE);
    let up = blend(8.0, 19.0, dice(2));
    for (ahead, left) in [(-1.0, -4.0), (1.0, -4.0), (-1.0, 4.0), (1.0, 4.0)] {
        site.bar(builder, [at + ahead, left, up + 2.6], [at + ahead, 0.4 * left, HIGH], 0.04, DARK);
    }
    let load = Site { ..site.moved(at, 0.0, up) }.turned(1);
    containers(&load, 1, 1, dice, 0.0, builder);
}

/// Of concrete, with the lift's tower at one end and a chimney beside it.
pub(super) fn silos(site: &Site, builder: &mut Builder) {
    const HIGH: f64 = 30.0;
    for row in [-3.7, 3.7] {
        for i in 0..5 {
            let left = -11.5 + 7.2 * i as f64;
            site.round(builder, [row, left], 18, &[(-3.0, 3.65, GREY.times(0.8)), (4.0, 3.65, GREY), (HIGH, 3.65, GREY)]);
        }
    }
    site.block(builder, [0.0, 2.9, HIGH], 14.5, 36.4, 0.8, GREY.times(0.85));
    let house = Body::new(site.moved(4.5, 2.9, HIGH + 0.8), 17.5, 9.0, 5.0, 0.0);
    house.walls(5.0, GREY.times(1.1), builder);
    house.flat_roof(5.0, GREY.times(0.7), builder);
    let tower = Body::new(site.moved(5.5, -17.6, 0.0), 3.6, 11.0, 44.0, 3.0);
    tower.walls(44.0, GREY.times(1.05), builder);
    tower.flat_roof(44.0, GREY.times(0.7), builder);
    let grid = Grid { sill: 1.6, storey: 5.2, floors: 8, gap: 2.8, half: 0.6, high: 1.7, frame: GREY.times(0.6) };
    let small = Grid { sill: 1.6, storey: 5.0, floors: 1, gap: 2.8, half: 0.7, high: 1.8, frame: GREY.times(0.6) };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        tower.windows(wall, &grid, builder);
        house.windows(wall, &small, builder);
    }
    // A blue band with a white one in it, on the front that one sees.
    let blue = Finish::new(Material::Plain, [0.045, 0.145, 0.31]);
    for wall in [FRONT, BACK] {
        house.sheet(wall, [-17.5, 3.7, 17.5, 4.8], 0.04, blue, builder);
        tower.sheet(wall, [-3.6, 40.6, 3.6, 43.4], 0.04, blue, builder);
        tower.sheet(wall, [-2.4, 41.6, 2.4, 42.4], 0.06, WHITE, builder);
    }
}

/// The first of it is where it leaves the land. Its foot is the water.
pub(super) fn pier(site: &Site, builder: &mut Builder) {
    const DECK: f64 = 3.4;
    let planks = Finish::new(Material::Plain, [0.33, 0.25, 0.17]).scanned(BOARDS_LEVEL);
    let mut part = |from: f64, to: f64, half: f64| {
        site.slab(builder, [0.5 * (from + to), 0.0, DECK - 0.4], to - from, 2.0 * half, 0.4, planks);
        let count = ((to - from) / 6.0).ceil() as usize;
        for i in 0..count + 1 {
            let ahead = blend(from + 0.4, to - 0.4, i as f64 / count as f64);
            for side in [-1.0, 1.0] {
                site.bar(builder, [ahead, side * (half - 0.4), -2.0], [ahead, side * (half - 0.4), DECK - 0.3], 0.18, WOOD);
            }
        }
        for side in [-1.0, 1.0] {
            site.railing(builder, [from, side * (half - 0.15), DECK], [to, side * (half - 0.15), DECK], 1.05, 0.5, ENAMEL);
        }
    };
    part(0.0, 34.0, 3.6);
    part(34.0, 58.0, 9.0);
    part(58.0, 74.0, 3.6);
    part(74.0, 104.0, 13.0);
    // Lamps along it.
    for i in 0..12 {
        let ahead = 4.0 + 6.0 * i as f64;
        let half = if (34.0..58.0).contains(&ahead) { 8.6 } else { 3.2 };
        for side in [-1.0, 1.0] {
            site.bar(builder, [ahead, side * half, DECK], [ahead, side * half, DECK + 3.6], 0.06, ENAMEL);
            site.block(builder, [ahead, side * half, DECK + 3.6], 0.36, 0.36, 0.4, ENAMEL);
        }
    }
    // The wheel turns across the pier.
    const RADIUS: f64 = 17.0;
    let (at, hub) = (46.0, DECK + RADIUS + 3.0);
    let around = |i: usize, radius: f64| {
        let (sine, cosine) = elementary::sin_cos(i as f64 * PI / 12.0);
        (radius * cosine, hub + radius * sine)
    };
    for ahead in [-1.1, 1.1] {
        for side in [-1.0, 1.0] {
            site.bar(builder, [at + 3.4 * ahead, side * 7.0, DECK], [at + 1.5 * ahead, 0.0, hub], 0.32, ENAMEL);
        }
        for i in 0..24 {
            let (a, b) = (around(i, RADIUS), around(i + 1, RADIUS));
            site.bar(builder, [at + ahead, a.0, a.1], [at + ahead, b.0, b.1], 0.16, ENAMEL);
            let (c, d) = (around(i, 0.82 * RADIUS), around(i + 1, 0.82 * RADIUS));
            site.bar(builder, [at + ahead, c.0, c.1], [at + ahead, d.0, d.1], 0.09, ENAMEL);
            site.bar(builder, [at + ahead, c.0, c.1], [at + ahead, b.0, b.1], 0.06, ENAMEL);
            if i % 2 == 0 {
                site.bar(builder, [at + 0.6 * ahead, 0.0, hub], [at + ahead, a.0, a.1], 0.07, ENAMEL);
            }
        }
    }
    site.turned(0).bar(builder, [at - 2.0, 0.0, hub], [at + 2.0, 0.0, hub], 0.8, Finish::new(Material::Steel, [0.55, 0.07, 0.05]));
    const COLOURS: [[f64; 3]; 4] = [[0.62, 0.08, 0.05], [0.72, 0.50, 0.06], [0.06, 0.24, 0.46], [0.08, 0.38, 0.24]];
    for i in 0..12 {
        let (left, up) = around(2 * i, RADIUS);
        site.bar(builder, [at - 1.1, left, up], [at + 1.1, left, up], 0.08, DARK);
        let paint = Finish::new(Material::Plain, COLOURS[i % 4]);
        site.slab(builder, [at, left, up - 2.3], 1.7, 1.9, 0.9, paint);
        site.slab(builder, [at, left, up - 0.35], 1.9, 2.1, 0.2, paint);
        for (ahead, side) in [(0.75, 0.85), (0.75, -0.85), (-0.75, 0.85), (-0.75, -0.85)] {
            site.bar(builder, [at + ahead, left + side, up - 1.4], [at + ahead, left + side, up - 0.35], 0.05, ENAMEL);
        }
    }
    // The pavilion at the end, with a dome between two small ones.
    let house = Body::new(site.moved(80.0, 0.0, DECK).turned(2), 10.0, 18.0, 5.0, 0.0);
    house.walls(5.0, WHITE, builder);
    house.flat_roof(5.2, SLATE, builder);
    house.ledge(4.8, 0.4, 0.5, WHITE, builder);
    let grid = Grid { sill: 0.7, storey: 4.0, floors: 1, gap: 1.9, half: 0.66, high: 3.2, frame: COPPER };
    for wall in [FRONT, RIGHT, BACK, LEFT] {
        house.windows(wall, &grid, builder);
    }
    house.site.round(builder, [-9.0, 0.0], 20, &[(5.2, 6.4, WHITE), (7.6, 6.4, COPPER), (7.9, 6.9, COPPER), (10.6, 6.0, COPPER), (13.0, 3.8, COPPER), (14.2, 1.2, WHITE), (16.0, 1.2, COPPER), (18.4, 0.05, GOLD)]);
    for side in [-1.0, 1.0] {
        house.site.round(builder, [-1.4, side * 8.4], 12, &[(0.0, 1.9, WHITE), (6.4, 1.9, COPPER), (6.7, 2.2, COPPER), (8.4, 1.6, COPPER), (10.6, 0.05, GOLD)]);
    }
}

/// Of the old town, over the road, between two feet on the ground behind the walls: how far each is from the middle, and
/// how high the ground is there. `clear` is how high the road's room is above the middle.
pub(super) fn gate(site: &Site, feet: [(f64, f64); 2], clear: f64, builder: &mut Builder) {
    const DEEP: f64 = 4.4;
    const WIDE: f64 = 3.4;
    let [(left, one), (right, two)] = feet;
    let top = clear + 5.6;
    for (side, foot, ground) in [(1.0, left, one), (-1.0, right, two)] {
        // `foot` is where it begins, seen from the road.
        let middle = side * (foot + 0.5 * WIDE);
        site.block(builder, [0.0, middle, ground - 1.5], DEEP, WIDE, top + 3.6 - ground + 1.5, RUBBLE.times(1.04));
        site.block(builder, [0.0, middle, ground - 1.5], DEEP + 0.5, WIDE, 2.7, RUBBLE.times(0.8));
        site.slab(builder, [0.0, middle, top + 3.6], DEEP + 0.7, WIDE + 0.7, 0.5, RUBBLE.times(1.15));
        let tower = Body::new(site.moved(0.5 * DEEP, middle, 0.0), 0.5 * WIDE, DEEP, top + 4.1, 0.0);
        tower.hipped_roof(5.2, 0.6, TILES, WOOD, builder);
        for wall in [FRONT, BACK] {
            for up in [ground + 3.4, ground + 6.8, top + 0.9] {
                tower.sheet(wall, [-0.2, up, 0.2, up + 1.3], 0.03, DARK, builder);
            }
        }
        // Where the arch begins, behind the wall's face.
        for ahead in [-1.0, 1.0] {
            let place = |across: f64, up: f64| site.at(ahead * 0.5 * (DEEP - 1.0), side * across, up);
            let corners = [place(foot, clear - 2.2), place(foot, clear), place(foot - 1.1, clear)];
            if side * ahead > 0.0 { builder.face(&corners, RUBBLE) } else { builder.face(&[corners[0], corners[2], corners[1]], RUBBLE) }
        }
        let slope = [site.at(-1.7, side * foot, clear - 2.2), site.at(1.7, side * foot, clear - 2.2), site.at(1.7, side * (foot - 1.1), clear), site.at(-1.7, side * (foot - 1.1), clear)];
        let [a, b, c, d] = slope;
        if side > 0.0 { builder.face(&[a, b, c, d], RUBBLE.seeing(0.6)) } else { builder.face(&[a, d, c, b], RUBBLE.seeing(0.6)) }
    }
    // A room over the road, with a small window for whoever keeps watch.
    let (wide, middle) = (left + right, 0.5 * (left - right));
    site.slab(builder, [0.0, middle, clear], DEEP - 1.0, wide, top - clear, RUBBLE);
    let room = Body::new(site.moved(0.5 * (DEEP - 1.0), middle, 0.0), 0.5 * wide, DEEP - 1.0, top, 0.0);
    let count = (wide / 2.0).round().max(3.0);
    for wall in [FRONT, BACK] {
        for i in 0..count as usize {
            let across = (i as f64 + 0.5 - 0.5 * count) * wide / count;
            if i % 2 == 0 {
                room.window(wall, [across, clear + 1.6], [0.42, 1.6], PALE, builder);
            }
            let ahead = if wall == FRONT { 0.0 } else { 1.0 - DEEP };
            room.site.block(builder, [ahead, across, top], 0.6, 1.1, 1.0, RUBBLE.times(1.08));
        }
        // The town's colours above the middle.
        room.sheet(wall, [-0.8, clear + 0.3, 0.8, clear + 1.4], 0.05, WHITE, builder);
        room.sheet(wall, [-0.8, clear + 0.3, 0.0, clear + 1.4], 0.07, Finish::new(Material::Plain, [0.50, 0.05, 0.035]), builder);
    }
}
