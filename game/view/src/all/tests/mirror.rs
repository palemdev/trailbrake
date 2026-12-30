//! What is in the rear-view mirror, and where.

use super::light::within;
use super::others::{at, stage, OTHER_BODY, OTHER_GLASS};
use super::world::{draw_of, eye_of};
use super::*;

const PLACE: [u32; 4] = [700, 30, 480, 120];

/// The mirror's draws of a mesh.
fn mirrored(picture: &Picture, mesh: Mesh) -> Vec<&Draw> {
    picture.mirror_draws.iter().filter(|draw| draw.mesh == mesh).collect()
}

/// Where the middle of the only other car is in the mirror: right, down, and how far away.
fn seen(picture: &Picture) -> Option<(f64, f64, f64)> {
    let bodies = mirrored(picture, OTHER_BODY);
    assert!(bodies.len() < 2);
    bodies.first().map(|body| project(&picture.mirror.camera, place_of(body)))
}

#[test]
fn there_is_a_mirror_only_if_it_is_wanted() {
    let (mut viewer, own) = stage();
    viewer.set_others([at(&own, -10.0, 0.0)]);
    let without = look(&mut viewer, &own, FRAME);
    assert!(without.mirror.place == [0; 4] && without.mirror_draws.is_empty());
    viewer.set_mirror(Some(PLACE));
    let with = look(&mut viewer, &own, 0.0);
    assert!(with.mirror.place == PLACE && !with.mirror_draws.is_empty());
    // The picture itself has the same parts at the same places, and shadows that only the mirror shows.
    let shown: Vec<&Draw> = with.draws.iter().filter(|draw| draw.flags & Draw::UNSEEN == 0).collect();
    assert!(shown.len() == without.draws.len() && with.draws.len() > shown.len());
    assert!(with.camera.view_projection == without.camera.view_projection);
    assert!(shown.iter().zip(&without.draws).all(|(a, b)| (a.mesh, a.transform) == (b.mesh, b.transform)));
    viewer.set_mirror(None);
    assert!(look(&mut viewer, &own, 0.0).mirror_draws.is_empty());
    // Nothing is behind the car on the endless plane.
    let mut plane = viewer_of(&car());
    plane.set_mirror(Some(PLACE));
    assert!(look(&mut plane, &at_rest(), FRAME).mirror_draws.is_empty());
}

/// The sea's waves go by the time, also in the mirror. No drops are on it.
#[test]
fn waves_go_on_in_the_mirror() {
    let (mut viewer, own) = stage();
    viewer.set_mirror(Some(PLACE));
    let mut clocks = |tick: u64| {
        let picture = look(&mut viewer, &Snapshot { tick, ..own.clone() }, FRAME);
        [&picture.camera, &picture.mirror.camera].map(|camera| camera.light.rain[0])
    };
    let (before, after) = (clocks(1000), clocks(2000));
    assert!(before[0] == before[1] && after[0] == after[1]);
    assert!(before[0] < 0.0 && after[0] < before[0]);
}

/// On your left is on the left, wherever the car is headed, and what is ahead isn't in there.
#[test]
fn others_are_on_their_side_of_the_mirror() {
    for heading in [0.0, 1.0, 2.5, -2.0] {
        let (mut viewer, rest) = stage();
        viewer.set_mirror(Some(PLACE));
        let turn = Quat::about(UP, heading);
        let mut own = rest;
        own.body.orientation = turn;
        let mut place = |ahead: f64, left: f64| {
            let by = turn.rotate(vec3(ahead, left, 0.0));
            viewer.set_others([at(&own, by.x, by.y)]);
            seen(&look(&mut viewer, &own, FRAME))
        };
        let (left, down, far) = place(-20.0, 5.0).unwrap();
        // 30 degrees to each side fill it: 5 m aside of about 20 m.
        assert!(left < -0.35 && left > -0.55 && down.abs() < 0.5 && near(far, 20.0, 1.0), "{left} {down} {far}");
        let (right, same, _) = place(-20.0, -5.0).unwrap();
        assert!(near(right, -left, 1e-4) && near(same, down, 1e-4));
        let (middle, _, _) = place(-20.0, 0.0).unwrap();
        assert!(near(middle, 0.0, 1e-4));
        assert!(place(20.0, 3.0).is_none() && place(-5.0, 30.0).is_none());
    }
}

/// It leans with the body, and stays above the ground when the car lies on its roof.
#[test]
fn the_mirror_goes_with_the_body() {
    let (mut viewer, rest) = stage();
    viewer.set_mirror(Some(PLACE));
    let mut of = |orientation: Quat| {
        let mut own = rest;
        own.body.orientation = orientation;
        viewer.set_others([at(&rest, -20.0, 0.0)]);
        let picture = look(&mut viewer, &own, FRAME);
        assert!(is_finite(&picture) && picture.mirror.camera.view_projection.iter().all(|x| x.is_finite()));
        let sky = mirrored(&picture, WORLD.land);
        // The land is so far below the eye.
        assert!(sky.len() == 1);
        (seen(&picture), place_of(sky[0]).z)
    };
    let (level, height) = of(IDENTITY);
    // With the nose up, the mirror looks down, so what is behind goes up in it.
    let (climbing, _) = of(Quat::about(LEFT, -0.05));
    assert!(climbing.unwrap().1 < level.unwrap().1 - 0.2);
    // Upside down, it would be below the car's middle.
    let (_, upturned) = of(Quat::about(FORWARD, PI));
    assert!(upturned > height && upturned < -0.29, "{upturned} {height}");
}

#[test]
fn neither_the_car_itself_nor_the_ghost_is_in_it() {
    let (mut viewer, own) = stage();
    viewer.set_mirror(Some(PLACE));
    viewer.set_ghost(Some(Ghost { car: moved(&own, vec3(-12.0, 0.0, 0.0)), solid: 0.5 }));
    let empty = look(&mut viewer, &own, FRAME);
    for mesh in [BODY_MESH, WINDSCREEN, DRIVER, WHEELS[0], LIVERY] {
        assert!(mirrored(&empty, mesh).is_empty() && draw_of(&empty, mesh).is_some());
    }
    // The scenery, whose middle is ahead but which reaches to behind the car, the land, and the sky last.
    assert!(empty.mirror_draws.len() == 3 && mirrored(&empty, Mesh(50)).len() == 1);
    assert!(empty.mirror_draws[2].mesh == WORLD.sky);
    // Glass comes after that, and nothing throws a shadow again.
    viewer.set_others([at(&own, -10.0, 1.0), Other { solid: 0.4, ..at(&own, -30.0, 1.0) }]);
    let picture = look(&mut viewer, &own, 0.0);
    assert!(mirrored(&picture, OTHER_GLASS).len() == 1 && mirrored(&picture, OTHER_BODY).len() == 2);
    let sky = picture.mirror_draws.iter().position(|draw| draw.mesh == WORLD.sky).unwrap();
    for (i, draw) in picture.mirror_draws.iter().enumerate() {
        assert!(draw.flags == 0 || draw.flags == Draw::GHOST || draw.flags == Draw::GLASS);
        assert!((draw.flags != 0) == (i > sky));
    }
}

/// Everything is small in a mirror, so cars lose their cabin sooner. That goes by the mirror and not by the camera.
#[test]
fn cars_in_the_mirror_have_fewer_parts() {
    let (mut viewer, own) = stage();
    viewer.set_mirror(Some(PLACE));
    let eye = look(&mut viewer, &own, FRAME);
    let eye = own.body.position.x - place_of(draw_of(&eye, BODY_MESH).unwrap()).x;
    assert!(eye < -4.0);
    for (behind, count) in [(14.0, 1), (17.0, 0)] {
        viewer.set_others([at(&own, -behind, 0.0)]);
        let picture = look(&mut viewer, &own, 0.0);
        assert!(mirrored(&picture, OTHER_BODY).len() == 1 && mirrored(&picture, CABIN).len() == count);
    }
}

/// Both views read the same maps, each for its own place. The large one reaches 100 m back, and nearly 300 m ahead.
#[test]
fn shadows_behind_are_in_the_maps() {
    let (mut viewer, mut own) = stage();
    // Across the sun's rays, where the maps reach least.
    let turn = Quat::about(UP, 0.25 * PI);
    own.body.orientation = turn;
    let on_ground = |ahead: f64| own.body.position + turn.rotate(vec3(ahead, 0.0, 0.0)) - vec3(0.0, 0.0, 0.5);
    let by = turn.rotate(vec3(-80.0, 0.0, 0.0));
    viewer.set_others([at(&own, by.x, by.y)]);
    let far = Draw::MAPS[2];
    let thrown = |picture: &Picture| draw_of(picture, OTHER_BODY).map_or(0, |draw| draw.flags & far);
    assert!(thrown(&look(&mut viewer, &own, FRAME)) == 0);
    viewer.set_mirror(Some(PLACE));
    let picture = look(&mut viewer, &own, 0.0);
    assert!(thrown(&picture) == far);
    let eye = eye_of(&picture, &own);
    let mirror_eye = own.body.position + by - place_of(mirrored(&picture, OTHER_BODY)[0]);
    for map in 0..3 {
        for ahead in [-80.0, 3.0, 250.0] {
            let one = within(&picture.camera.light.maps[map], eye, on_ground(ahead));
            let two = within(&picture.mirror.camera.light.maps[map], mirror_eye, on_ground(ahead));
            assert!(are_near(one, two, 1e-4), "{one:?} {two:?}");
        }
    }
    for ahead in [-90.0, 280.0] {
        let place = within(&picture.camera.light.maps[2], eye, on_ground(ahead));
        assert!(place.x.abs() < 1.0 && place.y.abs() < 1.0, "{place:?}");
    }
}

#[test]
fn any_place_gives_a_finite_mirror() {
    let (mut viewer, own) = stage();
    viewer.set_others([at(&own, -10.0, 0.0), at(&own, -2.6, 0.0)]);
    for place in [[0; 4], [5, 5, 0, 9], [5, 5, 9, 0], [u32::MAX; 4], [0, 0, u32::MAX, 1], [0, 0, 1, u32::MAX]] {
        viewer.set_mirror(Some(place));
        let picture = look(&mut viewer, &own, FRAME);
        assert!(picture.mirror.place == place && picture.mirror.camera.view_projection.iter().all(|x| x.is_finite()));
        assert!(picture.mirror_draws.iter().all(|draw| draw.transform.iter().all(|x| x.is_finite())));
    }
}

/// Whoever watches from beside the track or from above has no use for a mirror.
#[test]
fn only_a_camera_on_the_car_wants_a_mirror() {
    let (mut viewer, _) = stage();
    assert!(viewer.is_on_car());
    viewer.set_shot(Some(Shot::Air { bearing: 0.0, other: None }));
    assert!(!viewer.is_on_car());
    viewer.set_shot(None);
    while viewer.angle() != Angle::Top {
        assert!(viewer.is_on_car());
        viewer.next_angle();
    }
    assert!(!viewer.is_on_car());
}
