//! What stands beside the track: walls, the gantry over the start line, boards before corners, and grandstands.

use super::super::line::{Frame, SIGNS};
use super::super::{Piece, Track};
use super::Stand;
use super::build::{Builder, chance};
use super::ground::{START_LINE, Stations, on_ground};
use super::speed::Pace;
use math::{UP, Vec3, vec3};
use tb_types::{Finish, Material};

const CONCRETE: Finish = Finish::new(Material::Concrete, [0.40, 0.41, 0.42]);
const BAND: Finish = Finish::new(Material::Concrete, [0.030, 0.135, 0.32]);
const WHITE: Finish = Finish::new(Material::Steel, [0.80, 0.80, 0.78]);
/// Of the boxes on the asphalt.
const LINE: Finish = Finish::new(Material::Line, [0.80, 0.80, 0.78]);
const DARK: Finish = Finish::new(Material::Steel, [0.025, 0.028, 0.033]);
const STEEL: Finish = Finish::new(Material::Steel, [0.16, 0.17, 0.18]);
const ORANGE: Finish = Finish::new(Material::Steel, [0.80, 0.16, 0.012]);
/// What people wear, among empty seats.
const CROWD: [Finish; 9] = [
    cloth([0.62, 0.60, 0.56]),
    cloth([0.05, 0.07, 0.12]),
    cloth([0.50, 0.045, 0.035]),
    cloth([0.035, 0.12, 0.40]),
    cloth([0.70, 0.42, 0.04]),
    cloth([0.10, 0.11, 0.12]),
    cloth([0.30, 0.33, 0.36]),
    cloth([0.62, 0.60, 0.56]),
    cloth([0.04, 0.24, 0.16]),
];

const fn cloth(colour: [f64; 3]) -> Finish {
    Finish::new(Material::Plain, colour)
}

/// How thick a wall looks from above. What stops a car is thicker, on the far side.
const TOP: f64 = 0.45;
/// Things go this far into the ground, since it isn't level, in m.
const FOOT: f64 = 0.4;

pub(super) fn walls(track: &Track, stations: &Stations, from: usize, to: usize, builder: &mut Builder) {
    let line = &track.lay.line;
    for i in from..to {
        let ends = (stations.distance(i), stations.distance(i + 1));
        let middle = 0.5 * (ends.0 + ends.1);
        let (segment, _) = line.split(middle);
        for side in 0..2 {
            let Some(wall) = track.walls.at(segment, middle, side, line.length) else { continue };
            let sign = SIGNS[side];
            // From the wall's start in the middle, so that both ends are on the same wall.
            let past = wall.range.past(middle, line.length);
            let corner = |station: usize, distance: f64, further: f64, share: f64| {
                let past = (past + distance - middle).max(0.0).min(wall.range.reach);
                let ground = on_ground(track, stations.frame(station), sign * wall.offset_at(past).0).0;
                let outer = on_ground(track, stations.frame(station), sign * (wall.offset_at(past).0 + further)).0;
                vec3(outer.x, outer.y, ground.z + if share < 0.0 { -FOOT } else { wall.height_at(past) * share })
            };
            let shade = 1.0 + 0.10 * (chance((middle / 6.0) as i64, side as i64, 7) - 0.5);
            let mut face = |a: (f64, f64), b: (f64, f64), finish: Finish| {
                let low = (corner(i, ends.0, a.0, a.1), corner(i + 1, ends.1, a.0, a.1));
                let high = (corner(i, ends.0, b.0, b.1), corner(i + 1, ends.1, b.0, b.1));
                if side == 0 {
                    builder.face(&[low.0, low.1, high.1, high.0], finish);
                } else {
                    builder.face(&[low.1, low.0, high.0, high.1], finish);
                }
            };
            face((0.0, -1.0), (0.0, 0.70), CONCRETE.times(shade));
            face((0.0, 0.70), (0.0, 1.0), BAND);
            face((0.0, 1.0), (TOP, 1.0), CONCRETE.times(shade));
            face((TOP, 1.0), (TOP, -1.0), CONCRETE.times(shade));
            // The end faces of a wall that doesn't go on.
            for (station, distance, is_end) in [(i, ends.0, false), (i + 1, ends.1, true)] {
                let past = past + distance - middle;
                let is_open = if is_end {
                    wall.after.is_none() && past > wall.range.reach - 0.03
                } else {
                    wall.before.is_none() && past < 0.03
                };
                if is_open && !wall.range.is_whole(line.length) {
                    let around = [(0.0, -1.0), (TOP, -1.0), (TOP, 1.0), (0.0, 1.0)];
                    let mut corners = around.map(|(further, share)| corner(station, distance, further, share));
                    if (side == 0) != is_end {
                        corners.reverse();
                    }
                    builder.face(&corners, ORANGE);
                }
            }
        }
    }
}

/// Three unit vectors to build along the track: ahead, to the left, and up.
fn axes(at: &Frame) -> (Vec3, Vec3) {
    (vec3(at.ahead_x, at.ahead_y, 0.0), at.left())
}

/// How far from the centreline there is room for a post: outside the asphalt and its kerb, and inside the wall.
fn post_offset(track: &Track, at: &Frame, side: usize, wanted: f64) -> f64 {
    let line = &track.lay.line;
    let distance = at.segment as f64 * line.step + at.past;
    let kerb = match track.lay.kerb(at.segment, distance, side) {
        Some(kerb) => kerb.width,
        None => 0.0,
    };
    let edge = line.pieces[at.segment].width[side].value(at.past) + kerb;
    let wall = match track.walls.at(at.segment, distance, side, line.length) {
        Some(wall) => wall.offset_at(wall.range.past(distance, line.length)).0,
        None => f64::INFINITY,
    };
    (edge + wanted).min(wall - 0.9).max(edge + 0.3)
}

/// The gantry over the start line, and the boxes where a race would start.
pub(super) fn start(track: &Track, pieces: &mut Vec<Piece>) {
    let line = &track.lay.line;
    let mut builder = Builder::new();
    let at = line.frame_at(0.5 * START_LINE);
    let (ahead, left) = axes(&at);
    let feet = [0, 1].map(|side| on_ground(track, &at, SIGNS[side] * post_offset(track, &at, side, 1.8)).0);
    for foot in feet {
        builder.block(foot - UP * FOOT, ahead * 0.18, left * 0.18, 7.2 + FOOT, STEEL);
    }
    // The beam is a row of blocks, dark and light like a flag.
    let base = feet[0].z.max(feet[1].z) + 5.6;
    let across = feet[1] - feet[0];
    const PARTS: usize = 22;
    for row in 0..2 {
        for part in 0..PARTS {
            let middle = feet[0] + across * ((part as f64 + 0.5) / PARTS as f64);
            let bottom = vec3(middle.x, middle.y, base + 0.7 * row as f64);
            let half = across * (0.5 / PARTS as f64);
            let finish = if (part + row) % 2 == 0 { WHITE } else { DARK };
            builder.block(bottom, ahead * 0.25, vec3(-half.x, -half.y, 0.0), 0.7, finish);
        }
    }
    let under = [ahead * 0.25 + feet[0], ahead * 0.25 + feet[1], feet[1] - ahead * 0.25, feet[0] - ahead * 0.25];
    builder.face(&under.map(|point| vec3(point.x, point.y, base)), DARK);
    builder.finish(pieces);

    let mut builder = Builder::new();
    for number in 0..20 {
        let front = -6.0 - 8.0 * number as f64;
        if line.frame_at(front - 4.0).curvature.abs() > 0.001 || -front > 0.4 * line.length {
            break;
        }
        let side = number % 2;
        let width = line.pieces[line.split(front).0].width[side].value(0.0);
        let middle = SIGNS[side] * 0.5 * width;
        // The bar in front, and a short line back from each of its ends.
        for (low, high, back) in [(-1.25, 1.25, 0.14), (-1.25, -1.11, 1.3), (1.11, 1.25, 1.3)] {
            let start = if back > 1.0 { front - 0.14 } else { front };
            let corners = [(start - back, low), (start, low), (start, high), (start - back, high)].map(|(distance, aside)| {
                on_ground(track, &line.frame_at(distance), middle + aside).0 + UP * 0.012
            });
            builder.face(&corners, LINE);
        }
    }
    builder.finish_flat(pieces);
}

/// How far before a corner its boards are in m, with the digits on them.
const BOARDS: [(f64, &[usize]); 3] = [(150.0, &[1, 5, 0]), (100.0, &[1, 0, 0]), (50.0, &[5, 0])];

/// The place of a board and the ground below it. `side` is 0 on the left.
fn board_at(track: &Track, turn: f64, before: f64, side: usize) -> (Frame, Vec3) {
    let at = track.lay.line.frame_at(turn - before);
    let foot = on_ground(track, &at, SIGNS[side] * post_offset(track, &at, side, 3.0)).0;
    (at, foot)
}

/// The ground below each board, for the cameras that have to look past them.
pub(super) fn board_feet(track: &Track, pace: &Pace) -> Vec<Vec3> {
    let mut feet = Vec::new();
    for &(turn, inside) in &pace.corners {
        for (before, _) in BOARDS {
            feet.push(board_at(track, turn, before, 1 - inside).1);
        }
    }
    feet
}

/// Boards at 150, 100 and 50 m before the car turns into a corner that it brakes hard for, on the outside.
pub(super) fn boards(track: &Track, pace: &Pace, pieces: &mut Vec<Piece>) {
    for &(turn, inside) in &pace.corners {
        let mut builder = Builder::new();
        let side = 1 - inside;
        for (before, digits) in BOARDS {
            let (at, foot) = board_at(track, turn, before, side);
            let (ahead, left) = axes(&at);
            for aside in [-0.55, 0.55] {
                builder.block(foot + left * aside - UP * FOOT, ahead * 0.04, left * 0.05, 1.0 + FOOT, STEEL);
            }
            let bottom = foot + UP * 0.9;
            builder.block(bottom, ahead * 0.05, left * 0.95, 1.3, WHITE);
            builder.face(&[(1.0, 0.0), (-1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)].map(|(aside, up)| {
                bottom + left * (aside * 0.95) - ahead * 0.06 + UP * (up * 0.12)
            }), ORANGE);
            // Digits of 0.42 by 0.8 m, whose first is on the left.
            let first = 0.29 * (digits.len() - 1) as f64;
            for i in 0..digits.len() {
                let corner = bottom - ahead * 0.065 + UP * 0.30 + left * (first - 0.58 * i as f64);
                digit(digits[i], corner, left, &mut builder);
            }
        }
        builder.finish(pieces);
    }
}

/// From bars, as on a pocket calculator. `foot` is the middle of its lower end, and it is seen from behind `left`.
fn digit(value: usize, foot: Vec3, left: Vec3, builder: &mut Builder) {
    const WIDE: f64 = 0.21;
    const HIGH: f64 = 0.8;
    const BAR: f64 = 0.12;
    // Left, right, bottom and top.
    let bars: &[[f64; 4]] = match value {
        0 => &[
            [WIDE, WIDE - BAR, 0.0, HIGH],
            [BAR - WIDE, -WIDE, 0.0, HIGH],
            [WIDE - BAR, BAR - WIDE, 0.0, BAR],
            [WIDE - BAR, BAR - WIDE, HIGH - BAR, HIGH],
        ],
        1 => &[[0.5 * BAR, -0.5 * BAR, 0.0, HIGH]],
        _ => &[
            [WIDE, -WIDE, 0.0, BAR],
            [WIDE, -WIDE, 0.5 * (HIGH - BAR), 0.5 * (HIGH + BAR)],
            [WIDE, -WIDE, HIGH - BAR, HIGH],
            [BAR - WIDE, -WIDE, BAR, 0.5 * (HIGH - BAR)],
            [WIDE, WIDE - BAR, 0.5 * (HIGH + BAR), HIGH - BAR],
        ],
    };
    for &[a, b, low, high] in bars {
        let corners = [(a, low), (b, low), (b, high), (a, high)];
        builder.face(&corners.map(|(aside, up)| foot + left * aside + UP * up), DARK);
    }
}

/// Rows that meet are one stand, as when it goes on past the start line.
fn joined(track: &Track) -> Vec<Stand> {
    let whole = track.lay.line.length;
    let mut stands = track.scenery.stands.clone();
    let mut i = 0;
    while i < stands.len() {
        let stand = stands[i];
        let end = stand.range.from + stand.range.reach;
        let mut next = None;
        for (j, other) in stands.iter().enumerate() {
            let is_alike = (other.side, other.offset) == (stand.side, stand.offset)
                && (other.depth, other.height) == (stand.depth, stand.height);
            let gap = other.range.from - if end >= whole - 1.0 { end - whole } else { end };
            let is_near = gap > -0.01 && gap < 1.0 && stand.range.reach + gap + other.range.reach <= whole;
            if j != i && is_alike && is_near {
                next = Some((j, gap));
            }
        }
        match next {
            Some((j, gap)) => {
                stands[i].range.reach += gap + stands[j].range.reach;
                stands.remove(j);
                // Those before `i` may go on in it now.
                i = 0;
            }
            None => i += 1,
        }
    }
    stands
}

/// Steps with people on them, under a roof.
pub(super) fn stands(track: &Track, pieces: &mut Vec<Piece>) {
    /// Along the track, for one group of seats and for one mesh.
    const SEATS: f64 = 1.1;
    const PART: usize = 32;
    let line = &track.lay.line;
    for (number, stand) in joined(track).iter().enumerate() {
        let sign = SIGNS[stand.side];
        let count = (stand.range.reach / SEATS).ceil() as usize;
        let rows = ((stand.depth / 0.9).round() as usize).max(2).min(16);
        // The lowest row is above the wall in front.
        let front = 1.2f64.min(0.4 * stand.height);
        for first in (0..count).step_by(PART) {
            let mut builder = Builder::new();
            // `outward` is from the stand's front, and `up` from the ground there.
            let point = |i: usize, outward: f64, up: f64| {
                let at = line.frame_at(stand.range.from + stand.range.reach * i as f64 / count as f64);
                let foot = on_ground(track, &at, sign * stand.offset).0;
                let (_, left) = axes(&at);
                foot + left * (sign * outward) + UP * up
            };
            let mut strip = |from: usize, to: usize, a: (f64, f64), b: (f64, f64), finish: Finish| {
                let (low, high) = ((point(from, a.0, a.1), point(to, a.0, a.1)), (point(from, b.0, b.1), point(to, b.0, b.1)));
                // The face looks to the track or up on the way from `a` to `b`.
                if stand.side == 0 {
                    builder.face(&[low.0, low.1, high.1, high.0], finish);
                } else {
                    builder.face(&[low.1, low.0, high.0, high.1], finish);
                }
            };
            let end = (first + PART).min(count);
            let tread = stand.depth / rows as f64;
            let rise = (stand.height - front) / rows as f64;
            // How much of the sky a row sees from under the roof.
            let open = |row: usize| 0.75 - 0.40 * row as f64 / rows as f64;
            for i in first..end {
                for row in 0..rows {
                    let (out, up) = (row as f64 * tread, front + row as f64 * rise);
                    let pick = chance(i as i64, row as i64, 20 + number as u64);
                    let finish = CROWD[((pick * 1.25 * CROWD.len() as f64) as usize).min(CROWD.len() - 1)];
                    // Those who sit in this row, before the step to the next one.
                    let finish = finish.times(0.8 + 0.3 * chance(row as i64, i as i64, 40 + number as u64));
                    strip(i, i + 1, (out + 0.55 * tread, up), (out + 0.75 * tread, up + rise.max(0.75)), finish.seeing(open(row)));
                }
            }
            for i in (first..end).step_by(4) {
                let next = (i + 4).min(end);
                strip(i, next, (0.0, -FOOT), (0.0, front), BAND);
                for row in 0..rows {
                    let (out, up) = (row as f64 * tread, front + row as f64 * rise);
                    strip(i, next, (out, up), (out + tread, up), CONCRETE.seeing(0.8 * open(row)));
                    strip(i, next, (out + tread, up), (out + tread, up + rise), CONCRETE.seeing(0.6 * open(row)));
                }
                // The back, then the roof from above, its edge and from below.
                let top = stand.height + 3.4;
                strip(i, next, (stand.depth, top), (stand.depth, -FOOT), STEEL);
                strip(i, next, (0.12 * stand.depth, top + 0.9), (stand.depth + 0.4, top), WHITE);
                strip(i, next, (0.12 * stand.depth, top + 0.55), (0.12 * stand.depth, top + 0.9), BAND);
                strip(i, next, (stand.depth + 0.4, top - 0.3), (0.12 * stand.depth, top + 0.55), CONCRETE.seeing(0.6));
            }
            // Both ends are closed below the seats, and posts carry the roof.
            for (i, is_end) in [(first, false), (end, true)] {
                if (i == 0) || (i == count) {
                    let (top, inner) = (stand.height + 3.4, stand.depth - tread);
                    let below = [(0.0, -FOOT), (stand.depth, -FOOT), (stand.depth, stand.height), (inner, stand.height), (0.0, front)];
                    let above = [(inner, stand.height), (stand.depth, stand.height), (stand.depth, top), (inner, top)];
                    for outline in [&below[..], &above[..]] {
                        let mut corners: Vec<Vec3> = outline.iter().map(|&(out, up)| point(i, out, up)).collect();
                        if (stand.side == 0) != is_end {
                            corners.reverse();
                        }
                        builder.face(&corners, CONCRETE);
                    }
                }
                let at = line.frame_at(stand.range.from + stand.range.reach * i as f64 / count as f64);
                let (ahead, left) = axes(&at);
                let out = 0.3 * stand.depth;
                builder.block(point(i, out, front), ahead * 0.12, left * 0.12, stand.height + 3.9 - front, STEEL);
            }
            builder.finish(pieces);
        }
    }
}
