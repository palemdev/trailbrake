//! Other cars beside the player's.

use super::light::within;
use super::world::{draw_of, eye_of, on_scenery};
use super::*;

pub(super) const OTHER_BODY: Mesh = Mesh(61);
pub(super) const OTHER_GLASS: Mesh = Mesh(62);
const BLUE: [f32; 3] = [0.1, 0.2, 0.5];

/// A viewer that shows the others in shapes of their own, and the player's car at x = 0.
pub(super) fn stage() -> (Viewer, Snapshot) {
    let mut viewer = on_scenery();
    let CarShapes { pieces, places } = meshes_of(&car());
    let other = |(part, mesh): (Part, Mesh)| match part {
        Part::Body => (part, OTHER_BODY),
        Part::Glass => (part, OTHER_GLASS),
        _ => (part, mesh),
    };
    let mut pieces: Vec<(Part, Mesh)> = pieces.into_iter().map(other).collect();
    // The generated car has it in its body.
    pieces.push((Part::Cabin, CABIN));
    viewer.set_other_shapes(CarShapes { pieces, places });
    (viewer, moved(&at_rest(), vec3(0.0, 0.0, 7.0)))
}

pub(super) fn at(own: &Snapshot, x: f64, y: f64) -> Other {
    let latest = Snapshot { epoch: 70, ..moved(own, vec3(x, y, 0.0)) };
    Other { previous: latest, latest, solid: 1.0, livery: plain(BLUE) }
}

pub(super) fn count(picture: &Picture, mesh: Mesh) -> usize {
    picture.draws.iter().filter(|draw| draw.mesh == mesh).count()
}

#[test]
fn others_stand_where_they_are_and_change_nothing_else() {
    let (mut viewer, own) = stage();
    let alone = look(&mut viewer, &own, FRAME);
    viewer.set_others([at(&own, 20.0, 3.0), at(&own, 40.0, -3.0)]);
    let picture = look(&mut viewer, &own, 0.0);
    let eye = eye_of(&picture, &own);
    let bodies: Vec<&Draw> = picture.draws.iter().filter(|draw| draw.mesh == OTHER_BODY).collect();
    assert!(bodies.len() == 2 && is_finite(&picture));
    // The nearest one first, since it may hide the other.
    assert!(are_near(place_of(bodies[0]), vec3(20.0, 3.0, 7.5) - eye, 1e-5));
    assert!(are_near(place_of(bodies[1]), vec3(40.0, -3.0, 7.5) - eye, 1e-5));
    assert!(bodies.iter().all(|draw| draw.tint == WHITE && draw.flags & (Draw::GHOST | Draw::UNSEEN) == 0));
    // Without them, it is the picture from before.
    viewer.set_others([]);
    let again = look(&mut viewer, &own, 0.0);
    assert!(again.draws.len() == alone.draws.len() && count(&again, OTHER_BODY) == 0);
    let of_own = |picture: &Picture| draw_of(picture, BODY_MESH).map(|draw| (draw.transform, draw.flags));
    assert!(of_own(&again) == of_own(&picture));
}

/// The player's share goes with their snapshots, but their epochs are their own.
#[test]
fn others_move_between_their_ticks_but_never_slide_across_an_epoch() {
    let (mut viewer, own) = stage();
    let mut other = at(&own, 20.0, 0.0);
    other.previous = moved(&other.latest, vec3(-1.0, 0.0, 0.0));
    let x = |viewer: &mut Viewer, other: &Other, share: f64| {
        viewer.set_others([other.clone()]);
        let picture = viewer.look(&own, &own, share, 0.0, SIZE);
        place_of(draw_of(&picture, OTHER_BODY).unwrap()).x + eye_of(&picture, &own).x
    };
    assert!(near(x(&mut viewer, &other, 0.25), 19.25, 1e-4) && near(x(&mut viewer, &other, 1.0), 20.0, 1e-4));
    other.previous.epoch = 69;
    assert!(near(x(&mut viewer, &other, 0.25), 20.0, 1e-4));
}

/// The smallest map goes with the player's car and has 8 m to each side. Whoever is further away is in the larger ones.
#[test]
fn others_throw_shadows_into_the_maps_that_they_reach() {
    let (mut viewer, own) = stage();
    let flags = |viewer: &mut Viewer, x: f64, y: f64| {
        viewer.set_others([at(&own, x, y)]);
        let picture = look(viewer, &own, 0.0);
        draw_of(&picture, OTHER_BODY).map(|draw| draw.flags)
    };
    let [near, middle, far, _] = Draw::MAPS;
    assert!(flags(&mut viewer, 3.0, 3.0) == Some(near | middle | far));
    assert!(flags(&mut viewer, 30.0, 0.0) == Some(middle | far));
    assert!(flags(&mut viewer, 150.0, 0.0) == Some(far));
    // Its middle is outside of the smallest map here, but its nose isn't. A bit further, nothing of it is inside.
    let reach = |viewer: &mut Viewer, y: f64| flags(viewer, 0.0, y).unwrap() & near != 0;
    let edge = (0..200).map(|i| 0.1 * i as f64).find(|&y| !reach(&mut viewer, y)).unwrap();
    assert!(edge > 14.0, "{edge}");
    // Beside the picture, only its shadow is left. Further away, or if that doesn't fall into the picture either,
    // nothing is.
    let behind = flags(&mut viewer, 5.0, 16.0).unwrap();
    assert!(behind & Draw::UNSEEN != 0 && behind & middle != 0);
    assert!(flags(&mut viewer, -900.0, 0.0).is_none() && flags(&mut viewer, -15.0, -10.0).is_none());
    viewer.set_others([at(&own, 5.0, 16.0)]);
    let picture = look(&mut viewer, &own, 0.0);
    assert!(count(&picture, OTHER_GLASS) == 0 && count(&picture, LAMPS) + count(&picture, DARK_LAMPS) == 0);
}

/// The low quality is for slow graphics cards, which take long to draw a field of cars into the shadow maps.
#[test]
fn at_the_low_quality_only_the_body_of_others_throws_a_shadow() {
    let (mut viewer, own) = stage();
    let maps = Draw::MAPS[0] | Draw::MAPS[1] | Draw::MAPS[2];
    let mut drawn = |quality: Quality, x: f64, y: f64| {
        viewer.set_quality(quality);
        viewer.set_others([]);
        let alone = look(&mut viewer, &own, 0.0).draws;
        viewer.set_others([at(&own, x, y)]);
        let all = look(&mut viewer, &own, 0.0).draws;
        let throwing = |draws: &[Draw]| draws.iter().filter(|draw| draw.flags & maps != 0).count();
        (all.len() - alone.len(), throwing(&all) - throwing(&alone))
    };
    // Its body is two parts, one of them the paint. All is seen ahead, and beside the picture there are only shadows.
    let (usual, low) = (drawn(Quality::Medium, 20.0, 0.0), drawn(Quality::Low, 20.0, 0.0));
    assert!(usual.0 == low.0 && usual.1 > 5 && low.1 == 2, "{usual:?} {low:?}");
    let (usual, low) = (drawn(Quality::Medium, 5.0, 16.0), drawn(Quality::Low, 5.0, 16.0));
    assert!(usual.0 > 5 && usual.0 == usual.1 && low == (2, 2), "{usual:?} {low:?}");
}

/// All that one sees through comes last, and the nearer the later.
#[test]
fn glass_goes_from_the_furthest_car_to_the_nearest() {
    for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
        let (mut viewer, own) = stage();
        // The chase camera is behind the player's car, and the first of these is between them.
        let cars = [at(&own, -3.0, 0.0), at(&own, 20.0, 0.0), at(&own, 40.0, 0.0)];
        viewer.set_others(order.map(|i| cars[i].clone()));
        let picture = look(&mut viewer, &own, FRAME);
        let eye = eye_of(&picture, &own);
        let first = picture.draws.iter().position(|draw| draw.flags == Draw::GLASS).unwrap();
        let glass = &picture.draws[first..];
        assert!(glass.iter().all(|draw| draw.flags == Draw::GLASS));
        let places: Vec<f64> = glass.iter().map(|draw| (place_of(draw) + eye).x.round()).collect();
        assert!(places == [40.0, 20.0, 0.0, -3.0], "{places:?}");
        assert!(glass[2].mesh == WINDSCREEN);
    }
}

#[test]
fn whoever_fades_is_seen_through_and_then_gone() {
    let (mut viewer, own) = stage();
    viewer.set_others([Other { solid: 0.3, ..at(&own, 20.0, 0.0) }, at(&own, 30.0, 0.0)]);
    let picture = look(&mut viewer, &own, FRAME);
    let bodies: Vec<&Draw> = picture.draws.iter().filter(|draw| draw.mesh == OTHER_BODY).collect();
    assert!(bodies.len() == 2 && bodies[0].flags & Draw::GHOST == 0);
    assert!(bodies[1].flags == Draw::GHOST && bodies[1].tint == [1.0, 1.0, 1.0, 0.3]);
    // Only the solid one has glass, and nothing solid comes after the first that one sees through.
    assert!(count(&picture, OTHER_GLASS) == 1);
    let first = picture.draws.iter().position(|draw| draw.flags & (Draw::GHOST | Draw::GLASS) != 0).unwrap();
    assert!(picture.draws[first..].iter().all(|draw| draw.flags & (Draw::GHOST | Draw::GLASS) != 0));
    // It throws no shadow, so nothing of it is left behind the camera. More than solid is solid.
    viewer.set_others([Other { solid: 0.3, ..at(&own, -15.0, 0.0) }]);
    assert!(count(&look(&mut viewer, &own, FRAME), OTHER_BODY) == 0);
    viewer.set_others([Other { solid: 1.5, ..at(&own, 20.0, 0.0) }]);
    let picture = look(&mut viewer, &own, FRAME);
    assert!(count(&picture, OTHER_BODY) == 1 && count(&picture, OTHER_GLASS) == 1);
    for solid in [0.0, -1.0, f64::NAN] {
        viewer.set_others([Other { solid, ..at(&own, 20.0, 0.0) }]);
        assert!(count(&look(&mut viewer, &own, FRAME), OTHER_BODY) == 0);
    }
}

/// The player's car and the three nearest others have one. The last fades before another car takes its place.
#[test]
fn the_nearest_cars_have_dark_places_below_them() {
    let (mut viewer, own) = stage();
    let mut places = |xs: &[f64]| {
        viewer.set_others(xs.iter().map(|x| at(&own, *x, 3.0)).collect::<Vec<_>>());
        let picture = look(&mut viewer, &own, 0.0);
        let (eye, light) = (eye_of(&picture, &own), picture.camera.light);
        let strengths = light.car_sizes.map(|size| size[2] / light.car_sizes[0][2]);
        for (matrix, x) in light.cars.iter().zip([0.0].iter().chain(xs)) {
            let y = if *x == 0.0 { 0.0 } else { 3.0 };
            let below = within(matrix, eye, own.body.position + vec3(*x, y, 0.0));
            assert!(xs.len() > 3 || (below.x.abs() < 0.1 && near(below.y, 0.0, 1e-4)), "{below:?}");
        }
        strengths
    };
    assert!(places(&[]) == [1.0, 0.0, 0.0, 0.0]);
    assert!(places(&[10.0, 20.0]) == [1.0, 1.0, 1.0, 0.0]);
    assert!(places(&[10.0, 20.0, 30.0]) == [1.0; 4]);
    assert!(places(&[50.0, 10.0, 20.0, 30.0]) == [1.0; 4]);
    let [.., last] = places(&[31.0, 10.0, 20.0, 30.0]);
    assert!(last > 0.3 && last < 0.7, "{last}");
    assert!(places(&[30.0, 10.0, 20.0, 30.0])[3] == 0.0);
    // Whom one sees through has none.
    viewer.set_others([Other { solid: 0.9, ..at(&own, 10.0, 0.0) }]);
    assert!(look(&mut viewer, &own, 0.0).camera.light.car_sizes[1][2] == 0.0);
}

/// The livery's shapes are white, so the tint is the colour.
#[test]
fn each_has_its_own_colour() {
    let (mut viewer, own) = stage();
    let red = [0.6, 0.0, 0.1];
    viewer.set_others([at(&own, 20.0, 0.0), Other { livery: plain(red), ..at(&own, 30.0, 0.0) }]);
    let picture = look(&mut viewer, &own, FRAME);
    let tints = |mesh: Mesh| -> Vec<[f32; 4]> {
        picture.draws.iter().filter(|draw| draw.mesh == mesh).map(|draw| draw.tint).collect()
    };
    let solid = |[red, green, blue]: [f32; 3]| [red, green, blue, 1.0];
    // The player's, and then the nearest one first.
    assert!(tints(LIVERY) == [solid([0.78, 0.245, 0.007]), solid(BLUE), solid(red)]);
    assert!(tints(BODY_MESH) == [WHITE] && tints(OTHER_BODY) == [WHITE; 2] && tints(DRIVER) == [WHITE; 3]);
    // One that fades in has its colour too.
    viewer.set_others([Other { solid: 0.5, ..at(&own, 20.0, 0.0) }]);
    let picture = look(&mut viewer, &own, 0.0);
    let own = picture.draws.iter().rev().find(|draw| draw.mesh == LIVERY).unwrap();
    assert!(own.tint == [BLUE[0], BLUE[1], BLUE[2], 0.5]);
}

#[test]
fn the_car_in_the_middle_may_be_somebody_elses() {
    let (mut viewer, own) = stage();
    let mut tint = |livery: Livery| {
        viewer.set_livery(livery);
        let picture = look(&mut viewer, &own, FRAME);
        picture.draws.iter().find(|draw| draw.mesh == LIVERY).map(|draw| draw.tint)
    };
    assert!(tint(plain(BLUE)) == Some([BLUE[0], BLUE[1], BLUE[2], 1.0]));
    assert!(tint(usual()) == Some([0.78, 0.245, 0.007, 1.0]));
}

/// The graphics card draws a row of the same mesh at once.
#[test]
fn the_same_parts_stand_in_a_row() {
    let (mut viewer, own) = stage();
    viewer.set_others([10.0, 15.0, 20.0, 25.0, 30.0].map(|x| at(&own, x, 0.0)));
    let picture = look(&mut viewer, &own, FRAME);
    let start = picture.draws.iter().position(|draw| draw.mesh == OTHER_BODY).unwrap();
    assert!(picture.draws[start..start + 5].iter().all(|draw| draw.mesh == OTHER_BODY));
    for mesh in [CABIN, DRIVER, WHEELS[0], CALIPERS[1]] {
        let places: Vec<usize> = (start..picture.draws.len()).filter(|i| picture.draws[*i].mesh == mesh).collect();
        assert!(places.len() >= 5 && places[places.len() - 1] - places[0] == places.len() - 1);
    }
}

#[test]
fn far_cars_have_fewer_parts() {
    let (mut viewer, own) = stage();
    let alone = look(&mut viewer, &own, FRAME);
    let eye = eye_of(&alone, &own);
    for (distance, has_all) in [(39.0, true), (41.0, false)] {
        for solid in [1.0, 0.5] {
            viewer.set_others([Other { solid, ..at(&own, eye.x + distance, eye.y) }]);
            let picture = look(&mut viewer, &own, 0.0);
            let added = |mesh: Mesh| count(&picture, mesh) - count(&alone, mesh);
            for mesh in [CABIN, STEERING_WHEEL] {
                assert!(added(mesh) == if has_all { 1 } else { 0 });
            }
            assert!(added(CALIPERS[0]) == if has_all { 2 } else { 0 });
            assert!(added(OTHER_BODY) == 1 && added(LIVERY) == 1 && added(DRIVER) == 1 && added(WHEELS[0]) == 2);
        }
    }
}

/// What a car's own colour is drawn on has left the other shapes, and nothing else has changed.
#[test]
fn a_split_car_is_whole() {
    let triangles = |shape: &Shape| shape.indices.len() / 3;
    let old = super::super::body::shape(&car());
    let paint = super::super::body::livery();
    let (body, livery) = (shape_of(&car(), Part::Body), shape_of(&car(), Part::Livery(0)));
    assert!(triangles(&body) + triangles(&livery) == triangles(&old) && triangles(&livery) > 100);
    assert!(body.vertices.len() + livery.vertices.len() == old.vertices.len());
    assert!(livery.vertices.iter().all(|vertex| vertex.colour == [1.0; 3]));
    assert!(body.vertices.iter().all(|vertex| vertex.colour != paint));
    // Every corner of the old shape is in one of the new ones, at the same place.
    let mut of_body = body.indices.iter().map(|index| body.vertices[*index as usize]);
    let mut of_livery = livery.indices.iter().map(|index| livery.vertices[*index as usize]);
    for index in &old.indices {
        let was = old.vertices[*index as usize];
        let is = if was.colour == paint { of_livery.next() } else { of_body.next() }.unwrap();
        assert!((is.position, is.packed_normal, is.surface) == (was.position, was.packed_normal, was.surface));
    }
}

/// Each zone has a shape and a colour of its own, whoever's car it is.
#[test]
fn every_zone_of_the_paint_has_its_colour() {
    let zone = |zone: usize| Mesh(70 + zone as i32);
    let livery = |first: f32| -> Livery { std::array::from_fn(|i| [first, 0.1 * i as f32, 0.5]) };
    let mut shapes = meshes_of(&car());
    shapes.pieces.retain(|(part, _)| !matches!(part, Part::Livery(_)));
    shapes.pieces.extend((0..ZONES).map(|i| (Part::Livery(i as u8), zone(i))));
    let mut viewer = on_scenery();
    let own = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    (viewer.shapes, viewer.other_shapes) = (shapes.clone(), shapes);
    viewer.set_livery(livery(0.9));
    viewer.set_ghost(Some(Ghost { car: moved(&own, vec3(9.0, 0.0, 0.0)), solid: 0.5 }));
    viewer.set_others([Other { livery: livery(0.2), ..at(&own, 20.0, 3.0) }]);
    let picture = look(&mut viewer, &own, FRAME);
    for i in 0..ZONES {
        let mut tints: Vec<[f32; 4]> = picture.draws.iter().filter(|draw| draw.mesh == zone(i)).map(|draw| draw.tint).collect();
        tints.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let of = |first: f32, solid: f32| [first, 0.1 * i as f32, 0.5, solid];
        assert!(tints == [of(0.2, 1.0), of(0.9, 0.5), of(0.9, 1.0)], "{i}: {tints:?}");
    }
}

/// Marks on the road lie below all that one sees through. Smoke comes from the furthest to the nearest, and what is behind
/// another car comes before its glass.
#[test]
fn smoke_and_marks_are_in_the_right_order() {
    let (mut viewer, own) = stage();
    let ahead = at(&own, 20.0, 1.0);
    let effects = effects::Effects::as_if_braking(&car(), &own, [(1, &ahead.latest)]);
    viewer.set_effects(&effects);
    viewer.set_others([ahead]);
    let dash = crate::Dash { position: own.body.position, forward: FORWARD, normal: UP, heat: 0.0, solid: 0.1 };
    viewer.set_dashes(vec![dash]);
    let picture = look(&mut viewer, &own, FRAME);
    let places = |mesh: Mesh| -> Vec<usize> { (0..picture.draws.len()).filter(|i| picture.draws[*i].mesh == mesh).collect() };
    let (puffs, marks, glass) = (places(WORLD.puff), places(WORLD.mark), places(OTHER_GLASS)[0]);
    assert!(puffs.len() > 40 && marks.len() > 20 && marks[marks.len() - 1] < puffs[0].min(glass));
    // A dash of the line hides all that comes later and lies below it, however faint it is.
    assert!(marks[marks.len() - 1] < places(WORLD.dash)[0]);
    assert!(puffs.iter().chain(&marks).all(|i| picture.draws[*i].flags == Draw::GLASS));
    let far = |i: usize| place_of(&picture.draws[i]).length();
    assert!(puffs.windows(2).all(|pair| far(pair[0]) >= far(pair[1]) - 1e-4));
    assert!(puffs.iter().all(|i| (*i < glass) == (far(*i) >= far(glass))));
}

/// Smoke before the ghost hides it, and smoke behind it doesn't.
#[test]
fn a_ghost_stands_in_the_smoke_and_not_before_it() {
    let (mut viewer, own) = stage();
    let (ahead, ghost) = (at(&own, 30.0, 1.0), moved(&own, vec3(15.0, 0.0, 0.0)));
    viewer.set_effects(&effects::Effects::as_if_braking(&car(), &own, [(1, &ahead.latest)]));
    viewer.set_others([ahead]);
    viewer.set_ghost(Some(Ghost { car: ghost, solid: 0.5 }));
    let picture = look(&mut viewer, &own, FRAME);
    let all = |is: &dyn Fn(&Draw) -> bool| -> Vec<usize> { (0..picture.draws.len()).filter(|i| is(&picture.draws[*i])).collect() };
    let ghosts = all(&|draw| draw.flags & Draw::GHOST != 0);
    let puffs = all(&|draw| draw.mesh == WORLD.puff);
    let far = (ghost.body.position - viewer.eye().unwrap()).length();
    let is_beyond = |i: &usize| place_of(&picture.draws[*i]).length() >= far;
    assert!(puffs.iter().any(|i| is_beyond(i)) && !puffs.iter().all(|i| is_beyond(i)));
    assert!(puffs.iter().all(|i| (*i < ghosts[0]) == is_beyond(i)));
    // The other car's glass is behind it as well.
    assert!(all(&|draw| draw.mesh == OTHER_GLASS)[0] < ghosts[0]);
}

/// A long lens behind many cars has their smoke many deep, and all of it would take too long.
#[test]
fn smoke_that_lies_many_deep_has_fewer_and_denser_pieces() {
    let (mut viewer, own) = stage();
    let mut drawn = |count: usize| {
        let others: Vec<Other> = (0..count).map(|i| at(&own, 8.0 + 2.0 * i as f64, 1.0)).collect();
        let effects = effects::Effects::as_if_braking(&car(), &own, others.iter().enumerate().map(|(i, other)| (i, &other.latest)));
        viewer.set_effects(&effects);
        viewer.set_others(others.clone());
        let picture = look(&mut viewer, &own, FRAME);
        let puffs = || picture.draws.iter().filter(|draw| draw.mesh == WORLD.puff);
        let most = |of: fn(&Draw) -> f32| puffs().map(of).fold(0.0, f32::max);
        // Which pieces are left goes by the number that each one has by chance.
        (most(|draw| draw.tint[1]), most(|draw| draw.tint[3]))
    };
    let (few, many) = (drawn(0), drawn(11));
    assert!(few.0 > 0.9 && many.0 < 0.85);
    assert!(many.1 > few.1 && many.1 <= 1.0);
}
