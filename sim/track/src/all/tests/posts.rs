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
