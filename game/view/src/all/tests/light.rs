//! The shadow maps, and the dark place below the car.

use tb_types::Light;

use super::world::{draw_of, eye_of, on_scenery};
use super::*;

/// In the afternoon.
const SUN: Vec3 = Vec3 { x: -6.0 / 11.0, y: 6.0 / 11.0, z: 7.0 / 11.0 };

/// By one of the matrices of the light, for a place in the world.
pub(super) fn within(matrix: &[f32; 16], eye: Vec3, place: Vec3) -> Vec3 {
    let from = place - eye;
    let row = |i: usize| {
        matrix[i] as f64 * from.x + matrix[4 + i] as f64 * from.y + matrix[8 + i] as f64 * from.z + matrix[12 + i] as f64
    };
    assert!(near(row(3), 1.0, 1e-9));
    vec3(row(0), row(1), row(2))
}

pub(super) fn is_in(at: Vec3) -> bool {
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
        viewer.set_scenery(vec![Placed { mesh: Mesh(100), origin, radius, level: 0.0, casts, flags: 0, when: When::Always }]);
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
    // So far behind the car that neither it nor its shadow is seen.
    assert!(flags_of(vec3(-60.0, -40.0, 1.0), 3.0, true).is_none());
}

/// Where the sun stands low, the maps must neither lose a long shadow nor fill with trees whose shadows end before the
/// picture.
#[test]
fn a_low_sun_throws_long_shadows() {
    let sun = day::sun_at(18.0);
    let level = vec3(sun.x, sun.y, 0.0).normalized_or(UP);
    let slope = sun.z / vec3(sun.x, sun.y, 0.0).length();
    let flags_of_a = |casts: bool, hour: f64, away: f64, height: f64| {
        let mut viewer = viewer_of(&car());
        viewer.set_sky(hour, tb_types::Weather::Dry);
        let origin = level * away + UP * height;
        viewer.set_scenery(vec![Placed { mesh: Mesh(100), origin, radius: 1.0, level: 0.0, casts, flags: 0, when: When::Always }]);
        draw_of(&look(&mut viewer, &at_rest(), FRAME), Mesh(100)).map_or(0, |draw| draw.flags & Draw::MAPS.iter().sum::<u32>())
    };
    let flags_of = |hour: f64, away: f64, height: f64| flags_of_a(true, hour, away, height);
    let [near_map, middle, far, _] = Draw::MAPS;
    for away in [20.0, 60.0, 130.0] {
        // At the end of its shadow is the car.
        assert!(flags_of(18.0, away, away * slope) == near_map | middle | far);
        // A hill does the same, but not in the afternoon. The shader looks into the middle map for the smallest one too.
        assert!(flags_of_a(false, 18.0, away, away * slope) == middle | far && flags_of_a(false, 15.0, away, away * slope) == 0);
    }
    // Ground that is nowhere steeper than the sun's rays hides nothing.
    let sees_ground = |level: f64| {
        let mut viewer = viewer_of(&car());
        viewer.set_sky(18.0, tb_types::Weather::Dry);
        viewer.set_scenery(vec![Placed { mesh: Mesh(100), origin: ZERO, radius: 50.0, level, casts: false, flags: 0, when: When::Always }]);
        draw_of(&look(&mut viewer, &at_rest(), FRAME), Mesh(100)).map(|draw| draw.flags)
    };
    let level_of = |steeper: f64| (steeper * slope).atan().cos();
    assert!(sees_ground(level_of(1.05)) == Some(middle | far) && sees_ground(level_of(0.95)) == Some(0));
    // 2 m high, it throws a shadow of 11 m.
    assert!(flags_of(18.0, 700.0, 2.0) == 0 && flags_of(18.0, 200.0, 2.0) & near_map == 0);
    // The sun is down.
    assert!(flags_of(19.5, 20.0, 1.0) == 0);
    let mut viewer = viewer_of(&car());
    viewer.set_sky(19.5, tb_types::Weather::Dry);
    let light = look(&mut viewer, &at_rest(), FRAME).camera.light;
    assert!(light.maps == [[0.0; 16]; Light::MAPS] && light.sun_colour == [0.0; 3]);
}

/// The shader takes the smallest map that has a place, so that one has to have all that shades it.
#[test]
fn a_map_has_all_shadows_on_the_ground_that_it_shows() {
    for hour in [7.0, 15.0, 18.0, 18.6] {
        let sun = day::sun_at(hour);
        // Towards the sun, where a map ends first.
        let level = vec3(sun.x, sun.y, 0.0).normalized_or(UP);
        let mut snapshot = at_rest();
        snapshot.body.orientation = Quat::about(UP, level.y.atan2(level.x));
        let mut shown = [0; 3];
        for step in 1..60 {
            let ground = level * (5.0 * step as f64);
            let mut viewer = viewer_of(&car());
            viewer.set_sky(hour, tb_types::Weather::Dry);
            let origin = ground + sun * (12.0 / sun.z);
            viewer.set_scenery(vec![Placed { mesh: Mesh(100), origin, radius: 1.0, level: 0.0, casts: true, flags: 0, when: When::Always }]);
            let picture = look(&mut viewer, &snapshot, FRAME);
            let flags = draw_of(&picture, Mesh(100)).map_or(0, |draw| draw.flags);
            let place = ground - viewer.eye().unwrap();
            for map in 0..3 {
                let columns = picture.camera.light.maps[map];
                let part = |row: usize| {
                    let [x, y, z, rest] = [0, 4, 8, 12].map(|column| f64::from(columns[column + row]));
                    x * place.x + y * place.y + z * place.z + rest
                };
                // As `within` in light.glsl.
                if part(0).abs() < 0.98 && part(1).abs() < 0.98 && (sun.z >= 0.4226 || (2.0 * part(2) - 1.0).abs() < 0.98) {
                    shown[map] += 1;
                    assert!(flags & Draw::MAPS[map] != 0, "{hour}: {ground:?} in map {map}");
                }
            }
        }
        assert!(shown.iter().all(|count| *count > 0), "{hour}: {shown:?}");
        // The player's car is in the smallest map alone. That shows the end of its shadow, also if the car is as far from the
        // map's middle as it may be.
        let mut viewer = viewer_of(&car());
        viewer.set_sky(hour, tb_types::Weather::Dry);
        let picture = look(&mut viewer, &snapshot, FRAME);
        let end = level * (-Shadows::BOTH - 1.1 * vec3(sun.x, sun.y, 0.0).length() / sun.z);
        let depth = within(&picture.camera.light.maps[0], viewer.eye().unwrap(), end).z;
        // Full weight in `within`.
        assert!((2.0 * depth - 1.0).abs() < 0.98 - 0.125, "{hour}: {depth}");
    }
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
    viewer.set_shot(Some(Shot::Beside { eye: vec3(160.0, 10.0, 9.0), other: None }));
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
