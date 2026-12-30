//! What the picture of a wet road takes from the simulation, and rain tyres.

use super::*;
use tb_types::{Vertex, Weather};

use super::others::{at, stage};

#[test]
fn the_nearest_pools_come_first() {
    let all: Vec<Puddle> =
        (0..12).map(|i| Puddle { middle: vec3(100.0 * i as f64, 0.0, 0.0), on_road: [100.0 * i as f64 + 5.0, -1.0, 8.0, 1.5], depth: 2.0 + i as f64 }).collect();
    let (places, depths) = water::nearest(&all, vec3(610.0, 3.0, 1.0));
    assert!(places[0] == [605.0, -1.0, 8.0, 1.5] && depths[0] == 8.0 && depths[1] == 9.0 && depths[2] == 7.0);
    assert!(depths.iter().all(|depth| *depth > 0.0));
    // The shader stops at the first one without any depth.
    let (_, depths) = water::nearest(&all[..2], ZERO);
    assert!(depths[..3] == [2.0, 3.0, 0.0]);
}

/// A triangle across the end of the count would show all the blocks around the tyre at once.
#[test]
fn only_racing_tyres_have_a_tread_and_it_goes_evenly_around() {
    let (road, racing) = (shape_of(&car(), Part::Wheels(FRONT)), shape_of(&racing_car(), Part::Wheels(FRONT)));
    assert!(road.vertices.iter().all(|vertex| vertex.place == [0.0, 0.0]));
    let is_rubber = |vertex: &Vertex| vertex.surface & 0xff == tb_types::Material::Rubber as u32;
    assert!(racing.vertices.iter().all(|vertex| (vertex.place[1] >= 1.0) == is_rubber(vertex)));
    let mut widest = 0.0f32;
    for corners in racing.indices.chunks_exact(3) {
        let places = [0, 1, 2].map(|i| racing.vertices[corners[i] as usize].place[0]);
        widest = widest.max(places.iter().fold(0.0, |most, a| places.iter().fold(most, |most, b| most.max((a - b).abs()))));
    }
    assert!(widest > 0.5 && widest < 3.0, "{widest}");
}

/// Spray and the hiss of the tyres go by it, as the wheels' grip goes by the track's own.
#[test]
fn a_car_in_a_pool_is_in_deeper_water() {
    let pool = Puddle { middle: ZERO, on_road: [500.0, -1.0, 8.0, 1.5], depth: 2.0 };
    let under = |weather: Weather, distance: f64, offset: f64| {
        water_under(weather, &[pool], &Snapshot { place: Some(tb_types::TrackPoint { distance, offset }), ..at_rest() })
    };
    assert!(under(Weather::Rain, 500.0, -1.0) == 2.5 && under(Weather::Rain, 509.0, -1.0) == 0.5 && under(Weather::Rain, 500.0, 0.6) == 0.5);
    let edge = under(Weather::Rain, 504.0, -1.0);
    assert!(edge > 1.5 && edge < 1.7, "{edge}");
    assert!(under(Weather::Dry, 500.0, -1.0) == 0.0 && water_under(Weather::Damp, &[pool], &at_rest()) == 0.1);
}

/// The middles of all drops that a picture shows, from the eye, and the way that they go.
fn drops(picture: &Picture) -> Vec<(Vec3, Vec3)> {
    let shape = world().rain;
    let mut all = Vec::new();
    for draw in picture.draws.iter().filter(|draw| draw.mesh == WORLD.rain) {
        let to = |[x, y, z]: [f32; 3]| {
            let part = |row: usize| (0..3).map(|i| draw.transform[4 * i + row] as f64 * [x, y, z][i] as f64).sum::<f64>() + draw.transform[12 + row] as f64;
            vec3(part(0), part(1), part(2))
        };
        for corners in shape.vertices.chunks_exact(4) {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| to(corners[i].position));
            all.push(((a + b + c + d) * 0.25, d - a));
        }
    }
    all
}

/// However fast the car goes: none in a closed cabin, none before the eyes of whoever wears a headset.
#[test]
fn no_drop_falls_near_the_eye() {
    let (mut viewer, own) = stage();
    viewer.set_sky(15.0, Weather::Rain);
    viewer.next_angle();
    for speed in [0.0, 3.0, 9.0, 25.0, 80.0] {
        let mut now = own;
        now.body.velocity = vec3(speed, 0.0, 0.0);
        let drops = drops(&look(&mut viewer, &now, 0.0));
        assert!(drops.len() > 10_000);
        for (middle, way) in &drops {
            // The whole line, and not only its middle.
            assert!((*middle - *way * 0.5).length() > 1.7 && (*middle + *way * 0.5).length() > 1.7, "{speed}: {middle:?}");
            // From the eyes of a GT3 car's driver to its doors, its roof and floor, and as far ahead and back as the cabin goes.
            let Vec3 { x, y, z } = *middle;
            assert!(!(x.abs() < 1.2 && y > -0.6 && y < 1.35 && z > -0.9 && z < 0.3), "{speed}: {middle:?}");
        }
        // They come towards the car, and all around it there are some.
        let way = drops[0].1.normalized_or(UP);
        assert!((way - vec3(-speed, 0.0, -9.0).normalized_or(UP)).length() < 1e-3);
        for side in [vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0), LEFT, -LEFT] {
            assert!(drops.iter().filter(|(middle, _)| middle.dot(side) > 2.0 && middle.length() < 12.0).count() > 100);
        }
    }
    // It rains as much in a headset, and no nearer.
    let thick = |picture: &Picture| picture.draws.iter().find(|draw| draw.mesh == WORLD.rain).map(|draw| draw.tint[3]);
    let usual = thick(&look(&mut viewer, &own, 0.0));
    viewer.set_head(Some(super::headset::STRAIGHT));
    let worn = viewer.look(&own, &own, 1.0, FRAME, PANE);
    assert!(usual.is_some() && thick(&worn) == usual);
    assert!(drops(&worn).iter().all(|(middle, _)| middle.length() > 1.7));
}

#[test]
fn it_rains_only_in_the_rain_and_goes_by_the_time_of_the_drive() {
    let (mut viewer, own) = stage();
    for (weather, count) in [(Weather::Dry, 0), (Weather::Damp, 0), (Weather::Rain, 3)] {
        viewer.set_sky(15.0, weather);
        let picture = look(&mut viewer, &own, FRAME);
        assert!(picture.draws.iter().filter(|draw| draw.mesh == WORLD.rain).count() == count);
    }
    // In a pause they hang in the air, and a tick later they are further down.
    let first = |viewer: &mut Viewer, now: &Snapshot| drops(&look(viewer, now, FRAME))[20_000].0;
    let (before, again) = (first(&mut viewer, &own), first(&mut viewer, &own));
    let later = first(&mut viewer, &Snapshot { tick: own.tick + 10, ..own });
    assert!(before == again && (before.z - later.z - 0.09).abs() < 1e-4, "{before:?} {later:?}");
}

/// The shader reads all this from the colours, and draws nothing a whole period from the eye, where the rain ends.
#[test]
fn the_rain_ends_softly_wherever_a_period_begins() {
    let shape = world().rain;
    let (mut drops, mut veils) = (0, [0; 3]);
    for vertex in &shape.vertices {
        let [kind, _, one] = vertex.colour.map(|part| part as f64);
        let at = vertex.position[2] as f64;
        assert!(one == 1.0);
        if kind < 0.9875 {
            let number = 10.0 * (4.0 * kind - 3.5);
            assert!((number - number.round()).abs() < 1e-3 && vertex.place[1] as f64 == at && (0.0..=1.0).contains(&vertex.place[0]));
            veils[number.round() as usize - 1] += 1;
        } else {
            assert!((2.5 * (4.0 * kind - 4.0) - at).abs() < 0.02);
            drops += 1;
        }
    }
    assert!(drops > 10_000 && veils[0] > 0 && veils.iter().all(|count| *count == veils[0]));
    let (mut viewer, own) = stage();
    viewer.set_sky(15.0, Weather::Rain);
    for tick in [0, 250, 990] {
        let picture = look(&mut viewer, &Snapshot { tick: own.tick + tick, ..own }, FRAME);
        let begins: Vec<f32> = picture.draws.iter().filter(|draw| draw.mesh == WORLD.rain).map(|draw| draw.tint[2]).collect();
        assert!(begins.len() == 3 && begins.windows(2).all(|two| (two[1] - two[0] - 1.0).abs() < 1e-5));
        assert!(begins[0] <= -1.0 && begins[2] >= 0.0, "{begins:?}");
    }
}

/// The drops on the road and the glass, and the wiper, go by the drive too. In the dry, nothing of a picture changes for them.
#[test]
fn the_shader_hears_of_the_rain_and_the_windscreen() {
    let (mut viewer, own) = stage();
    let mut now = own;
    now.body.velocity = vec3(30.0, 0.0, 40.0);
    for weather in [Weather::Dry, Weather::Damp] {
        viewer.set_sky(15.0, weather);
        let [time, rest @ ..] = look(&mut viewer, &now, FRAME).camera.light.rain;
        assert!(time < 0.0 && rest == [0.0; 3]);
    }
    viewer.set_sky(15.0, Weather::Rain);
    let rain = |viewer: &mut Viewer, now: &Snapshot| look(viewer, now, FRAME).camera.light.rain;
    let [time, speed, ..] = rain(&mut viewer, &now);
    let [later, ..] = rain(&mut viewer, &Snapshot { tick: now.tick + 500, ..now });
    assert!(time >= 1.0 && (later - time - 0.5).abs() < 1e-3 && speed == 50.0, "{time} {later} {speed}");
    // From the middle of the underside to the pane's foot. A closed car's wiper gets there too.
    let foot = viewer.shapes.places.windscreen - body::underside_of(&viewer.car).0.x;
    assert!(foot > 0.2 && foot < 2.0);
    for has_wiper in [false, true] {
        viewer.shapes.places.has_wiper = has_wiper;
        let [_, _, x, wiper] = rain(&mut viewer, &now);
        assert!((x as f64 - foot).abs() < 1e-5 && (wiper == 1.0) == has_wiper, "{x} {foot}");
    }
    // The foot of the pane, and a wiper only where the driver looks through it.
    let pane = |top: f32| {
        let corner = |x: f32, y: f32, z: f32| Vertex { position: [x, y, z], ..world().rain.vertices[0] };
        let shape = Shape { vertices: vec![corner(0.9, 0.0, 0.4), corner(0.2, 0.1, top), corner(1.8, 0.7, 0.3)], indices: vec![0, 1, 2] };
        CarShapes::new(vec![(Part::Glass, shape)], Places { eye: vec3(0.0, 0.3, 0.6), ..generated(&car()).places }).places
    };
    assert!((pane(0.8).windscreen - 0.9).abs() < 1e-6 && pane(0.8).has_wiper && !pane(0.5).has_wiper);
}

/// One sees it from behind, on a wet road, and not on a ghost.
#[test]
fn the_light_at_the_back_shines_on_a_wet_road() {
    let (mut viewer, own) = stage();
    let lamps = |viewer: &mut Viewer| {
        let picture = look(viewer, &own, FRAME);
        picture.draws.iter().filter(|draw| draw.mesh == WORLD.puff && draw.tint[0] == 5.0).count()
    };
    viewer.set_others([at(&own, 20.0, 1.0), Other { solid: 0.5, ..at(&own, 30.0, 0.0) }]);
    for (weather, count) in [(Weather::Dry, 0), (Weather::Damp, 2), (Weather::Rain, 2)] {
        viewer.set_sky(15.0, weather);
        // The own one, and that of the solid one ahead.
        let shown = lamps(&mut viewer);
        assert!(shown == count, "{weather:?}: {shown}");
    }
    viewer.set_absent(true);
    assert!(lamps(&mut viewer) == 1);
}
