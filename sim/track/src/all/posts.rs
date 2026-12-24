//! Where somebody would stand to film a lap: posts beside the track, each for the stretch that one sees from it.

use math::{vec3, Vec3, UP};
use tb_types::{Road, Segment, TrackPoint};

use super::{picture, Track};

/// A camera beside the track, for the cars from `from` in m up to where the next one takes over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub from: f64,
    pub eye: Vec3,
}

/// Of a camera above the ground in m.
const HEIGHT: f64 = 2.2;
/// Where there is no other place, over the walls.
const HIGH: f64 = 6.0;
/// How far it stays in front of a wall in m, and from the asphalt's edge at least and at most.
const WALL_GAP: f64 = 1.5;
const LEAST_ASIDE: f64 = 1.5;
const MOST_ASIDE: f64 = 12.0;
/// It takes over at least and at most so far before the car passes it in m, and keeps the car for `AFTER`.
const LEAST_BEFORE: f64 = 30.0;
const MOST_BEFORE: f64 = 130.0;
const AFTER: f64 = 60.0;
/// Places for a camera are tried so far apart in m, and those of the car half as far.
const STEP: f64 = 10.0;
/// Points on the way from a camera to the car, in m.
const SIGHT_STEP: f64 = 5.0;
/// What is to be seen of a car, in m above the ground.
const CAR: f64 = 0.6;
/// In m, since only some places are tried.
const SPARE: f64 = 0.3;
/// So far from the middle of a board, one looks past it, in m.
const BOARD: f64 = 1.6;
/// Without a wall, trees and stands may begin so far from the centreline in m.
const FREE: f64 = 20.0;
/// How many metres of sight it is worth to stand on the outside of a bend.
const OUTSIDE: f64 = 30.0;
/// In 1/m. What bends less counts as straight.
const LEAST_BEND: f64 = 0.001;

/// The one that films a car at `distance`. `None` only without any.
pub fn post_for(posts: &[Post], distance: f64) -> Option<&Post> {
    posts.iter().rev().find(|post| post.from <= distance).or(posts.first())
}

/// Once round the track, the first one from its start on.
pub(super) fn all(track: &Track) -> Vec<Post> {
    let length = track.info.length;
    let boards = picture::board_feet(track);
    let mut posts = Vec::new();
    let mut from = 0.0;
    while from < length {
        let mut best: Option<(f64, f64, Vec3)> = None;
        let mut before = LEAST_BEFORE;
        while before <= MOST_BEFORE {
            for side in [1.0, -1.0] {
                let at = from + before;
                let Some(eye) = eye_at(track, at, side) else { continue };
                let to = seen_until(track, &boards, eye, from, at + AFTER);
                let bend = track.centre(at).curvature;
                let is_outside = bend.abs() > LEAST_BEND && bend * side < 0.0;
                let worth = to - from + if is_outside { OUTSIDE } else { 0.0 };
                if best.is_none_or(|(most, _, _)| worth > most) {
                    best = Some((worth, to, eye));
                }
            }
            before += STEP;
        }
        let (to, eye) = match best {
            Some((_, to, eye)) => (to, eye),
            None => (from + MOST_BEFORE, above_edge(track, from + 0.5 * MOST_BEFORE)),
        };
        posts.push(Post { from, eye });
        // Where one sees next to nothing, there is still a camera.
        from = to.max(from + LEAST_BEFORE);
    }
    posts
}

/// `side` is 1 on the left and -1 on the right. `None` if there is no room between the asphalt and the wall, or if
/// another part of the track is there.
fn eye_at(track: &Track, distance: f64, side: f64) -> Option<Vec3> {
    let centre = track.centre(distance);
    let [left, right] = track.walls(distance);
    let (edge, wall) = if side > 0.0 { (centre.width_left, left) } else { (centre.width_right, right) };
    let least = edge + LEAST_ASIDE;
    let aside = edge + MOST_ASIDE;
    let offset = wall.map_or(aside.min(FREE - 1.0).max(least), |wall| aside.min(wall - WALL_GAP));
    if offset < least {
        return None;
    }
    let eye = track.ground_at(TrackPoint { distance, offset: side * offset }).point + UP * HEIGHT;
    let place = track.place(eye, &mut Segment::UNKNOWN.clone())?;
    let there = track.centre(place.distance);
    let is_beside = place.offset > there.width_left + 1.0 || -place.offset > there.width_right + 1.0;
    if is_beside { Some(eye) } else { None }
}

/// So high that no car touches it, and that one sees over a wall.
fn above_edge(track: &Track, distance: f64) -> Vec3 {
    let offset = track.centre(distance).width_left + LEAST_ASIDE;
    track.ground_at(TrackPoint { distance, offset }).point + UP * HIGH
}

/// From the camera at `eye` one sees the car all the way from `from` to there, but not beyond `most`.
fn seen_until(track: &Track, boards: &[Vec3], eye: Vec3, from: f64, most: f64) -> f64 {
    let mut to = from;
    let mut next = from;
    while next <= most {
        let car = track.centre(next).position;
        if !sees(track, eye, next, SPARE) || boards.iter().any(|board| hides(*board, eye, car)) {
            return to;
        }
        to = next;
        next += 0.5 * STEP;
    }
    to
}

/// A board in the nearer half of the way to the car covers all of it. Behind one that is further off, the car is gone
/// for a moment only.
pub(super) fn hides(board: Vec3, eye: Vec3, car: Vec3) -> bool {
    let (way, there) = (vec3(car.x - eye.x, car.y - eye.y, 0.0), vec3(board.x - eye.x, board.y - eye.y, 0.0));
    let along = there.dot(way) / way.dot(way).max(1.0);
    along > 0.0 && along < 0.5 && (there - way * along).length() < BOARD
}

/// No hill, wall or tree is between the camera and a car in the middle of the road, or nearer than `spare` to the line
/// between them, in m.
pub(super) fn sees(track: &Track, eye: Vec3, distance: f64, spare: f64) -> bool {
    let car = track.centre(distance).position + UP * CAR;
    let way = car - eye;
    let count = (way.length() / SIGHT_STEP).ceil();
    let mut near = Segment::UNKNOWN;
    let mut i = 1.0;
    while i < count {
        let point = eye + way * (i / count);
        let Some(place) = track.place(point, &mut near) else { return false };
        let [left, right] = track.walls(place.distance);
        if place.offset + spare > left.unwrap_or(FREE) || spare - place.offset > right.unwrap_or(FREE) {
            return false;
        }
        if track.ground(point, &mut near).point.z + spare > point.z {
            return false;
        }
        i += 1.0;
    }
    true
}
