//! Boards of brands beside the track and over it, the marshals' posts, and masts with lights. All brands are made up.

use super::Piece;
use super::build::{Builder, chance};
use super::furniture::{BAND, DARK, FOOT, ORANGE, STEEL, WHITE, axes};
use super::ground::on_ground;
use super::names;
use super::pools::Lamp;
use super::scene::{Along, Scene, Spot};
use super::sights;
use super::site::Site;
use super::sheet;
use math::{UP, Vec3};
use tb_types::{Finish, Material};
use track::parts::{Parts, SIGNS};

/// A place at the foot of a wall's face, and the axes there: along the face, and away from the track.
struct Post {
    foot: Vec3,
    ahead: Vec3,
    outward: Vec3,
    side: usize,
    /// Of the wall.
    top: f64,
    /// How far the wall comes out to the track before the straight line along these axes, and how far it goes back behind
    /// it, both on the stretch that was asked for.
    bulge: f64,
    hollow: f64,
}

/// The ground at a wall's face, and the wall's height.
fn face(track: &Parts, at: f64, side: usize) -> Option<(Vec3, f64)> {
    let line = &track.lay.line;
    let distance = line.wrapped(at);
    let wall = track.walls.at(line.split(distance).0, distance, side, line.length)?;
    let past = wall.range.past(distance, line.length);
    Some((on_ground(track, &line.frame_at(distance), SIGNS[side] * wall.offset_at(past).0).0, wall.height_at(past)))
}

/// For something that reaches from `back` to `ahead` along the track. None where there is no wall all along, since a car
/// could drive there.
fn post(track: &Parts, at: f64, side: usize, back: f64, ahead: f64) -> Option<Post> {
    const STEPS: usize = 8;
    let mut feet = [math::ZERO; STEPS + 1];
    for (step, foot) in feet.iter_mut().enumerate() {
        *foot = face(track, at - back + (back + ahead) * step as f64 / STEPS as f64, side)?.0;
    }
    let (foot, top) = face(track, at, side)?;
    let level = |way: Vec3| math::vec3(way.x, way.y, 0.0);
    // A wall may slant away from the road, so its own ends say where it goes.
    let frame = track.lay.line.frame_at(track.lay.line.wrapped(at));
    let along = level(feet[STEPS] - feet[0]).normalized_or(axes(&frame).0);
    let outward = math::vec3(-along.y, along.x, 0.0) * SIGNS[side];
    let (mut bulge, mut hollow): (f64, f64) = (0.0, 0.0);
    for there in feet {
        let further = (there - foot).dot(outward);
        bulge = bulge.max(-further);
        hollow = hollow.max(further);
    }
    Some(Post { foot, ahead: along, outward, side, top, bulge, hollow })
}

impl Post {
    /// `along` is ahead on the track, `outward` from the wall's face and `up` from the ground.
    fn point(&self, along: f64, outward: f64, up: f64) -> Vec3 {
        self.foot + self.ahead * along + self.outward * outward + UP * up
    }

    /// A picture that looks to the track, from its lower corner that one reaches first.
    fn show(&self, part: sheet::Part, along: f64, outward: f64, up: f64, size: (f64, f64), builder: &mut Builder) {
        sheet::show(part, self.corners(along, outward, up, size), 1.0, 1.0, builder);
    }

    /// The same for one of the boards.
    fn board(&self, brand: usize, name: &str, along: f64, outward: f64, up: f64, size: (f64, f64), builder: &mut Builder) {
        names::show(brand, name, self.corners(along, outward, up, size), 1.0, 1.0, builder);
    }

    fn corners(&self, along: f64, outward: f64, up: f64, size: (f64, f64)) -> [Vec3; 4] {
        let (from, to) = if self.side == 0 { (along, along + size.0) } else { (along + size.0, along) };
        [(from, up), (to, up), (to, up + size.1), (from, up + size.1)].map(|(along, up)| self.point(along, outward, up))
    }
}

/// Of a board in m, and from one to the next.
const BOARD: (f64, f64) = (4.0, 1.0);
const APART: f64 = 4.25;
/// One on a wall is so far in front of it.
const BEFORE: f64 = 0.03;
/// Where the wall bends more than this, there is none.
const BENT: f64 = 0.12;
/// How far behind the wall's face others stand.
const BEHIND: f64 = 1.5;

pub(super) fn boards(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    /// Boards of one mesh.
    const GROUP: usize = 12;
    for (number, along) in scene.boards.iter().enumerate() {
        let places = middles(track, along, if along.value == 0.0 { 0.0 } else { BEHIND });
        for first in (0..places.len()).step_by(GROUP) {
            let (mut builder, mut pictures) = (Builder::new(), Builder::new());
            for i in first..(first + GROUP).min(places.len()) {
                let half = 0.5 * BOARD.0;
                // The wall may begin or end a little closer than half a board on the road, and still have room for it.
                let Some(post) = post(track, places[i], along.side, half - 0.01, half - 0.01) else { continue };
                // Three of a brand in a row, as whoever pays for them wants it.
                let brand = (chance((i / 3) as i64, number as i64, 70) * sheet::BOARDS as f64) as usize;
                if along.value == 0.0 {
                    if post.bulge < BENT {
                        post.board(brand, &scene.name, -half, -BEFORE - post.bulge, 0.0, (BOARD.0, post.top), &mut pictures);
                    }
                    continue;
                }
                let behind = BEHIND + post.hollow;
                post.board(brand, &scene.name, -half, behind - 0.05, along.value, BOARD, &mut pictures);
                builder.block(post.point(0.0, behind, along.value - 0.02), post.ahead * (half + 0.02), post.outward * 0.03, BOARD.1 + 0.04, STEEL);
                for aside in [-1.4, 1.4] {
                    builder.bar(post.point(aside, behind + 0.08, -FOOT), post.point(aside, behind + 0.08, along.value + BOARD.1), 0.04, STEEL);
                }
            }
            builder.finish(pieces);
            pictures.finish_sheet(pieces);
        }
    }
}

/// `behind` a wall's face in m.
pub(super) fn behind_wall(track: &Parts, distance: f64, side: usize, behind: f64) -> Option<Vec3> {
    let line = &track.lay.line;
    let foot = face(track, distance, side)?.0;
    Some(foot + axes(&line.frame_at(line.wrapped(distance))).1 * (SIGNS[side] * behind))
}

/// Distances of the middles of all boards, which stand `behind` the wall's face in m. They are `APART` there and not on the
/// road, since the inside of a bend is shorter.
pub(super) fn middles(track: &Parts, along: &Along, behind: f64) -> Vec<f64> {
    const STEP: f64 = 0.25;
    // A row of exactly one board has room for it, also where a straight isn't quite straight.
    const CLOSE: f64 = 1e-3;
    let mut middles = Vec::new();
    // How far it is to the next one, along the boards.
    let mut left = 0.5 * BOARD.0;
    let mut last = None;
    let mut past = 0.0;
    while past <= along.range.reach - 0.5 * BOARD.0 + CLOSE {
        let distance = along.range.from + past;
        let place = behind_wall(track, distance, along.side, behind);
        if let (Some(from), Some(to)) = (last, place) {
            let step: Vec3 = to - from;
            let step = step.length();
            left -= step;
            // The place is within the last step on the road, by the same share as here.
            while left <= CLOSE {
                middles.push(distance + STEP * (left / step).min(0.0));
                left += APART;
            }
        }
        last = place;
        past += STEP;
    }
    middles
}

const LAMP: Finish = Finish::new(Material::Plastic, [0.75, 0.75, 0.72]);
const FLOODLIGHT: Finish = Finish { material: Material::Lantern, ..LAMP };

pub(super) fn marshals(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for (number, &Spot { at, side }) in scene.marshals.iter().enumerate() {
        let half = 1.6;
        let pole = half + 0.7;
        let Some(post) = post(track, at, side, pole + 0.2, half + 0.2) else { continue };
        let (mut builder, mut people) = (Builder::new(), Builder::new());
        let floor = post.top - 0.25;
        let (near, far) = (1.3 + post.hollow, 3.3 + post.hollow);
        // A platform on legs, with a roof.
        builder.block(post.point(0.0, 0.5 * (near + far), floor - 0.12), post.ahead * half, post.outward * (0.5 * (far - near)), 0.12, STEEL);
        for aside in [-half + 0.05, half - 0.05] {
            for deep in [near + 0.05, far - 0.05] {
                builder.bar(post.point(aside, deep, -FOOT), post.point(aside, deep, floor + 2.5), 0.04, WHITE);
            }
            builder.bar(post.point(aside, near + 0.05, floor + 1.0), post.point(aside, far, floor + 1.0), 0.025, ORANGE);
        }
        builder.bar(post.point(-half, near + 0.05, floor + 1.0), post.point(half, near + 0.05, floor + 1.0), 0.03, ORANGE);
        builder.block(post.point(0.0, 0.5 * (near + far), floor + 2.5), post.ahead * (half + 0.2), post.outward * (0.5 * (far - near) + 0.25), 0.14, ORANGE);
        // The back wall and a box of extinguishers.
        builder.block(post.point(0.0, far - 0.05, floor), post.ahead * half, post.outward * 0.03, 2.5, WHITE.seeing(0.7));
        // The panel of lights, for whoever comes: dark, as long as nothing is wrong.
        builder.bar(post.point(-pole, near, -FOOT), post.point(-pole, near, floor + 2.6), 0.05, STEEL);
        builder.block(post.point(-pole, near - 0.10, floor + 1.7), post.ahead * 0.08, post.outward * 0.45, 0.9, DARK);
        for row in 0..3 {
            for column in 0..3 {
                let place = post.point(-pole - 0.09, near - 0.38 + 0.28 * column as f64, floor + 1.82 + 0.28 * row as f64);
                builder.block(place, post.ahead * 0.02, post.outward * 0.09, 0.18, LAMP.times(0.12));
            }
        }
        let size = (sheet::STANDS / 4.0, sheet::height_of(sheet::STANDS));
        post.show(sheet::standing(if number % 2 == 0 { 0 } else { 1 }, 2), -0.9, near + 0.6, floor, size, &mut people);
        builder.finish(pieces);
        people.finish_sheet(pieces);
    }
}

/// How high the masts are, in m.
const HIGH: f64 = 24.0;

/// Where the masts stand that have room.
fn mast_posts(track: &Parts, scene: &Scene) -> Vec<Post> {
    scene.masts.iter().filter_map(|&Spot { at, side }| post(track, at, side, 0.3, 0.3)).collect()
}

/// The light of all of them, whose middle is on the track.
pub(super) fn lights(track: &Parts, scene: &Scene) -> Vec<Lamp> {
    let light = |post: &Post| {
        let middle = post.point(0.0, -11.0, 0.0);
        Lamp { x: middle.x, y: middle.y, height: HIGH - 2.0, power: 11.0 }
    };
    mast_posts(track, scene).iter().map(light).collect()
}

pub(super) fn masts(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for post in mast_posts(track, scene) {
        let mut builder = Builder::new();
        const DEEP: f64 = 3.0;
        builder.bar(post.point(0.0, DEEP, -FOOT), post.point(0.0, DEEP, 0.5 * HIGH), 0.22, WHITE.times(0.6));
        builder.bar(post.point(0.0, DEEP, 0.5 * HIGH), post.point(0.0, DEEP, HIGH), 0.15, WHITE.times(0.6));
        for row in 0..2 {
            let up = HIGH - 1.6 + 1.1 * row as f64;
            builder.bar(post.point(-2.4, DEEP - 0.25, up), post.point(2.4, DEEP - 0.25, up), 0.06, STEEL);
            for lamp in 0..5 {
                let along = -2.0 + lamp as f64;
                // They look down to the track.
                builder.block(post.point(along, DEEP - 0.45, up - 0.3), post.ahead * 0.36, post.outward * 0.14, 0.62, STEEL);
                let corners = [(-0.31, -0.25), (0.31, -0.25), (0.31, 0.27), (-0.31, 0.27)].map(|(aside, high)| {
                    post.point(along + aside * if post.side == 0 { 1.0 } else { -1.0 }, DEEP - 0.60, up + high)
                });
                let first = builder.vertices();
                builder.face(&corners, FLOODLIGHT);
                builder.kindle(first, [2.6, 0.0]);
            }
        }
        builder.finish(pieces);
    }
}

/// Above the road, in m. Trackside cameras stand up to 6 m high, and look down.
const CLEAR: f64 = 6.4;

/// Bridges for people, from behind one wall to behind the other.
pub(super) fn bridges(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    const DEEP: f64 = 1.4;
    const HIGH: f64 = 1.7;
    for (number, &at) in scene.bridges.iter().enumerate() {
        let (mut builder, mut pictures) = (Builder::new(), Builder::new());
        let [Some(left), Some(right)] = [0, 1].map(|side| post(track, at, side, DEEP + 0.5, DEEP + 0.5)) else { continue };
        let ends = [left, right];
        let ahead = axes(&track.lay.line.frame_at(track.lay.line.wrapped(at))).0;
        let up = ends[0].foot.z.max(ends[1].foot.z) + CLEAR;
        let feet = [0, 1].map(|end| ends[end].point(0.0, BEHIND + 0.6 + ends[end].hollow, 0.0));
        let level = |point: Vec3, z: f64| math::vec3(point.x, point.y, z);
        let (one, two) = (level(feet[0], up), level(feet[1], up));
        let across = (two - one).normalized_or(ends[1].outward);
        for foot in feet {
            // A tower of stairs.
            builder.block(foot - UP * FOOT, ahead * (DEEP + 0.5), across * 1.0, up + HIGH - foot.z + FOOT + 1.1, WHITE.times(0.75));
        }
        let middle = (one + two) * 0.5;
        let half = (two - one) * 0.5;
        builder.block(middle, ahead * DEEP, half, HIGH, BAND);
        // From below.
        builder.face(&[one + ahead * DEEP, two + ahead * DEEP, two - ahead * DEEP, one - ahead * DEEP], STEEL.seeing(0.4));
        // Railings on top.
        for aside in [-DEEP, DEEP] {
            let place = |point: Vec3| point + ahead * aside + UP * (HIGH + 1.0);
            builder.bar(place(one), place(two), 0.04, WHITE);
            for i in 1..12 {
                let top = place(one + (two - one) * (i as f64 / 12.0));
                builder.bar(top - UP, top, 0.025, WHITE);
            }
        }
        let long = 4.0 * HIGH;
        for (way, brand) in [(-1.0, number), (1.0, number + 3)] {
            // Whoever comes sees the side towards them, with the track's right on their right.
            let right = across * (0.5 * long * -way);
            for shift in [-0.5, 0.5] {
                let place = middle + across * (shift * (long + 0.4)) + ahead * (way * (DEEP + 0.04));
                let corners = [place - right, place + right, place + right + UP * HIGH, place - right + UP * HIGH];
                names::show(brand + if shift > 0.0 { 1 } else { 0 }, &scene.name, corners, 1.0, 1.0, &mut pictures);
            }
        }
        builder.finish(pieces);
        pictures.finish_sheet(pieces);
    }
}

/// Old gates over the road. Their towers stand behind the walls.
pub(super) fn gates(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    const DEEP: f64 = 2.6;
    for &at in &scene.gates {
        let [Some(left), Some(right)] = [0, 1].map(|side| post(track, at, side, DEEP, DEEP)) else { continue };
        let ends = [left, right];
        let frame = track.lay.line.frame_at(track.lay.line.wrapped(at));
        let (ahead, left) = axes(&frame);
        let (x, y) = frame.point(0.0);
        let feet = [0, 1].map(|end| {
            let foot = ends[end].point(0.0, BEHIND + ends[end].hollow, 0.0);
            ((foot - math::vec3(x, y, 0.0)).dot(left) * SIGNS[end], foot.z)
        });
        let mut builder = Builder::new();
        let site = Site { foot: math::vec3(x, y, 0.0), ahead, left, size: 1.0 };
        sights::gate(&site, feet, feet[0].1.max(feet[1].1) + CLEAR, &mut builder);
        builder.finish(pieces);
    }
}
