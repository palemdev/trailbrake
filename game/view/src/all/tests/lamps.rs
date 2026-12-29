//! What shines at night.

use tb_types::Weather;
use tb_types::Light;

use super::others::{at, count, stage, OTHER_BODY};
use super::world::{draw_of, eye_of};
use super::*;

const NIGHT: f64 = 23.0;

/// The light with other cars at these places along x.
fn light_of(viewer: &mut Viewer, own: &Snapshot, xs: &[f64]) -> Light {
    viewer.set_others(xs.iter().map(|x| at(own, *x, 0.0)).collect::<Vec<_>>());
    look(viewer, own, 0.0).camera.light
}

#[test]
fn no_lamp_shines_by_day() {
    let (mut viewer, own) = stage();
    viewer.set_pools(Some(Pools { corner: [0.0, 0.0], width: 100.0, colour: [1.0; 3] }));
    for hour in [8.0, 13.0, 15.0, 18.0] {
        viewer.set_sky(hour, Weather::Dry);
        let light = light_of(&mut viewer, &own, &[20.0, -40.0]);
        assert!(light.lamps == [0.0; 4] && light.pools == [0.0; 3] && light.shine == 0.0 && light.stars == 0.0);
        // Whoever is behind the camera costs nothing then.
        assert!(count(&look(&mut viewer, &own, 0.0), OTHER_BODY) == 1 && light.car_sizes[2][2] == 0.0);
    }
}

#[test]
fn the_quality_says_how_many_cars_light_the_road() {
    let (mut viewer, own) = stage();
    viewer.set_sky(NIGHT, Weather::Dry);
    for (quality, count) in [(Quality::Low, 1), (Quality::Medium, 2), (Quality::High, 4)] {
        viewer.set_quality(quality);
        let lamps = light_of(&mut viewer, &own, &[60.0, -30.0, 90.0, 120.0, 150.0]).lamps;
        assert!(lamps[0] > 0.0 && lamps.iter().enumerate().all(|(i, &lamp)| lamp == if i < count { lamps[0] } else { 0.0 }), "{lamps:?}");
    }
    // One behind the camera lights what it sees, unless it is see-through. Further away than any lamp reaches, nobody does.
    let light = light_of(&mut viewer, &own, &[-30.0]);
    assert!(light.lamps[1] == light.lamps[0]);
    viewer.set_others([Other { solid: 0.5, ..at(&own, -30.0, 0.0) }]);
    let picture = look(&mut viewer, &own, 0.0);
    assert!(picture.camera.light.lamps[1] == 0.0 && count(&picture, OTHER_BODY) == 0);
    assert!(light_of(&mut viewer, &own, &[-260.0]).car_sizes[1][2] == 0.0);
}

/// Where two cars change places as the nearest one, neither has any light.
#[test]
fn no_headlamps_go_out_at_once() {
    let (mut viewer, own) = stage();
    viewer.set_sky(NIGHT, Weather::Dry);
    for (quality, nearer) in [(Quality::Medium, &[][..]), (Quality::High, &[10.0, 15.0][..])] {
        viewer.set_quality(quality);
        let mut last = |x: f64| {
            let lamps = light_of(&mut viewer, &own, &[nearer, &[40.0, x]].concat()).lamps;
            lamps[1 + nearer.len()] / lamps[0]
        };
        let shares = [30.0, 35.0, 39.99, 40.01, 45.0, 50.0].map(&mut last);
        for (share, wanted) in shares.into_iter().zip([1.0, 0.5, 0.0, 0.0, 0.5, 1.0]) {
            assert!((share - wanted).abs() < 0.01, "{shares:?}");
        }
    }
}

#[test]
fn tail_lamps_are_weaker_than_brake_lamps() {
    let (mut viewer, mut own) = stage();
    let mut bright = |hour: f64, brake: f64| {
        viewer.set_sky(hour, Weather::Dry);
        own.control.brake = brake;
        draw_of(&look(&mut viewer, &own, 0.0), LAMPS).map(|draw| draw.tint[0])
    };
    let (tail, brake) = (bright(NIGHT, 0.0).unwrap(), bright(NIGHT, 1.0).unwrap());
    assert!(tail > 0.05 && brake > 4.0 * tail);
    assert!(bright(15.0, 0.0).is_none() && bright(15.0, 1.0) == Some(brake));
}

#[test]
fn the_pools_stay_where_they_are_in_the_world() {
    let (mut viewer, own) = stage();
    viewer.set_sky(NIGHT, Weather::Dry);
    assert!(look(&mut viewer, &own, 0.0).camera.light.pools == [0.0; 3]);
    viewer.set_pools(Some(Pools { corner: [100.0, -50.0], width: 500.0, colour: [1.0, 0.5, 0.25] }));
    for by in [ZERO, vec3(37.0, 11.0, 0.0)] {
        let own = moved(&own, by);
        let picture = look(&mut viewer, &own, 0.0);
        let (eye, light) = (eye_of(&picture, &own), picture.camera.light);
        assert!(near(light.pool_place[0] as f64 + eye.x, 100.0, 1e-4) && near(light.pool_place[1] as f64 + eye.y, -50.0, 1e-4));
        assert!(near(light.pool_place[2] as f64 * 500.0, 1.0, 1e-6));
        assert!(light.pools[0] > 0.0 && light.pools[0] == 2.0 * light.pools[1]);
    }
}

/// Otherwise the lamps of a car behind would light the driver's own dashboard through the seats.
#[test]
fn only_the_cockpit_is_inside() {
    let (mut viewer, own) = stage();
    viewer.set_sky(NIGHT, Weather::Dry);
    for _ in 0..4 {
        let light = look(&mut viewer, &own, 0.0).camera.light;
        assert!(light.inside == if viewer.angle() == Angle::Cockpit { 1.0 } else { 0.0 });
        viewer.next_angle();
    }
}
