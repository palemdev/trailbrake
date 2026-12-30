//! The gantry over the start line, the boxes of the grid, and boards before corners.

use track::parts::{Frame, SIGNS};
use super::Piece;
use track::parts::Parts;
use super::build::Builder;
use super::ground::{START_LINE, on_ground};
use super::names;
use super::scene::Scene;
use super::sheet;
use super::speed::Pace;
use math::{UP, Vec3, vec3};
use tb_types::{Finish, Material};

pub(super) const CONCRETE: Finish = Finish::new(Material::Concrete, [0.40, 0.41, 0.42]);
pub(super) const BAND: Finish = Finish::new(Material::Concrete, [0.030, 0.135, 0.32]);
pub(super) const WHITE: Finish = Finish::new(Material::Steel, [0.80, 0.80, 0.78]);
/// Of the boxes on the asphalt.
const LINE: Finish = Finish::new(Material::Line, [0.80, 0.80, 0.78]);
pub(super) const DARK: Finish = Finish::new(Material::Steel, [0.025, 0.028, 0.033]);
pub(super) const STEEL: Finish = Finish::new(Material::Steel, [0.16, 0.17, 0.18]);
pub(super) const ORANGE: Finish = Finish::new(Material::Steel, [0.80, 0.16, 0.012]);
/// Things go this far into the ground, since it isn't level, in m.
pub(super) const FOOT: f64 = 0.4;

/// Three unit vectors to build along the track: ahead, to the left, and up.
pub(super) fn axes(at: &Frame) -> (Vec3, Vec3) {
    (vec3(at.ahead_x, at.ahead_y, 0.0), at.left())
}

/// Half of what a leg of the gantry takes across the road, and of what a board does.
const LEG: f64 = 0.1;
const BOARD: f64 = 0.95;
/// How far behind the face of a wall it is over, also with tyres before it.
const BEHIND: f64 = 1.1;
/// What stands before a wall leaves so much free beside the road or its kerb.
const CLEAR: f64 = 1.0;

/// How far from the centreline there is room for what is twice `half` wide: outside the asphalt and its kerb, and inside the
/// wall. In a street there is none, and it stands behind the wall. Then the wall's height comes with it.
fn post_offset(track: &Parts, at: &Frame, side: usize, wanted: f64, half: f64) -> (f64, Option<f64>) {
    let line = &track.lay.line;
    let distance = at.segment as f64 * line.step + at.past;
    let kerb = match track.lay.kerb(at.segment, distance, side) {
        Some(kerb) => kerb.width,
        None => 0.0,
    };
    let edge = line.pieces[at.segment].width[side].value(at.past) + kerb;
    let Some(wall) = track.walls.at(at.segment, distance, side, line.length) else {
        return (edge + wanted, None);
    };
    let past = wall.range.past(distance, line.length);
    let face = wall.offset_at(past).0;
    if face - 0.9 < edge + CLEAR + half {
        return (face + BEHIND + half, Some(wall.height_at(past)));
    }
    ((edge + wanted).min(face - 0.9), None)
}

/// A lamp of the start that is off.
const LAMP: Finish = Finish::new(Material::Plastic, [0.10, 0.008, 0.008]);

/// Where the gantry over the start line stands, on the left and on the right.
pub(super) fn gate_feet(track: &Parts) -> [Vec3; 2] {
    let at = track.lay.line.frame_at(0.5 * START_LINE);
    [0, 1].map(|side| on_ground(track, &at, SIGNS[side] * post_offset(track, &at, side, 1.8, LEG).0).0)
}

/// The gantry over the start line, and the boxes where a race would start.
pub(super) fn start(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    let line = &track.lay.line;
    let (mut builder, mut pictures) = (Builder::new(), Builder::new());
    let at = line.frame_at(0.5 * START_LINE);
    let (ahead, left) = axes(&at);
    let feet = gate_feet(track);
    let base = feet[0].z.max(feet[1].z) + 5.6;
    let level = feet.map(|foot| vec3(foot.x, foot.y, base));
    let across = level[1] - level[0];
    let along = across.normalized_or(left * -1.0);
    let length = across.length();
    // Each leg is a ladder, which goes on up to the beam's top.
    const HALF: f64 = 0.45;
    const HIGH: f64 = 1.6;
    for foot in feet {
        let up = |by: f64, aside: f64| vec3(foot.x, foot.y, foot.z + by) + ahead * aside;
        let top = base + HIGH - foot.z;
        for aside in [-HALF, HALF] {
            builder.bar(up(-FOOT, aside), up(top, aside), 0.09, STEEL.times(1.6));
        }
        const RUNGS: usize = 5;
        for rung in 0..RUNGS {
            let from = (top - HIGH) * rung as f64 / RUNGS as f64;
            let to = (top - HIGH) * (rung + 1) as f64 / RUNGS as f64;
            let way = if rung % 2 == 0 { HALF } else { -HALF };
            builder.bar(up(from, -way), up(to, way), 0.04, STEEL.times(1.6));
            builder.bar(up(to, -HALF), up(to, HALF), 0.04, STEEL.times(1.6));
        }
    }
    // The beam has the track's name in its middle, and dark and light fields like a flag's on both sides of it.
    let middle = level[0] + across * 0.5;
    builder.block(middle, ahead * (HALF - 0.02), across * -0.5, HIGH, DARK);
    builder.face(&[level[0] + ahead * HALF, level[1] + ahead * HALF, level[1] - ahead * HALF, level[0] - ahead * HALF], DARK);
    let sign = 4.0 * HIGH;
    let field = 0.5 * HIGH;
    let columns = (0.5 * (length - sign) / field) as usize;
    for way in [-1.0, 1.0] {
        // From the corner on the left of whoever looks at it.
        let right = along * -way;
        let face = middle + ahead * (way * HALF);
        for column in 0..2 * columns {
            let from = if column < columns {
                -0.5 * sign - field * (column + 1) as f64
            } else {
                0.5 * sign + field * (column - columns) as f64
            };
            for row in 0..2 {
                if (column % columns.max(1) + row) % 2 == 0 {
                    let low = face + right * from + UP * (field * row as f64);
                    builder.face(&[low, low + right * field, low + right * field + UP * field, low + UP * field], WHITE);
                }
            }
        }
        let low = face - right * (0.5 * sign);
        let corners = [low, low + right * sign, low + right * sign + UP * HIGH, low + UP * HIGH];
        names::show(sheet::NAME, &scene.name, corners, 1.0, 1.0, &mut pictures);
    }
    // The start's lights hang below, for the cars before the line. They are off: the display shows the start.
    let lights = middle - ahead * HALF - UP * 0.62;
    builder.block(lights, ahead * 0.12, along * -1.6, 0.55, DARK);
    for number in 0..5 {
        let lamp = lights - ahead * 0.13 + along * (0.6 * number as f64 - 1.2) + UP * 0.27;
        let ring = [0, 1, 2, 3, 4, 5, 6, 7].map(|corner| {
            let (sine, cosine) = elementary::sin_cos(std::f64::consts::TAU * corner as f64 / 8.0);
            lamp + along * (0.2 * cosine) + UP * (0.2 * sine)
        });
        builder.face(&ring, LAMP);
    }
    let from = pieces.len();
    builder.finish(pieces);
    pictures.finish_sheet(pieces);
    super::mark(pieces, from, super::Part::STANDS, false);

    let mut builder = Builder::new();
    for number in 0..20 {
        let front = -6.0 - 8.0 * number as f64;
        if line.frame_at(front - 4.0).curvature.abs() > 0.001 || -front > 0.4 * line.length {
            break;
        }
        let side = (number + track.pole) % 2;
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

/// The place of a board, the ground below it, and how high above that it begins. `side` is 0 on the left.
fn board_at(track: &Parts, turn: f64, before: f64, side: usize) -> (Frame, Vec3, f64) {
    let at = track.lay.line.frame_at(turn - before);
    let (offset, wall) = post_offset(track, &at, side, 3.0, BOARD);
    let foot = on_ground(track, &at, SIGNS[side] * offset).0;
    // One sees it over the wall.
    (at, foot, wall.map_or(0.9, |height| height + 0.15))
}

/// The ground below each board, for the cameras that have to look past them.
pub(super) fn board_feet(track: &Parts, pace: &Pace) -> Vec<Vec3> {
    let mut feet = Vec::new();
    for &(turn, inside) in &pace.corners {
        for (before, _) in BOARDS {
            feet.push(board_at(track, turn, before, 1 - inside).1);
        }
    }
    feet
}

/// Boards at 150, 100 and 50 m before the car turns into a corner that it brakes hard for, on the outside.
pub(super) fn boards(track: &Parts, pace: &Pace, pieces: &mut Vec<Piece>) {
    for &(turn, inside) in &pace.corners {
        let mut builder = Builder::new();
        let side = 1 - inside;
        for (before, digits) in BOARDS {
            let (at, foot, up) = board_at(track, turn, before, side);
            let (ahead, left) = axes(&at);
            for aside in [-0.55, 0.55] {
                builder.block(foot + left * aside - UP * FOOT, ahead * 0.04, left * 0.05, up + 0.1 + FOOT, STEEL);
            }
            let bottom = foot + UP * up;
            builder.block(bottom, ahead * 0.05, left * BOARD, 1.3, WHITE);
            builder.face(&[(1.0, 0.0), (-1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)].map(|(aside, up)| {
                bottom + left * (aside * BOARD) - ahead * 0.06 + UP * (up * 0.12)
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

