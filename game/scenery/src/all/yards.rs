//! What stands along a street in a row and is no house: a shipyard's halls, containers, tanks, beach huts, the wall of the
//! old town, and gardens with a fence.

use super::Part;
use super::build::Builder;
use super::facade::{FLOWERS, pick};
use super::glazing::{Behind, Glazing};
use super::harbour::BOXES;
use super::scans::{BRICK_DARK, BRICK_OLD, BRICK_WHITEWASHED, BRICK_YELLOW, CONCRETE_STAINED, CONTAINER, PLANKS_GREY, PLANKS_PAINTED, ROOF_METAL, RUST, STEEL_CORRUGATED, STEEL_PAINTED, STONE_DRESSED, STONE_RUBBLE, TILES_CLAY};
use super::site::{BACK, Body, FRONT, LEFT, PANE, RIGHT};
use super::taste::{Fence, Taste};
use math::{blend, vec3};
use tb_types::{Finish, Material};

const WHITE: Finish = Finish::new(Material::Plain, [0.74, 0.74, 0.71]).scanned(PLANKS_PAINTED);
const DARK: Finish = Finish::new(Material::Steel, [0.040, 0.043, 0.048]).scanned(STEEL_PAINTED);
const SLAB: Finish = Finish::new(Material::Concrete, [0.24, 0.235, 0.225]).scanned(CONCRETE_STAINED);
/// Of the old town's wall and the castle.
pub(super) const RUBBLE: Finish = Finish::new(Material::Concrete, [0.36, 0.315, 0.245]).scanned(STONE_RUBBLE);
const TILES: Finish = Finish::new(Material::Plain, [0.230, 0.078, 0.044]).scanned(TILES_CLAY);
const LAWN: Finish = Finish::new(Material::Grass, [0.075, 0.135, 0.035]);
const HEDGE: Finish = Finish::new(Material::Plain, [0.036, 0.082, 0.024]);

/// How high containers are, each on the one below it, and a hall's roof above its eaves.
pub(super) const BOX: f64 = 2.6;
pub(super) const TEETH: f64 = 3.2;

/// A hall whose roof goes up and down like a saw, with glass on the steep sides.
///
/// Photographs show walls of its own, faded and each hall's in another colour: `photo_walls` and `photo`.
pub(super) fn works(body: &Body, dice: &impl Fn(u64) -> f64, [walls, details, photo_walls, photo]: [&mut Builder; 4]) {
    const SHEETS: [[f64; 3]; 4] = [[0.10, 0.20, 0.29], [0.34, 0.37, 0.38], [0.13, 0.26, 0.21], [0.45, 0.43, 0.38]];
    /// The same as rain and sun have left them, and bricks of several kinds.
    const FADED: [[f64; 3]; 5] = [[0.200, 0.250, 0.285], [0.335, 0.350, 0.350], [0.215, 0.270, 0.230], [0.440, 0.410, 0.345], [0.245, 0.150, 0.120]];
    const BRICKS: [([f64; 3], u8); 4] = [([0.260, 0.135, 0.095], BRICK_OLD), ([0.330, 0.235, 0.145], BRICK_YELLOW), ([0.205, 0.130, 0.105], BRICK_DARK), ([0.420, 0.390, 0.330], BRICK_WHITEWASHED)];
    const PIPE: Finish = Finish::new(Material::Steel, [0.180, 0.190, 0.195]).scanned(STEEL_PAINTED);
    let (half, depth, high) = (body.half, body.depth, body.high);
    let is_brick = dice(11) < 0.45;
    let coat = if is_brick { Finish::new(Material::Concrete, [0.235, 0.090, 0.060]).scanned(BRICK_DARK) } else { Finish::new(Material::Steel, pick(&SHEETS, dice(12))).scanned(STEEL_CORRUGATED) }.times(0.9 + 0.2 * dice(10));
    let faded = if is_brick {
        let (colour, scan) = BRICKS[((dice(22) * BRICKS.len() as f64) as usize).min(BRICKS.len() - 1)];
        Finish::new(Material::Concrete, colour).scanned(scan)
    } else {
        Finish::new(Material::Steel, pick(&FADED, dice(22))).scanned(STEEL_CORRUGATED)
    }
    .times(0.85 + 0.3 * dice(23));
    let roof = Finish::new(Material::Steel, [0.17, 0.175, 0.18]).scanned(ROOF_METAL);
    walls.as_part(Part::PLAIN, |walls| body.walls(high, coat, walls));
    body.walls(high, faded, photo_walls);
    let teeth = (2.0 * half / 7.0).round().max(2.0);
    for i in 0..teeth as usize {
        let (left, right) = ((2.0 * i as f64 / teeth - 1.0) * half, (2.0 * (i as f64 + 1.0) / teeth - 1.0) * half);
        let top = high + TEETH;
        let ends = |coat: Finish, walls: &mut Builder| {
            walls.face(&[body.at(left, high, 0.0), body.at(right, high, 0.0), body.at(left, top, 0.0)], coat);
            walls.face(&[body.at(right, high, depth), body.at(left, high, depth), body.at(left, top, depth)], coat);
        };
        walls.as_part(Part::PLAIN, |walls| ends(coat, walls));
        ends(faded, photo_walls);
        walls.face(&[body.at(left, high, depth), body.at(left, high, 0.0), body.at(left, top, 0.0), body.at(left, top, depth)], PANE);
        walls.face(&[body.at(right, high, 0.0), body.at(right, high, depth), body.at(left, top, depth), body.at(left, top, 0.0)], roof);
        // Its edge.
        details.bar(body.at(left, top, -0.06), body.at(right, high, -0.06), 0.11, WHITE.times(0.7));
    }
    // Between piers, gates or windows of many panes.
    let bays = (2.0 * half / 6.5).round().max(2.0) as usize;
    let gap = 2.0 * half / bays as f64;
    let gate = (dice(21) * bays as f64) as usize;
    let paint = Finish::new(Material::Steel, pick(&[[0.50, 0.30, 0.04], [0.12, 0.25, 0.38], [0.36, 0.07, 0.045], [0.20, 0.23, 0.24]], dice(20))).scanned(STEEL_PAINTED);
    for wall in [FRONT, BACK] {
        let place = |across: f64, up: f64, out: f64| body.on(wall, across, up, out);
        for i in 0..bays + 1 {
            let across = ((i as f64 / bays as f64) * 2.0 - 1.0) * (half - 0.3);
            details.as_part(Part::PLAIN, |details| body.sheet(wall, [across - 0.3, -body.down, across + 0.3, high], 0.12, coat.times(0.7), details));
            body.sheet(wall, [across - 0.3, -body.down, across + 0.3, high], 0.12, faded.times(0.8), photo);
            if wall == FRONT && i < bays {
                // Rain comes down in the valleys of the roof.
                photo.bar(place(across + 0.42, 0.1, 0.14), place(across + 0.42, high, 0.14), 0.06, PIPE);
            }
        }
        for i in 0..bays {
            let across = (i as f64 + 0.5 - 0.5 * bays as f64) * gap;
            let is_gate = i == gate || (bays > 4 && i == (gate + 3) % bays);
            if !is_gate {
                // It stands on concrete, which is wet from below.
                body.sheet(wall, [across - 0.5 * gap + 0.3, -body.down, across + 0.5 * gap - 0.3, 0.75], 0.05, SLAB.times(0.8), photo);
            }
            if is_gate {
                let wide = 0.5 * gap - 0.7;
                details.on_wall((Part::WINDOWS, "gate"), &place, [across, 0.0], [2.0 * wide, 5.0, 0.09], Some(paint.colour), |details| {
                    body.sheet(wall, [across - wide, 0.0, across + wide, 5.0], 0.06, paint, details);
                    for line in 1..6 {
                        let up = 0.85 * line as f64;
                        body.sheet(wall, [across - wide, up, across + wide, up + 0.06], 0.08, paint.times(0.5), details);
                    }
                    // A door for people in the gate.
                    body.sheet(wall, [across - 0.5, 0.0, across + 0.5, 2.1], 0.09, DARK, details);
                });
            } else {
                // The kits' windows are too small for these, so they are no `Part`: photographs get `Glazing`.
                let wide = 0.5 * gap - 0.9;
                body.sheet(wall, [across - wide, 1.6, across + wide, high - 0.9], 0.05, PANE, details);
                for line in 0..5 {
                    let at = across - wide + 2.0 * wide * line as f64 / 4.0;
                    body.sheet(wall, [at - 0.05, 1.6, at + 0.05, high - 0.9], 0.07, DARK, details);
                }
                for line in 0..4 {
                    let up = blend(1.6, high - 0.9, line as f64 / 3.0);
                    body.sheet(wall, [across - wide, up - 0.05, across + wide, up + 0.05], 0.07, DARK, details);
                }
                if wall == FRONT {
                    for row in 0..3 {
                        let up = [row, row + 1].map(|row| blend(1.6, high - 0.9, row as f64 / 3.0));
                        Glazing { wall, across: [across - wide, across + wide], up, step: 0.5 * wide, frame: DARK, behind: Behind::Works, number: (i * 3 + row) as u64 }.build(body, dice, photo);
                    }
                }
            }
        }
    }
    for (wall, free) in [(LEFT, body.free[0]), (RIGHT, body.free[1])] {
        if free < high - 2.0 {
            let half = body.half_of(wall);
            let place = |across: f64, up: f64, out: f64| body.on(wall, across, up, out);
            details.on_wall((Part::WINDOWS, "window"), &place, [0.0, high - 2.3], [2.0 * half - 2.0, 1.5, 0.05], None, |details| body.sheet(wall, [-half + 1.0, high - 2.3, half - 1.0, high - 0.8], 0.05, PANE, details));
        }
    }
    if dice(63) < 0.4 {
        // Pipes for the air, on the roof.
        for i in 0..3 {
            let middle = [-0.3 * depth, (i as f64 - 1.0) * 0.5 * half];
            body.site.round(walls, middle, 8, &[(high, 0.45, SLAB), (high + 4.6, 0.45, SLAB), (high + 4.7, 0.75, SLAB), (high + 5.2, 0.05, SLAB)]);
        }
    }
}

/// Along the street, in rows behind each other, some higher than others.
pub(super) fn containers(body: &Body, floors: usize, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    body.walls(0.06, SLAB, walls);
    body.flat_roof(0.06, SLAB, walls);
    let rows = ((body.depth - 0.6) / 2.6).floor().max(1.0) as usize;
    for row in 0..rows {
        let back = 1.6 + 2.6 * row as f64;
        // The ones behind are higher, so that one sees them.
        let least = if row == 0 { 1 } else { 2 };
        let count = (least + (dice(100 + row as u64) * floors as f64) as usize).min(floors);
        for level in 0..count {
            let pick = |use_of: u64| dice(110 + use_of + (row * 8 + level) as u64);
            let colour = BOXES[((pick(0) * BOXES.len() as f64) as usize).min(BOXES.len() - 1)];
            let finish = Finish::new(Material::Steel, colour).scanned(CONTAINER).times(0.8 + 0.4 * pick(60));
            let (across, up) = (0.35 * (pick(120) - 0.5), 0.08 + BOX * level as f64);
            let site = body.site.moved(-back, across, up);
            walls.as_part(Part::CONTAINERS, |walls| site.block(walls, [0.0; 3], 2.44, 12.15, BOX - 0.04, finish));
            details.note((Part::CONTAINERS, "container"), site.at(1.22, 0.0, 0.0), site.ahead, [12.15, BOX - 0.04, 2.44], Some(finish.colour));
            // Ribs, the frame, and a sign at one end.
            let front = Body::new(site.moved(1.22, 0.0, 0.0), 6.07, 2.44, BOX, 0.0);
            for i in 0..10 {
                let at = -5.4 + 1.2 * i as f64;
                front.sheet(FRONT, [at - 0.16, 0.2, at + 0.16, BOX - 0.25], 0.015, finish.times(0.72), details);
            }
            if pick(180) < 0.6 {
                let at = if pick(240) < 0.5 { -3.6 } else { 3.6 };
                front.sheet(FRONT, [at - 1.5, 0.85, at + 1.5, 1.75], 0.03, WHITE.times(0.8), details);
                front.sheet(FRONT, [at - 1.2, 1.1, at + 1.2, 1.5], 0.04, finish.times(0.8), details);
            }
            for end in [LEFT, RIGHT] {
                for i in [-0.5, 0.5] {
                    front.sheet(end, [i * 1.1 - 0.5, 0.15, i * 1.1 + 0.5, BOX - 0.2], 0.02, finish.times(0.6), details);
                }
            }
        }
    }
}

/// One large tank, or four slim ones, in a basin.
pub(super) fn tanks(body: &Body, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    const COATS: [[f64; 3]; 4] = [[0.66, 0.66, 0.63], [0.52, 0.54, 0.54], [0.60, 0.56, 0.44], [0.36, 0.44, 0.46]];
    let coat = Finish::new(Material::Steel, pick(&COATS, dice(12))).scanned(STEEL_PAINTED);
    let rust = Finish::new(Material::Steel, [0.27, 0.105, 0.045]).scanned(RUST);
    body.walls(1.1, SLAB, walls);
    body.flat_roof(1.1, SLAB.times(0.7), walls);
    let (half, long) = (body.half - 0.7, 0.5 * body.depth - 0.7);
    let site = body.site.moved(-0.5 * body.depth, 0.0, 0.0);
    let mut tank = |middle: [f64; 2], radius: f64, high: f64| {
        let band = if dice(64) < 0.4 { rust } else { coat.times(0.6) };
        site.round(walls, middle, 28, &[(0.9, radius, coat), (0.72 * high, radius, band), (0.80 * high, radius, coat), (high, radius, coat.times(0.7)), (high + 0.12 * radius, 0.1, coat)]);
        // A ladder in front, and the rail on top.
        let front = [middle[0] + radius + 0.12, middle[1] + 0.3 * radius];
        for side in [-0.25, 0.25] {
            site.bar(details, [front[0] - 0.08 * radius, front[1] + side, 1.0], [front[0] - 0.08 * radius, front[1] + side, high + 0.9], 0.035, DARK);
        }
        for i in 0..20 {
            let [a, b] = [i, i + 1].map(|i| elementary::sin_cos(i as f64 * std::f64::consts::PI / 10.0));
            let [a, b] = [a, b].map(|(sine, cosine)| [middle[0] + (radius - 0.05) * cosine, middle[1] + (radius - 0.05) * sine, high + 1.0]);
            site.bar(details, a, b, 0.03, DARK);
            site.bar(details, [a[0], a[1], high], a, 0.03, DARK);
        }
    };
    if dice(14) < 0.55 {
        tank([0.0, 0.0], half.min(long), body.high);
    } else {
        let radius = 0.5 * half.min(long) - 0.15;
        for (ahead, left) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
            tank([ahead * (long - radius), left * (half - radius)], radius, body.high * (1.15 + 0.12 * ahead * left));
        }
    }
}

/// Small ones side by side, in bright colours.
pub(super) fn huts(body: &Body, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    const COATS: [[f64; 3]; 6] = [[0.16, 0.40, 0.56], [0.70, 0.20, 0.15], [0.76, 0.58, 0.16], [0.20, 0.50, 0.38], [0.76, 0.42, 0.40], [0.72, 0.72, 0.68]];
    let count = (2.0 * body.half / 2.7).floor().max(1.0);
    let wood = Finish::new(Material::Plain, [0.30, 0.22, 0.145]).scanned(PLANKS_GREY);
    body.walls(0.3, wood, walls);
    body.flat_roof(0.3, wood, walls);
    walls.note((Part::HUTS, "deck"), body.site.foot, body.site.ahead, [2.0 * body.half, 0.3, body.depth], Some(wood.colour));
    let mut last = COATS.len();
    for i in 0..count as usize {
        let mut number = ((dice(70 + i as u64) * COATS.len() as f64) as usize).min(COATS.len() - 1);
        if number == last {
            number = (number + 1) % COATS.len();
        }
        last = number;
        let coat = Finish::new(Material::Plain, COATS[number]).scanned(PLANKS_PAINTED);
        let across = (i as f64 + 0.5 - 0.5 * count) * 2.7;
        let (half, high, top) = (1.1, 2.3, 3.2);
        let hut = Body::new(body.site.moved(-1.4, across, 0.3), half, (body.depth - 2.0).min(2.8), high, 0.0);
        hut.walls(high, coat, walls);
        walls.note((Part::HUTS, "hut"), hut.site.foot, hut.site.ahead, [2.0 * half, top, hut.depth], Some(coat.colour));
        walls.face(&[hut.at(-half, high, 0.0), hut.at(half, high, 0.0), hut.at(0.0, top, 0.0)], coat);
        walls.face(&[hut.at(half, high, hut.depth), hut.at(-half, high, hut.depth), hut.at(0.0, top, hut.depth)], coat);
        let (near, far, low) = (-0.45, hut.depth + 0.15, high - 0.16);
        let roof = WHITE.times(0.92);
        walls.face(&[hut.at(half + 0.2, low, near), hut.at(half + 0.2, low, far), hut.at(0.0, top + 0.03, far), hut.at(0.0, top + 0.03, near)], roof);
        walls.face(&[hut.at(-half - 0.2, low, far), hut.at(-half - 0.2, low, near), hut.at(0.0, top + 0.03, near), hut.at(0.0, top + 0.03, far)], roof);
        for wall in [FRONT, BACK] {
            for stripe in 0..4 {
                let at = -0.96 + 0.56 * stripe as f64;
                hut.sheet(wall, [at, 0.0, at + 0.24, high], 0.015, WHITE, details);
            }
        }
        hut.sheet(FRONT, [-0.42, 0.0, 0.42, 1.95], 0.035, WHITE.times(0.95), details);
        hut.sheet(FRONT, [-0.34, 0.05, 0.34, 1.88], 0.05, coat.times(0.75), details);
    }
}

/// The wall of the old town, with battlements, and here and there half of a round tower.
pub(super) fn rampart(body: &Body, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    // Where the track's wall steps back, so does the next piece. This much still meets it.
    let thick = (body.depth - 1.5).max(1.8);
    let (half, high) = (body.half, body.high);
    // It stands in the front part of its plot.
    let wall = Body { site: body.site.moved(-1.0, 0.0, 0.0), half, depth: thick, high, down: body.down, free: body.free };
    let foot = 1.6;
    wall.walls(high, RUBBLE, walls);
    wall.flat_roof(high, SLAB, walls);
    // Wider at its foot.
    let low = -body.down;
    walls.face(&[wall.on(FRONT, -half, low, 0.6), wall.on(FRONT, half, low, 0.6), wall.on(FRONT, half, foot, 0.0), wall.on(FRONT, -half, foot, 0.0)], RUBBLE.times(0.8).seeing(0.75));
    let [a, b, c] = [(low, 0.6), (low, 0.0), (foot, 0.0)].map(|(up, out)| move |across: f64| (across, up, out));
    let on = |(across, up, out): (f64, f64, f64)| wall.on(FRONT, across, up, out);
    walls.face(&[on(a(half)), on(b(half)), on(c(half))], RUBBLE.times(0.8).seeing(0.75));
    walls.face(&[on(b(-half)), on(a(-half)), on(c(-half))], RUBBLE.times(0.8).seeing(0.75));
    // What the battlements stand on.
    wall.site.slab(walls, [0.15, 0.0, high - 0.35], 0.4, 2.0 * half, 0.75, RUBBLE.times(1.1));
    let count = (2.0 * half / 2.2).round().max(2.0);
    for i in 0..count as usize {
        let across = (i as f64 + 0.5 - 0.5 * count) * 2.0 * half / count;
        wall.site.block(walls, [0.05, across, high + 0.4], 0.6, 1.25, 1.0, RUBBLE.times(1.05));
        wall.sheet(FRONT, [across - 0.09, 2.6, across + 0.09, 3.9], 0.02, DARK, details);
    }
    // Single stones that are darker or brighter.
    for i in 0..22 {
        let across = (2.0 * dice(200 + i) - 1.0) * (half - 0.6);
        let up = blend(foot, high - 0.9, dice(230 + i));
        let (wide, tall) = (0.25 + 0.3 * dice(260 + i), 0.16 + 0.12 * dice(290 + i));
        wall.sheet(FRONT, [across - wide, up, across + wide, up + tall], 0.012, RUBBLE.times(blend(0.68, 1.25, dice(320 + i))), details);
    }
    if dice(65) < 0.35 {
        let middle = [-2.6, 0.0];
        let top = high + 3.4;
        body.site.round(walls, middle, 16, &[(low, 3.3, RUBBLE.times(0.7)), (1.6, 2.7, RUBBLE), (top - 0.8, 2.7, RUBBLE.times(1.1)), (top - 0.3, 3.1, RUBBLE.times(1.1)), (top + 0.5, 3.1, SLAB), (top + 0.51, 0.0, SLAB)]);
        if dice(66) < 0.6 {
            body.site.round(walls, middle, 16, &[(top + 0.4, 3.35, TILES), (top + 5.6, 0.05, TILES)]);
        } else {
            crown(&body.site.moved(middle[0], middle[1], top + 0.5), 2.8, 9, walls);
        }
        for up in [3.4, 6.6] {
            body.site.block(details, [middle[0] + 2.6, 0.0, up], 0.24, 0.24, 1.4, DARK);
        }
    }
}

/// Battlements round a tower.
pub(super) fn crown(site: &super::site::Site, radius: f64, count: usize, builder: &mut Builder) {
    for i in 0..count {
        let (sine, cosine) = elementary::sin_cos(i as f64 * 2.0 * std::f64::consts::PI / count as f64);
        let wide = 0.3 * 2.0 * std::f64::consts::PI * radius / count as f64;
        let tangent = vec3(site.left.x * cosine - site.ahead.x * sine, site.left.y * cosine - site.ahead.y * sine, 0.0);
        let out = vec3(site.ahead.x * cosine + site.left.x * sine, site.ahead.y * cosine + site.left.y * sine, 0.0);
        builder.block(site.at(radius * cosine, radius * sine, 0.0), out * (0.3 * site.size), tangent * (wide * site.size), 1.1 * site.size, RUBBLE.times(1.05));
    }
}

/// A lawn behind a fence, with beds of flowers. Its trees are from `town::park_trees`.
pub(super) fn garden(body: &Body, taste: &Taste, dice: &impl Fn(u64) -> f64, walls: &mut Builder, details: &mut Builder) {
    let (half, depth, out) = (body.half, body.depth, body.site.ahead);
    let stone = Finish::new(Material::Concrete, [0.42, 0.40, 0.36]).scanned(STONE_DRESSED);
    body.walls(0.12, stone, walls);
    body.flat_roof(0.12, LAWN.times(0.9 + 0.2 * dice(10)), details);
    match taste.fence {
        Fence::Iron => {
            // On a low wall, between posts of stone.
            walls.as_part(Part::HEDGES, |walls| {
                body.site.block(walls, [-0.25, 0.0, -body.down], 0.4, 2.0 * half, body.down + 0.65, stone);
                walls.note((Part::HEDGES, "iron fence"), body.at(0.0, 0.0, 0.05), out, [2.0 * half, 2.0, 0.4], None);
                let posts = (half / 2.2).round().max(1.0);
                for i in 0..posts as usize {
                    let across = (i as f64 + 0.5 - 0.5 * posts) * 2.0 * half / posts;
                    body.site.block(walls, [-0.25, across, 0.6], 0.55, 0.55, 1.7, stone.times(1.05));
                    body.site.block(walls, [-0.25, across, 2.3], 0.72, 0.72, 0.16, stone.times(1.2));
                    walls.note((Part::HEDGES, "stone post"), body.at(across, 0.0, -0.11), out, [0.72, 2.46, 0.72], None);
                }
            });
            details.as_part(Part::HEDGES, |details| body.site.railing(details, [-0.25, -half, 0.65], [-0.25, half, 0.65], 1.35, 0.17, DARK));
            // A path along the middle, and beds beside it.
            if depth > 14.0 {
                let gravel = Finish::new(Material::Gravel, [0.36, 0.32, 0.25]);
                let place = |across: f64, back: f64| body.at(across, 0.14, back);
                details.face(&[place(-half, 0.42 * depth + 1.4), place(half, 0.42 * depth + 1.4), place(half, 0.42 * depth + 4.0), place(-half, 0.42 * depth + 4.0)], gravel);
                for (number, back) in [(0, 0.42 * depth), (1, 0.42 * depth + 5.4)] {
                    let finish = Finish::new(Material::Plain, pick(&FLOWERS, dice(80 + number)));
                    details.as_part(Part::HEDGES, |details| {
                        body.site.block(details, [-back, 0.0, 0.1], 1.5, 1.3 * half, 0.22, HEDGE);
                        body.site.block(details, [-back, 0.0, 0.3], 0.9, 1.2 * half, 0.14, finish);
                        details.note((Part::HEDGES, "flower bed"), body.at(0.0, 0.1, back - 0.75), out, [1.3 * half, 0.34, 1.5], Some(finish.colour));
                    });
                }
            }
        }
        Fence::Hedge => {
            let high = 1.05 + 0.3 * dice(67);
            walls.as_part(Part::HEDGES, |walls| {
                body.site.block(walls, [-0.6, 0.0, -body.down], 0.9, 2.0 * half - 1.6, body.down + high, HEDGE.times(0.85 + 0.3 * dice(68)));
                walls.note((Part::HEDGES, "hedge"), body.at(0.0, 0.0, 0.15), out, [2.0 * half - 1.6, high, 0.9], None);
                for side in [-1.0, 1.0] {
                    body.site.block(walls, [-0.6, side * (half - 0.4), -body.down], 0.6, 0.6, body.down + 1.6, WHITE);
                    walls.note((Part::HEDGES, "white post"), body.at(side * (half - 0.4), 0.0, 0.3), out, [0.6, 1.6, 0.6], None);
                }
            });
            details.as_part(Part::HEDGES, |details| bushes(body, dice, details));
        }
        Fence::Wood => {
            const STEP: f64 = 0.24;
            let count = (2.0 * half / STEP) as usize;
            details.as_part(Part::HEDGES, |details| {
                for i in 0..count {
                    let across = (i as f64 + 0.5) * STEP - half;
                    body.site.block(details, [-0.12, across, 0.12], 0.03, 0.14, 0.95, WHITE);
                }
                for up in [0.35, 0.8] {
                    body.site.block(details, [-0.16, 0.0, up], 0.05, 2.0 * half, 0.09, WHITE.times(0.8));
                }
                details.note((Part::HEDGES, "wooden fence"), body.at(0.0, 0.12, 0.1), out, [2.0 * half, 0.95, 0.08], None);
                bushes(body, dice, details);
            });
        }
    }
}

/// Round ones and flowers, behind a low fence.
fn bushes(body: &Body, dice: &impl Fn(u64) -> f64, details: &mut Builder) {
    let room = body.depth - 2.6;
    if room <= 0.0 {
        return;
    }
    for i in 0..5 {
        let middle = [-1.8 - room * dice(90 + i), (2.0 * dice(95 + i) - 1.0) * (body.half - 1.0)];
        let size = 0.45 + 0.45 * dice(130 + i);
        let finish = if dice(135 + i) < 0.45 { Finish::new(Material::Plain, pick(&FLOWERS, dice(140 + i))).times(0.8) } else { HEDGE.times(1.2) };
        details.note((Part::HEDGES, "bush"), body.site.at(middle[0] + size, middle[1], 0.12), body.site.ahead, [2.0 * size, 1.4 * size, 2.0 * size], Some(finish.colour));
        body.site.round(details, middle, 8, &[(0.05, 0.8 * size, HEDGE), (0.5 * size, size, finish), (1.1 * size, 0.75 * size, finish), (1.4 * size, 0.05, finish)]);
    }
}
