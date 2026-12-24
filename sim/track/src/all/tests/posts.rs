//! The cameras beside the track.

use super::super::picture::board_feet;
use super::super::posts::{hides, sees};
use super::*;

/// From each camera one sees the car until the next one takes over, and none is on the asphalt or behind a wall.
fn check(track: &Track) -> Vec<Post> {
    let posts = track.posts();
    let boards = board_feet(track);
    let length = track.info().length;
    assert!(!posts.is_empty() && posts[0].from == 0.0);
    for (i, post) in posts.iter().enumerate() {
        let to = posts.get(i + 1).map_or(length, |next| next.from);
        assert!(to - post.from >= 30.0 || to == length);
        assert!(to - post.from <= 200.0);
        let mut distance = post.from;
        while distance < to {
            let car = track.centre(distance).position;
            assert!(sees(track, post.eye, distance, 0.0));
            assert!(!boards.iter().any(|board| hides(*board + math::UP, post.eye, car)));
            assert!((track.centre(distance).position - post.eye).length() < 200.0);
            assert!(post_for(&posts, distance) == Some(post));
            distance += 3.0;
        }
        let mut near = Segment::UNKNOWN;
        let place = track.place(post.eye, &mut near).unwrap();
        let centre = track.centre(place.distance);
        let (edge, wall) = if place.offset > 0.0 {
            (centre.width_left, track.walls(place.distance)[0])
        } else {
            (centre.width_right, track.walls(place.distance)[1])
        };
        assert!(place.offset.abs() > edge + 1.0 && wall.is_none_or(|wall| place.offset.abs() < wall));
        let height = post.eye.z - track.ground(post.eye, &mut near).point.z;
        assert!(height > 1.5 && height < 3.0);
    }
    posts
}

#[test]
fn from_each_post_one_sees_the_car() {
    let posts = check(&oval());
    assert!(posts.len() >= 5 && posts.len() <= 12);
    check(&parse_track(&hairpins(60.0, "")).unwrap());
}

/// A camera at one end of a straight sees along it, but not through the walls to the other straight.
#[test]
fn one_sees_neither_through_walls_nor_far_beside_the_road() {
    let track = parse_track(&hairpins(60.0, "")).unwrap();
    let eye = beside(&track, 20.0, -10.0) + math::UP * 2.0;
    assert!(sees(&track, eye, 150.0, 0.0));
    assert!(!sees(&track, eye - math::UP * 4.0, 150.0, 0.0));
    // The middle between two straights that are 60 m apart is 30 m from both.
    assert!(!sees(&track, eye, track.info().length * 0.5 + 100.0, 0.0));
}

#[test]
fn a_board_hides_the_car_only_near_the_camera() {
    let (eye, car) = (vec3(0.0, 0.0, 2.0), vec3(100.0, 0.0, 0.0));
    for (x, y, is_hidden) in
        [(20.0, 0.0, true), (20.0, 1.0, true), (20.0, -2.0, false), (70.0, 0.0, false), (-5.0, 0.0, false)]
    {
        assert!(hides(vec3(x, y, 0.0), eye, car) == is_hidden);
    }
    assert!(!hides(eye, eye, eye));
}

#[test]
fn there_is_a_post_for_any_place() {
    let posts = [Post { from: 0.0, eye: math::ZERO }, Post { from: 100.0, eye: math::UP }];
    for (distance, eye) in
        [(-5.0, math::ZERO), (0.0, math::ZERO), (99.9, math::ZERO), (100.0, math::UP), (1e9, math::UP)]
    {
        assert!(post_for(&posts, distance).is_some_and(|post| post.eye == eye));
    }
    assert!(post_for(&posts, f64::NAN).is_some() && post_for(&[], 3.0).is_none());
}

#[test]
fn the_eye_is_in_front_of_its_own_wall() {
    let walls = "[walls]\ncolumns = from, to, side, offset, height\n0, 0, 1, 9, 1\n0, 0, -1, 15, 1\n";
    let track = parse_track(&hairpins(60.0, walls)).unwrap();
    for post in track.posts() {
        let place = track.place(post.eye, &mut Segment::UNKNOWN.clone()).unwrap();
        assert!((place.offset - 7.5).abs() < 0.2 || (place.offset + 13.5).abs() < 0.2);
    }
}

/// So wide that one sees as far from the inside.
#[test]
fn on_a_wide_circle_they_stand_outside() {
    let mut text = String::from("[track]\nname = S\nsector_starts = 100\nstart = 0\n[centreline]\ncolumns = x, y, z\n");
    for i in 0..48 {
        let a = std::f64::consts::TAU * i as f64 / 48.0;
        text.push_str(&format!("{}, {}, 0\n", 300.0 * a.cos(), 300.0 * a.sin()));
    }
    text.push_str("[profile]\ncolumns = distance, left, right, banking\n0, 5, 6, 0\n");
    for post in parse_track(&text).unwrap().posts() {
        assert!(post.eye.x.hypot(post.eye.y) > 300.0);
    }
}

#[test]
fn boards_stand_where_they_are_drawn() {
    let track = oval();
    let pieces = track.pieces();
    let feet = board_feet(&track);
    assert!(!feet.is_empty());
    for foot in feet {
        let top = foot + math::UP * 2.2;
        assert!(pieces.iter().any(|piece| piece.shape.vertices.iter().any(|vertex| {
            let [x, y, z] = vertex.position;
            let at = piece.origin + vec3(x as f64, y as f64, z as f64);
            (at.z - top.z).abs() < 0.05 && (at - top).length() < 1.1
        })));
    }
}

#[test]
fn one_does_not_see_through_the_right_wall() {
    let walls = "[walls]\ncolumns = from, to, side, offset, height\n0, 0, -1, 8, 1\n";
    let track = parse_track(&hairpins(60.0, walls)).unwrap();
    for (offset, seen) in [(-7.0, true), (-10.0, false), (-12.0, false), (7.0, true)] {
        assert!(sees(&track, beside(&track, 50.0, offset) + math::UP * 2.0, 100.0, 0.3) == seen);
    }
}

/// On asphalt nobody stands, however little room there is beside it.
#[test]
fn no_post_stands_on_the_road() {
    let narrow = "[walls]\ncolumns = from, to, side, offset, height\n0, 0, 1, 5.5, 1\n0, 0, -1, 6.5, 1\n";
    for (apart, walls) in [(60.0, narrow), (60.0, ""), (26.0, "")] {
        let track = parse_track(&hairpins(apart, walls)).unwrap();
        let posts = track.posts();
        assert!(!posts.is_empty() && posts[0].from == 0.0);
        for post in posts {
            let mut near = Segment::UNKNOWN;
            let place = track.place(post.eye, &mut near).unwrap();
            let centre = track.centre(place.distance);
            let is_beside = place.offset > centre.width_left || -place.offset > centre.width_right;
            assert!(is_beside || post.eye.z - track.ground(post.eye, &mut near).point.z > 5.0);
        }
    }
}
