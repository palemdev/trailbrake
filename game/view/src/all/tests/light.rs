//! The shadow maps, and the dark place below the car.

use tb_types::Light;

use super::world::{draw_of, eye_of, on_scenery};
use super::*;

/// By one of the matrices of the light, for a place in the world.
pub(super) fn within(matrix: &[f32; 16], eye: Vec3, place: Vec3) -> Vec3 {
    let from = place - eye;
    let row = |i: usize| {
        matrix[i] as f64 * from.x + matrix[4 + i] as f64 * from.y + matrix[8 + i] as f64 * from.z + matrix[12 + i] as f64
    };
    assert!(near(row(3), 1.0, 1e-9));
    vec3(row(0), row(1), row(2))
}

fn is_in(at: Vec3) -> bool {
    at.x.abs() < 0.85 && at.y.abs() < 0.85 && at.z > 0.0 && at.z < 1.0
}

#[test]
fn a_shadow_falls_straight_away_from_the_sun() {
    let snapshot = moving(0.7, 30.0, 0.7);
    let picture = look(&mut viewer_of(&car()), &snapshot, FRAME);
    let eye = eye_of(&picture, &snapshot);
    for matrix in &picture.camera.light.maps[..Light::CABIN] {
        let (foot, top) = (within(matrix, eye, vec3(3.0, 1.0, 0.0)), within(matrix, eye, vec3(3.0, 1.0, 0.0) + SUN * 4.0));
        assert!(near(foot.x, top.x, 1e-5) && near(foot.y, top.y, 1e-5) && top.z > foot.z + 1e-3);
    }
}

/// Otherwise the edges of shadows would crawl while the car drives.
#[test]
fn maps_move_by_whole_texels() {
    let place = vec3(12.3, 4.5, 0.0);
    let texel_of = |viewer: &mut Viewer, snapshot: &Snapshot, map: usize| {
        let picture = look(viewer, snapshot, FRAME);
        within(&picture.camera.light.maps[map], eye_of(&picture, snapshot), place) * 512.0
    };
    for map in 0..3 {
        let mut viewer = viewer_of(&car());
        let first = texel_of(&mut viewer, &moving(0.7, 30.0, 0.7), map);
        let mut has_moved = false;
        for i in 1..60 {
            let step = vec3(0.37, 0.21, 0.003) * i as f64;
            let now = texel_of(&mut viewer, &moved(&moving(0.7 + 0.01 * i as f64, 30.0, 0.7), step), map);
            for change in [now.x - first.x, now.y - first.y] {
                assert!(near(change, change.round(), 2e-3));
                has_moved = has_moved || change.abs() > 0.5;
            }
        }
        assert!(has_moved);
    }
}

/// What the driver sees of the car would flicker if the map's texels moved over it.
#[test]
fn the_cabin_has_a_map_that_goes_with_the_car() {
    let mut viewer = viewer_of(&car());
    let cabin_of = |viewer: &mut Viewer, snapshot: &Snapshot| {
        let picture = look(viewer, snapshot, FRAME);
        (picture.camera.light.maps[Light::CABIN], eye_of(&picture, snapshot))
    };
    for angle in 0..4 {
        assert!((cabin_of(&mut viewer, &at_rest()).0 == [0.0; 16]) == (angle != 1));
        viewer.next_angle();
    }
    viewer.next_angle();
    let at = vec3(0.6, 0.2, 0.3);
    let mut first = None;
    for i in 0..60 {
        let snapshot = moved(&moving(0.7, 30.0, 0.7), vec3(0.37, 0.21, 0.003) * i as f64);
        let (map, eye) = cabin_of(&mut viewer, &snapshot);
        let now = within(&map, eye, snapshot.body.position + snapshot.body.orientation.rotate(at));
        assert!(is_in(now) && are_near(now, *first.get_or_insert(now), 1e-5));
    }
}

#[test]
fn maps_have_what_the_camera_sees() {
    for heading in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
        // The car's shadow falls 6 m beside it while it flies.
        let mut snapshot = moving(heading, 40.0, heading);
        let mut viewer = viewer_of(&car());
        let picture = look(&mut viewer, &snapshot, FRAME);
        let (eye, maps) = (eye_of(&picture, &snapshot), picture.camera.light.maps);
        let ahead = vec3(heading.cos(), heading.sin(), 0.0);
        let left = vec3(-ahead.y, ahead.x, 0.0);
        for (map, from, to) in [(1, 0.0, 45.0), (2, 0.0, 260.0)] {
            for along in [from, 0.5 * (from + to), to] {
                for aside in [-0.3, 0.0, 0.3] {
                    assert!(is_in(within(&maps[map], eye, ahead * along + left * (aside * along))));
                }
            }
        }
        for height in [0.0, 1.0, 3.0] {
            snapshot.body.position.z = 0.5 + height;
            let picture = look(&mut viewer, &snapshot, FRAME);
            let (eye, map) = (eye_of(&picture, &snapshot), picture.camera.light.maps[0]);
            for (x, y, z) in [(2.0, 0.9, -0.5), (-2.0, 0.9, 0.7), (2.0, -0.9, 0.7), (-2.0, -0.9, -0.5)] {
                let corner = snapshot.body.position + ahead * x + left * y + UP * z;
                assert!(is_in(within(&map, eye, corner)) && is_in(within(&map, eye, corner - SUN * (corner.z / SUN.z))));
            }
        }
    }
}

#[test]
fn what_is_out_of_sight_still_throws_its_shadow() {
    let car = car();
    let flags_of = |origin: Vec3, radius: f64, casts: bool| {
        let mut viewer = viewer_of(&car);
        viewer.set_scenery(vec![Placed { mesh: Mesh(100), origin, radius, casts }]);
        draw_of(&look(&mut viewer, &at_rest(), FRAME), Mesh(100)).map(|draw| draw.flags)
    };
    // The camera is at x = -5.1 and looks along x, and the sun is behind it on the left.
    let [near_map, middle, far, _] = Draw::MAPS;
    let behind = vec3(-20.0, 14.0, 9.0);
    assert!(flags_of(behind, 3.0, true) == Some(near_map | middle | far | Draw::UNSEEN));
    assert!(flags_of(behind, 3.0, false).is_none());
    assert!(flags_of(vec3(25.0, 0.0, 1.0), 2.0, true) == Some(middle | far));
    assert!(flags_of(vec3(25.0, 0.0, 1.0), 2.0, false) == Some(0));
    assert!(flags_of(vec3(200.0, 0.0, 1.0), 2.0, true) == Some(far));
    assert!(flags_of(vec3(1000.0, 0.0, 1.0), 5.0, true) == Some(0));
    assert!(flags_of(vec3(-500.0, 0.0, 1.0), 5.0, true).is_none());
    // So high above, towards the sun, that its shadow falls on the car.
    assert!(flags_of(SUN * 300.0, 5.0, true) == Some(near_map | middle | far | Draw::UNSEEN));
    // The smallest map reaches 25.4 m away from the sun, so only the larger one of these comes up into it.
    assert!(flags_of(SUN * -30.0, 10.0, true).is_some_and(|flags| flags & near_map != 0));
    assert!(flags_of(SUN * -30.0, 3.0, true).is_some_and(|flags| flags & near_map == 0));
}

#[test]
fn the_whole_car_throws_a_shadow() {
    let mut viewer = on_scenery();
    let mut snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    snapshot.control.brake = 1.0;
    for angle in 0..4 {
        let picture = look(&mut viewer, &snapshot, FRAME);
        for mesh in [BODY_MESH, WHEELS[0], WHEELS[1], DRIVER, STEERING_WHEEL, CALIPERS[0], CALIPERS[1]] {
            let is_hidden = mesh == DRIVER && angle == 1;
            let cabin = if angle == 1 { Draw::MAPS[Light::CABIN] } else { 0 };
            let wanted = Draw::MAPS[0] | cabin | if is_hidden { Draw::UNSEEN } else { 0 };
            assert!(draw_of(&picture, mesh).is_some_and(|draw| draw.flags == wanted));
        }
        for mesh in [LAMPS, WORLD.sky, WORLD.land] {
            assert!(draw_of(&picture, mesh).is_some_and(|draw| draw.flags == 0));
        }
        viewer.next_angle();
    }
}

#[test]
fn the_dark_place_goes_with_the_car() {
    let mut snapshot = moved(&moving(0.9, 20.0, 0.9), vec3(40.0, -70.0, 0.3));
    snapshot.body.orientation = snapshot.body.orientation.times(Quat::about(FORWARD, 0.2));
    let picture = look(&mut viewer_of(&car()), &snapshot, FRAME);
    let (eye, light) = (eye_of(&picture, &snapshot), &picture.camera.light);
    let turn = snapshot.body.orientation;
    // The test's car has its axles at 1.2 and -1.2 m, and its centre of mass 0.5 m above the ground.
    let middle = snapshot.body.position + turn.rotate(vec3(0.035, 0.0, -0.33));
    assert!(are_near(within(&light.cars[0], eye, middle), ZERO, 1e-5));
    assert!(are_near(within(&light.cars[0], eye, middle + turn.rotate(vec3(1.0, 2.0, 3.0))), vec3(1.0, 2.0, 3.0), 1e-5));
    let [length, width, strength] = light.car_sizes[0];
    assert!(length > 1.7 && length < 1.85 && width > 0.7 && width < 0.85 && strength > 0.5 && strength <= 1.0);
    assert!(light.car_sizes[1][2] == 0.0);
}

#[test]
fn shadows_are_round_the_car_that_a_post_films() {
    let mut viewer = on_scenery();
    viewer.set_post(Some(vec3(160.0, 10.0, 9.0)));
    let snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    let picture = look(&mut viewer, &snapshot, FRAME);
    let eye = eye_of(&picture, &snapshot);
    for (map, reach) in [(0, 4.0), (1, 25.0), (2, 120.0)] {
        for side in [-1.0, 1.0] {
            let at = snapshot.body.position + vec3(0.0, side * reach, 0.0);
            assert!(is_in(within(&picture.camera.light.maps[map], eye, at)));
        }
    }
}
