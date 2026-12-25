//! What one sees through: a ghost and the windscreen.

use super::world::{eye_of, on_scenery};
use super::*;

fn is_ghost(draw: &Draw) -> bool {
    draw.flags & Draw::GHOST != 0
}

/// The car stands at x = 0 and points along x, and the ghost is so far ahead of it.
fn with_ghost(viewer: &mut Viewer, ahead: f64, solid: f64) -> (Snapshot, Picture) {
    let snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    let mut car = moved(&snapshot, vec3(ahead, 0.0, 0.0));
    car.epoch = 99;
    viewer.set_ghost(Some(Ghost { car, solid }));
    let picture = look(viewer, &snapshot, FRAME);
    (snapshot, picture)
}

#[test]
fn a_ghost_is_a_whole_car() {
    let mut viewer = on_scenery();
    let (snapshot, picture) = with_ghost(&mut viewer, 20.0, 0.4);
    let eye = eye_of(&picture, &snapshot);
    assert!(viewer.eye().is_some_and(|known| are_near(known, eye, 1e-4)));
    let ghost: Vec<&Draw> = picture.draws.iter().filter(|draw| is_ghost(draw)).collect();
    // The body, its livery, the wheels, their calipers, the driver and the steering wheel.
    assert!(ghost.len() == 12);
    for draw in &ghost {
        // It throws no shadow.
        let [red, green, blue] = if draw.mesh == LIVERY { [0.78, 0.245, 0.007] } else { [1.0; 3] };
        assert!(draw.flags == Draw::GHOST && draw.tint == [red, green, blue, 0.4]);
        assert!(draw.mesh != WINDSCREEN);
    }
    assert!(ghost[0].mesh == BODY_MESH && are_near(place_of(ghost[0]), vec3(20.0, 0.0, 7.5) - eye, 1e-5));
    assert!(ghost[1].mesh == WHEELS[0] && near(place_of(ghost[1]).x, 21.2 - eye.x, 0.05));
    // The player's own car stays as it is.
    let own = picture.draws.iter().filter(|draw| WHEELS.contains(&draw.mesh) && draw.flags == Draw::MAPS[0]).count();
    assert!(own == 4);
    assert!(is_finite(&picture));

    // It brakes by itself.
    let lamps = |picture: &Picture| picture.draws.iter().filter(|draw| draw.mesh == LAMPS).count();
    let mut car = snapshot;
    car.control.brake = 1.0;
    viewer.set_ghost(Some(Ghost { car, solid: 0.4 }));
    let picture = look(&mut viewer, &snapshot, FRAME);
    assert!(lamps(&picture) == 1 && picture.draws.iter().any(|draw| draw.mesh == LAMPS && is_ghost(draw)));

    for solid in [0.0, -1.0, f64::NAN] {
        let (_, picture) = with_ghost(&mut viewer, 20.0, solid);
        assert!(!picture.draws.iter().any(is_ghost));
    }
    let (_, picture) = with_ghost(&mut viewer, 20.0, 7.0);
    assert!(picture.draws.iter().filter(|draw| is_ghost(draw)).all(|draw| draw.tint[3] == 1.0));
    viewer.set_ghost(None);
    assert!(!look(&mut viewer, &snapshot, FRAME).draws.iter().any(is_ghost));
}

/// The backend draws them in the order of the list, and a ghost in more than one piece would show its insides.
#[test]
fn what_is_nearer_comes_later() {
    for angle in 0..4 {
        for (ahead, is_behind_glass) in [(20.0, true), (-3.0, false)] {
            let mut viewer = on_scenery();
            for _ in 0..angle {
                viewer.next_angle();
            }
            let (_, picture) = with_ghost(&mut viewer, ahead, 0.4);
            let first = picture.draws.iter().position(is_ghost);
            let last = picture.draws.iter().rposition(is_ghost);
            let glass = picture.draws.iter().position(|draw| draw.flags == Draw::GLASS);
            let (Some(first), Some(last), Some(glass)) = (first, last, glass) else { panic!() };
            assert!(last - first == 11);
            // From behind the car, and from its cockpit, whose driver has the ghost at their back.
            if angle == 0 || ahead > 0.0 {
                assert!((last < glass) == is_behind_glass);
            }
            // Nothing solid comes after them.
            assert!(picture.draws[first.min(glass)..].iter().all(|draw| draw.flags & (Draw::GHOST | Draw::GLASS) != 0));
        }
    }
}

#[test]
fn the_driver_looks_over_the_windscreen() {
    let shape = shape_of(&car(), Part::Glass);
    let ([back, right, low], [front, left, high]) = bounds(&shape);
    // From the ground, whose height is -0.5 here.
    assert!(high + 0.5 < cabin::EYES.z as f32 - 0.1 && high - low > 0.15 && low + 0.5 > 0.6);
    assert!(back > cabin::EYES.x as f32 + 0.4 && front < 1.2);
    assert!((left + right).abs() < 1e-5 && left > 0.5);
}
