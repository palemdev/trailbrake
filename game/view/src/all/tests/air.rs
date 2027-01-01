//! The slipstream behind the other cars.

use tb_types::{Ground, Surface};

use super::*;

const BOTH: Air = Air { has_lines: true, has_stripes: true };

/// It rises behind the car ahead, and to the right of it is grass.
struct Hill;

impl Hill {
    fn height(x: f64) -> f64 {
        0.002 * (25.0 - x) * (25.0 - x)
    }
}

impl Road for Hill {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let kind = if point.y < -1.0 { SurfaceKind::Grass } else { SurfaceKind::Asphalt };
        let normal = vec3(0.004 * (25.0 - point.x), 0.0, 1.0).normalized_or(UP);
        Ground::even(vec3(point.x, point.y, Hill::height(point.x)), normal, Surface { kind, ..Surface::ASPHALT })
    }
}

/// The stripes in the picture, by where they are in the world, and how solid.
fn stripes(viewer: &Viewer, picture: &Picture) -> Vec<(Vec3, f64)> {
    let eye = viewer.eye().unwrap();
    picture.draws.iter().filter(|draw| draw.mesh == WORLD.dash).map(|draw| (eye + place_of(draw), draw.tint[3] as f64)).collect()
}

/// 25 m ahead of a car at 50 m/s, which points and moves as `other` does.
fn seen(air: Air, other: &Snapshot, solid: f64) -> (Vec<(Vec3, f64)>, Vec<Vec3>) {
    seen_on(&Plane::FLAT, air, other, solid)
}

fn seen_on<R: Road>(road: &R, air: Air, other: &Snapshot, solid: f64) -> (Vec<(Vec3, f64)>, Vec<Vec3>) {
    let own = moving(0.0, 50.0, 0.0);
    let mut viewer = world::on_scenery();
    viewer.set_air(air);
    let other = moved(other, vec3(25.0, 0.0, 0.0));
    viewer.set_others([Other { solid, ..others::at(&other, 0.0, 0.0) }]);
    let picture = viewer.look_on(road, &own, &own, 1.0, FRAME, SIZE);
    let eye = viewer.eye().unwrap();
    let lines = picture.lines.iter().map(|vertex| eye + vec3(vertex.position[0] as f64, vertex.position[1] as f64, vertex.position[2] as f64));
    (stripes(&viewer, &picture), lines.collect())
}

#[test]
fn each_part_of_the_air_shows_only_if_wanted() {
    let other = moving(0.0, 50.0, 0.0);
    for air in [Air::default(), Air { has_lines: true, has_stripes: false }, Air { has_lines: false, has_stripes: true }, BOTH] {
        let (stripes, lines) = seen(air, &other, 1.0);
        assert!(stripes.is_empty() != air.has_stripes && lines.is_empty() != air.has_lines);
    }
}

#[test]
fn a_car_that_is_see_through_or_slow_has_no_air() {
    let (stripes, lines) = seen(BOTH, &moving(0.0, 50.0, 0.0), 0.5);
    assert!(stripes.is_empty() && lines.is_empty());
    let (stripes, lines) = seen(BOTH, &moving(0.0, 10.0, 0.0), 1.0);
    assert!(stripes.is_empty() && lines.is_empty());
}

#[test]
fn stripes_are_as_strong_as_the_tow_and_lines_only_where_it_is() {
    let car = car();
    // In a slide the air lies along the way of the car, as the tow does.
    let travel = 0.2;
    let other = moving(0.35, 50.0, travel);
    let (stripes, lines) = seen(BOTH, &other, 1.0);
    let forward = vec3(travel.cos(), travel.sin(), 0.0);
    let from_tail = |place: Vec3| {
        let gap = vec3(25.0, 0.0, 0.0) - place;
        let behind = gap.dot(forward) - 0.5 * car.length;
        (behind, gap.dot(vec3(-forward.y, forward.x, 0.0)))
    };
    assert!(stripes.len() > 100 && lines.len() > 1000, "{} {}", stripes.len(), lines.len());
    for (place, solid) in stripes {
        let (behind, aside) = from_tail(place);
        assert!(near(solid, 0.5 * tow(behind, aside, car.width), 1e-4), "{behind} {aside} {solid}");
        assert!(near(place.z, 0.015, 1e-4));
    }
    for place in lines {
        let (behind, aside) = from_tail(place);
        // One end of a piece may lie where there is nothing any more.
        assert!(behind > -1.5 && behind < 42.0 && aside.abs() < 1.7 * car.width && place.z > 0.0, "{behind} {aside}");
    }
}

#[test]
fn the_air_follows_the_road_and_stripes_stay_off_the_grass() {
    let (stripes, lines) = seen_on(&Hill, BOTH, &moving(0.0, 50.0, 0.0), 1.0);
    assert!(stripes.len() > 100 && lines.len() > 1000);
    for (place, _) in stripes {
        assert!(near(place.z, Hill::height(place.x) + 0.015, 1e-3) && place.y > -1.01);
    }
    // The hill is 3 m high at the far end, so level lines would be inside it.
    for place in lines {
        let above = place.z - Hill::height(place.x);
        assert!(above > 0.0 && above < 2.5);
    }
}

#[test]
fn cars_behind_the_camera_take_no_place_from_one_ahead() {
    let mut viewer = world::on_scenery();
    viewer.set_air(BOTH);
    let own = moving(0.0, 50.0, 0.0);
    let behind = (0..6).map(|i| others::at(&own, -9.0 - 6.0 * i as f64, 0.0));
    viewer.set_others(behind.clone());
    assert!(stripes_at(&mut viewer, &own) == 0);
    viewer.set_others(behind.chain([others::at(&own, 25.0, 0.0)]));
    assert!(stripes_at(&mut viewer, &own) > 100);
}

fn stripes_at(viewer: &mut Viewer, own: &Snapshot) -> usize {
    let picture = viewer.look_on(&Plane::FLAT, own, own, 1.0, FRAME, SIZE);
    assert!(picture.lines.is_empty() == stripes(viewer, &picture).is_empty());
    stripes(viewer, &picture).len()
}

#[test]
fn the_tow_goes_by_the_width_of_both_cars() {
    // The player's car is the wide one.
    let (own, other) = (racing_car(), car());
    let mut viewer = viewer_of(&own);
    viewer.set_scenery(world::on_scenery().scenery);
    viewer.set_air(BOTH);
    viewer.set_other_car(other.clone());
    let snapshot = moving(0.0, 50.0, 0.0);
    viewer.set_others([others::at(&snapshot, 25.0, 0.0)]);
    let picture = viewer.look_on(&Plane::FLAT, &snapshot, &snapshot, 1.0, FRAME, SIZE);
    let drawn = stripes(&viewer, &picture);
    let mut widest = 0.0_f64;
    for (place, solid) in &drawn {
        let behind = 25.0 - 0.5 * other.length - place.x;
        assert!(near(*solid, 0.5 * tow(behind, place.y, 0.5 * (own.width + other.width)), 1e-4));
        widest = widest.max(place.y);
    }
    assert!(drawn.len() > 100 && widest > 1.3 * 0.5 * (own.width + other.width));
}

#[test]
fn the_air_is_as_strong_on_a_bright_day_and_paler_once_the_sun_is_gone() {
    let dark = |hour: f64, weather: Weather| super::super::air::darkness(&day::at(hour, weather));
    assert!(dark(day::AFTERNOON, Weather::Dry) == 0.0 && dark(12.0, Weather::Dry) == 0.0);
    assert!(dark(19.5, Weather::Dry) > 0.8 && dark(23.0, Weather::Dry) > 0.9);
}
