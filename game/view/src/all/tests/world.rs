//! Scenery, slopes, walls and what tells the driver of the car's motion.

use tb_types::{Barrier, Ground, Material, Surface, Weather};

use super::*;

/// A plane, with a wall across it if there is one.
struct Slope {
    ground: Ground,
    /// A point of the wall and its direction out of it.
    wall: Option<(Vec3, Vec3)>,
}

impl Slope {
    fn new(normal: Vec3) -> Slope {
        let normal = normal.normalized_or(UP);
        Slope { ground: Ground::even(vec3(3.0, -2.0, 7.0), normal, Surface::ASPHALT), wall: None }
    }

    fn height(&self, point: Vec3) -> f64 {
        site::height_of(&self.ground, point)
    }
}

impl Road for Slope {
    fn ground(&self, _point: Vec3, _near: &mut Segment) -> Ground {
        self.ground
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        let (place, normal) = self.wall?;
        let depth = (place - point).dot(normal);
        // As a track, it only knows walls that are near.
        if depth.abs() < 3.0 { Some(Barrier { point: point + normal * depth, normal, depth }) } else { None }
    }
}

/// The car as it stands on a slope, square on it, and drives along it at 20 m/s.
fn standing_on(slope: &Slope, heading: f64) -> Snapshot {
    let mut snapshot = moving(heading, 20.0, heading);
    let tilt = Quat::between(UP, slope.ground.normal);
    snapshot.body.orientation = tilt.times(snapshot.body.orientation);
    snapshot.body.velocity = tilt.rotate(snapshot.body.velocity);
    snapshot.body.position = slope.ground.point + slope.ground.normal * 0.5;
    snapshot
}

pub(super) fn on_scenery() -> Viewer {
    let mut viewer = viewer_of(&car());
    viewer.set_scenery(vec![Placed { mesh: Mesh(50), origin: vec3(10.0, 0.0, 7.0), radius: 30.0, level: 0.0, casts: false, flags: 0, when: When::Always }]);
    viewer
}

fn on_road(viewer: &mut Viewer, road: &Slope, snapshot: &Snapshot) -> Picture {
    viewer.look_on(road, snapshot, snapshot, 1.0, FRAME, SIZE)
}

pub(super) fn draw_of(picture: &Picture, mesh: Mesh) -> Option<&Draw> {
    picture.draws.iter().find(|draw| draw.mesh == mesh)
}

/// Where the camera is in the world.
pub(super) fn eye_of(picture: &Picture, snapshot: &Snapshot) -> Vec3 {
    match draw_of(picture, BODY_MESH) {
        Some(body) => snapshot.body.position - place_of(body),
        None => ZERO,
    }
}

#[test]
fn scenery_replaces_the_plane() {
    let mut viewer = on_scenery();
    let snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    let picture = look(&mut viewer, &snapshot, FRAME);
    assert!(picture.lines.is_empty() && draw_of(&picture, WORLD.ground).is_none() && draw_of(&picture, WORLD.cone).is_none());
    let eye = eye_of(&picture, &snapshot);
    let place = draw_of(&picture, Mesh(50)).map_or(ZERO, place_of);
    assert!(are_near(place, vec3(10.0, 0.0, 7.0) - eye, 1e-5));
    // The land is 3 m below the widest piece, and the sky is the last solid draw, round the camera.
    assert!(near(draw_of(&picture, WORLD.land).map_or(0.0, |land| place_of(land).z), 4.0 - eye.z, 1e-5));
    let last = picture.draws.iter().filter(|draw| draw.flags & Draw::GLASS == 0).last();
    assert!(last.is_some_and(|draw| draw.mesh == WORLD.sky && place_of(draw) == ZERO));

    viewer.set_scenery(Vec::new());
    let picture = look(&mut viewer, &at_rest(), FRAME);
    assert!(picture.draws[0].mesh == WORLD.ground && !picture.lines.is_empty() && draw_of(&picture, WORLD.land).is_none());
}

#[test]
fn draws_only_pieces_that_can_be_seen() {
    let mut viewer = viewer_of(&car());
    // The camera is at x = -5.1, looks along x, and sees 50 degrees upwards and 79 across.
    let mut pieces = Vec::new();
    let mut add = |x: f64, y: f64, radius: f64| {
        let mesh = Mesh(100 + pieces.len() as i32);
        pieces.push(Placed { mesh, origin: vec3(x, y, 0.0), radius, level: 0.0, casts: false, flags: 0, when: When::Always });
    };
    add(100.0, 0.0, 10.0);
    add(-30.0, 0.0, 10.0);
    // All around the camera, though its origin is behind it.
    add(-30.0, 0.0, 40.0);
    // The picture's edge is at 0.83 of the distance: 87 m at x = 100, seen at a right angle from 0.77 as far.
    add(100.0, 95.0, 10.0);
    add(100.0, 105.0, 10.0);
    add(100.0, -95.0, 10.0);
    add(100.0, -105.0, 10.0);
    add(2900.0, 0.0, 50.0);
    add(3100.0, 0.0, 50.0);
    // Less than a pixel.
    add(1000.0, 0.0, 0.5);
    viewer.set_scenery(pieces);
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let mut seen: Vec<i32> = picture.draws.iter().map(|draw| draw.mesh.0).filter(|mesh| *mesh >= 100).collect();
    seen.sort();
    assert!(seen == [100, 102, 103, 105, 107]);
}

/// What a track's kits replace goes, also from the shadows, and only in the quality that has kits.
#[test]
fn only_photo_leaves_out_what_kits_replace() {
    let mut viewer = viewer_of(&car());
    let place = |number: i32, when: When| Placed { mesh: Mesh(number), origin: vec3(30.0, 0.0, 0.0), radius: 5.0, level: 0.0, casts: true, flags: 0, when };
    viewer.set_scenery(vec![place(100, When::Always), place(101, When::Old), place(102, When::New), place(103, When::Dark)]);
    let mut seen = |hour: f64, quality: Quality, has_kits: bool| {
        viewer.set_sky(hour, Weather::Dry);
        viewer.set_quality(quality);
        viewer.set_woods(Woods { has_kits, ..Default::default() });
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let mut seen: Vec<i32> = picture.draws.iter().map(|draw| draw.mesh.0).filter(|mesh| *mesh >= 100).collect();
        seen.sort();
        seen.dedup();
        seen
    };
    for hour in [15.0, 23.0] {
        assert!(seen(hour, Quality::Photo, false) == [100, 101] && seen(hour, Quality::High, true) == [100, 101]);
    }
    // The lamps' own glass shines by night, but by day it would stand in the glass of the kit.
    assert!(seen(15.0, Quality::Photo, true) == [100, 102] && seen(23.0, Quality::Photo, true) == [100, 102, 103]);
}

/// What hides much comes first, which spares the graphics card what is behind it. What one sees through keeps its order, or
/// the picture would be another one.
#[test]
fn what_hides_the_most_comes_first() {
    let mut viewer = viewer_of(&car());
    let place = |number: i32, ahead: f64, casts: bool, flags: u32| {
        Placed { mesh: Mesh(number), origin: vec3(ahead, 0.0, 0.0), radius: 5.0, level: 0.0, casts, flags, when: When::Always }
    };
    viewer.set_scenery(vec![
        place(100, 90.0, false, 0),
        place(101, 30.0, false, Draw::GLASS),
        place(102, 80.0, true, 0),
        place(103, 60.0, false, Draw::GLASS),
        place(104, 40.0, false, 0),
        place(105, 50.0, true, 0),
        place(106, 95.0, false, Draw::LEAVES),
    ]);
    let tall = Kind { meshes: [Some(Mesh(110)); 3], height: 12.0, reach: 3.0, least: 0.0, ends: false };
    viewer.set_woods(Woods { kinds: vec![tall], trees: vec![Tree { kind: 0, foot: vec3(70.0, 0.0, 0.0), turn: 0.0, size: 1.0, tint: [1.0; 3], front: None }], photo: Default::default(), has_kits: false });
    let picture = look(&mut viewer, &at_rest(), FRAME);
    let mut seen: Vec<i32> = picture.draws.iter().map(|draw| draw.mesh.0).filter(|mesh| *mesh >= 100).collect();
    seen.dedup();
    assert!(seen == [105, 102, 106, 110, 104, 100, 101, 103]);
}

/// At the sea, the scenery shows the land up to the horizon, and no other land may lie on the water.
#[test]
fn scenery_with_a_horizon_takes_the_lands_place() {
    for (radius, count) in [(9500.0, 1), (28_000.0, 0)] {
        let mut viewer = viewer_of(&car());
        viewer.set_scenery(vec![Placed { mesh: Mesh(50), origin: ZERO, radius, level: 0.0, casts: false, flags: 0, when: When::Always }]);
        let picture = look(&mut viewer, &at_rest(), FRAME);
        assert!(picture.draws.iter().filter(|draw| draw.mesh == WORLD.land).count() == count);
    }
}

#[test]
fn finds_the_ground_by_the_wheels() {
    for normal in [UP, vec3(0.1, 0.0, 1.0), vec3(-0.05, 0.12, 1.0), vec3(0.0, -0.3, 1.0)] {
        let slope = Slope::new(normal);
        let snapshot = standing_on(&slope, 0.8);
        let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
        let footing = site::footing(&None, 3, &car(), &pose);
        let found = footing.ground(ZERO, &mut Segment::UNKNOWN);
        assert!(are_near(found.normal, slope.ground.normal, 1e-9));
        // The tyres are pressed in by 10 mm, and it takes them for 12.
        assert!(near((found.point - slope.ground.point).dot(slope.ground.normal), 0.002, 1e-9));

        // Any three wheels tell the same.
        for lifted in 0..4 {
            let mut snapshot = snapshot;
            snapshot.wheels[lifted].load = 0.0;
            snapshot.wheels[lifted].centre.z -= 0.05;
            let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
            let found = site::footing(&None, 3, &car(), &pose).ground(ZERO, &mut Segment::UNKNOWN);
            assert!(are_near(found.normal, slope.ground.normal, 1e-9));
        }

        // In the air, it stays where it was, until the car is somewhere else.
        let mut flying = moved(&snapshot, vec3(1.0, 1.0, 3.0));
        flying.body.orientation = Quat::about(FORWARD, 0.5).times(flying.body.orientation);
        for wheel in &mut flying.wheels {
            wheel.load = 0.0;
        }
        let pose = blend_snapshots(&flying, &flying, 1.0);
        let kept = site::footing(&Some(footing), 3, &car(), &pose).ground(ZERO, &mut Segment::UNKNOWN);
        assert!(kept.point == found.point && kept.normal == found.normal);
        let fresh = site::footing(&Some(footing), 4, &car(), &pose).ground(ZERO, &mut Segment::UNKNOWN);
        assert!(are_near(fresh.point, flying.body.position - vec3(0.0, 0.0, 0.5), 1e-9));
    }
}

#[test]
fn leaves_open_what_two_wheels_cannot_tell() {
    // The left wheels are on a kerb, and the right ones in the air.
    let mut snapshot = at_rest();
    let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
    let before = Some(site::footing(&None, 3, &car(), &pose));
    for i in [1, 3] {
        snapshot.wheels[i].load = 0.0;
    }
    snapshot.body.position.z += 0.05;
    let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
    let found = site::footing(&before, 3, &car(), &pose).ground(ZERO, &mut Segment::UNKNOWN);
    assert!(are_near(found.normal, UP, 1e-9) && near(found.point.z, 0.052, 1e-9));
}

#[test]
fn there_is_haze_and_its_colour_is_the_horizons() {
    let slope = Slope::new(UP);
    let Camera { light, clear_colour, .. } = on_road(&mut on_scenery(), &slope, &standing_on(&slope, 0.0)).camera;
    assert!(light.haze_density > 0.0 && light.haze_density < 0.001);
    assert!(clear_colour[..3] == light.horizon && clear_colour[3] == 1.0);
}

#[test]
fn the_chase_camera_follows_a_slope() {
    let level = {
        let snapshot = standing_on(&Slope::new(UP), 0.0);
        eye_of(&on_road(&mut on_scenery(), &Slope::new(UP), &snapshot), &snapshot).z - 7.0
    };
    // 1.55 m above the centre of mass.
    assert!(near(level, 2.05, 1e-6));
    for climb in [-0.15, -0.05, 0.05, 0.15] {
        let slope = Slope::new(vec3(-climb, 0.0, 1.0));
        let snapshot = standing_on(&slope, 0.0);
        let picture = on_road(&mut on_scenery(), &slope, &snapshot);
        let eye = eye_of(&picture, &snapshot);
        assert!(near(eye.z - slope.height(eye), level, 0.03));
        // The car is in the same part of the picture as on a level road, and the horizon isn't rolled.
        let (right, down, _) = project(&picture.camera, place_of(&picture.draws[0]));
        assert!(near(right, 0.0, 1e-4) && down > 0.2 && down < 0.5);
        assert!(near(picture.camera.view_projection[8] as f64, 0.0, 1e-6));
    }
}

#[test]
fn leans_with_half_of_the_banking() {
    // The left side is higher by 0.1 m per m.
    let slope = Slope::new(vec3(0.0, -0.1, 1.0));
    let snapshot = standing_on(&slope, 0.0);
    let picture = on_road(&mut on_scenery(), &slope, &snapshot);
    let m = &picture.camera.view_projection;
    // The picture's direction to the right, in the world.
    let right = vec3(m[0] as f64, m[4] as f64, m[8] as f64).normalized_or(UP);
    assert!(near(right.z, -0.05, 2e-3) && right.y < -0.99);
}

#[test]
fn stays_above_any_ground() {
    let mut viewer = on_scenery();
    for normal in [UP, vec3(0.4, 0.0, 1.0), vec3(-0.6, 0.3, 1.0)] {
        let slope = Slope::new(normal);
        for heading in [0.0, 1.5, 3.0, 4.5] {
            for turn in [0.0, 1.5, 3.1] {
                let mut snapshot = standing_on(&slope, heading);
                snapshot.body.orientation = snapshot.body.orientation.times(Quat::about(FORWARD, turn));
                for _ in 0..4 {
                    let picture = on_road(&mut viewer, &slope, &snapshot);
                    let eye = eye_of(&picture, &snapshot);
                    assert!(is_finite(&picture) && eye.z - slope.height(eye) > 0.299);
                    viewer.next_angle();
                }
            }
        }
    }
}

#[test]
fn stays_in_front_of_walls() {
    let mut road = Slope::new(UP);
    let place = road.ground.point;
    // The wall is 2 m behind where the car stands, and the camera would be 5.5 m behind it.
    road.wall = Some((place - FORWARD * 2.0, FORWARD));
    let eye_at = |heading: f64| {
        let snapshot = standing_on(&road, heading);
        eye_of(&on_road(&mut on_scenery(), &road, &snapshot), &snapshot)
    };
    assert!(near(eye_at(0.0).x - place.x, -2.0 + 0.35, 1e-6));
    // Beside it, the wall doesn't matter.
    assert!(near(eye_at(PI).x - place.x, 5.1 + 1.2 / 3.0, 1e-6));
    let mut before = eye_at(0.0);
    for i in 1..721 {
        let eye = eye_at(i as f64 * PI / 360.0);
        assert!(eye.x - place.x > -1.651);
        // It slides along the wall without jumps: half a degree at 5.5 m is 0.048 m.
        assert!((eye - before).length() < 0.10);
        before = eye;
    }
}

#[test]
fn copes_with_a_road_that_makes_no_sense() {
    let mut viewer = on_scenery();
    for normal in [ZERO, vec3(f64::NAN, 0.0, 1.0), vec3(0.0, 0.0, -1.0), vec3(1.0, 0.0, 0.0)] {
        let ground = Ground::even(vec3(f64::INFINITY, 0.0, 0.0), normal, Surface::ASPHALT);
        let road = Slope { ground, wall: Some((ZERO, normal)) };
        for _ in 0..4 {
            assert!(is_finite(&on_road(&mut viewer, &road, &at_rest())));
            viewer.next_angle();
        }
    }
}

#[test]
fn the_brake_lights_show_the_pedal() {
    let mut viewer = on_scenery();
    let mut snapshot = at_rest();
    assert!(draw_of(&look(&mut viewer, &snapshot, FRAME), LAMPS).is_none());
    snapshot.control.brake = 0.1;
    let picture = look(&mut viewer, &snapshot, FRAME);
    // They are where the body is.
    assert!(draw_of(&picture, LAMPS).is_some_and(|draw| draw.transform == picture.draws[0].transform));

    // A car that has dark ones shows either these or those.
    let car = car();
    let mut shapes = meshes_of(&car);
    shapes.pieces.push((Part::Lamps { are_lit: false }, DARK_LAMPS));
    let mut viewer = Viewer::new(&car, shapes, WORLD);
    for (brake, shown, hidden) in [(0.0, DARK_LAMPS, LAMPS), (0.1, LAMPS, DARK_LAMPS)] {
        snapshot.control.brake = brake;
        let picture = look(&mut viewer, &snapshot, FRAME);
        assert!(draw_of(&picture, shown).is_some() && draw_of(&picture, hidden).is_none());
    }
}

#[test]
fn lit_lamps_have_the_same_form() {
    let car = car();
    let dark = shape_of(&car, Part::Driver);
    let lit = lit(&dark);
    assert!(lit.indices == dark.indices && lit.vertices.len() == dark.vertices.len());
    for (new, old) in lit.vertices.iter().zip(&dark.vertices) {
        assert!(new.position == old.position && new.surface != old.surface);
        assert!(new.surface & 0xff == Material::Glow as u32 && new.packed_normal == old.packed_normal);
    }
}

/// The car's shapes say where its cameras and its steering wheel are.
#[test]
fn goes_by_the_places_of_the_shapes() {
    let (car, snapshot) = (car(), at_rest());
    let mut shapes = meshes_of(&car);
    let axis = vec3(0.6, 0.0, -0.8);
    shapes.places = Places {
        eye: vec3(0.1, -0.3, 0.7),
        bonnet_camera: vec3(0.9, 0.0, 0.4),
        steering_wheel: vec3(0.5, -0.3, 0.3),
        steering_axis: axis,
        rain_light: ZERO,
        windscreen: 0.0,
        has_wiper: false,
        display: None,
    };
    let mut viewer = Viewer::new(&car, shapes, WORLD);
    viewer.next_angle();
    let mut turned = snapshot;
    turned.wheels[0].steer = 0.05;
    turned.wheels[1].steer = 0.05;
    let picture = look(&mut viewer, &turned, FRAME);
    assert!(are_near(eye_of(&picture, &snapshot) - snapshot.body.position, vec3(0.1, -0.3, 0.7), 1e-5));
    let Some(wheel) = draw_of(&picture, STEERING_WHEEL) else { panic!() };
    assert!(are_near(place_of(wheel), vec3(0.4, 0.0, -0.4), 1e-5));
    let within = |place: Vec3| axis_of(wheel, 0) * place.x + axis_of(wheel, 1) * place.y + axis_of(wheel, 2) * place.z;
    assert!(are_near(within(axis), axis, 1e-5));
    // Its top goes to the left.
    assert!(near(within(vec3(0.8, 0.0, 0.6)).y, 0.6f64.sin(), 1e-5));
    viewer.next_angle();
    let picture = look(&mut viewer, &snapshot, FRAME);
    assert!(are_near(eye_of(&picture, &snapshot) - snapshot.body.position, vec3(0.9, 0.0, 0.4), 1e-5));
}

#[test]
fn the_steering_wheel_turns_with_the_wheels() {
    let mut viewer = on_scenery();
    viewer.next_angle();
    for (steer, turned) in [(0.0, 0.0), (0.05, 0.6), (-0.1, -1.2), (5.0, 7.0)] {
        let mut snapshot = at_rest();
        snapshot.wheels[0].steer = steer + 0.01;
        snapshot.wheels[1].steer = steer - 0.01;
        let picture = look(&mut viewer, &snapshot, FRAME);
        let Some(wheel) = draw_of(&picture, STEERING_WHEEL) else { panic!() };
        // Its top goes to the left by the sine, and it is within reach in front of the eyes.
        let up = cabin::wheel_lean().rotate(UP);
        let top = axis_of(wheel, 0) * up.x + axis_of(wheel, 1) * up.y + axis_of(wheel, 2) * up.z;
        assert!(near(top.y, f64::sin(turned), 1e-5));
        let place = place_of(wheel);
        assert!(place.x > 0.35 && place.x < 0.75 && near(place.y, 0.0, 1e-6) && place.z < -0.25 && place.z > -0.55);
        // The driver's own helmet would be in the way.
        assert!(draw_of(&picture, DRIVER).is_some_and(|draw| draw.flags & Draw::UNSEEN != 0));
    }
}

#[test]
fn a_real_steering_wheel_turns_the_one_in_the_car() {
    let mut viewer = on_scenery();
    viewer.next_angle();
    let mut snapshot = at_rest();
    snapshot.wheels[0].steer = 0.05;
    snapshot.wheels[1].steer = 0.05;
    for (rim, turned) in [(Some(1.0), 1.0), (Some(-7.5), -7.5), (Some(0.0), 0.0), (Some(f64::NAN), 0.6), (None, 0.6)] {
        viewer.set_rim(rim);
        let picture = look(&mut viewer, &snapshot, FRAME);
        let Some(wheel) = draw_of(&picture, STEERING_WHEEL) else { panic!() };
        let up = cabin::wheel_lean().rotate(UP);
        let top = axis_of(wheel, 0) * up.x + axis_of(wheel, 1) * up.y + axis_of(wheel, 2) * up.z;
        assert!(near(top.y, f64::sin(turned), 1e-5));
    }
}

/// One that went round with the wheel would sweep through the suspension.
#[test]
fn calipers_steer_and_do_not_turn() {
    let mut snapshot = at_rest();
    for wheel in snapshot.wheels.iter_mut() {
        wheel.angle = 1.0;
    }
    snapshot.wheels[0].steer = 0.2;
    let picture = look(&mut on_scenery(), &snapshot, FRAME);
    for (axle, steer) in [(0, 0.2f64), (1, 0.0)] {
        let (Some(wheel), Some(caliper)) = (draw_of(&picture, WHEELS[axle]), draw_of(&picture, CALIPERS[axle])) else {
            panic!()
        };
        assert!(are_near(place_of(caliper), place_of(wheel), 1e-6));
        assert!(are_near(axis_of(caliper, 1), axis_of(wheel, 1), 1e-6));
        assert!(are_near(axis_of(caliper, 0), vec3(steer.cos(), steer.sin(), 0.0), 1e-6));
        assert!(near(axis_of(wheel, 0).z, -f64::sin(1.0), 1e-6));
    }
}

/// In the cockpit, the road shows from 6 m ahead of the driver's eyes on.
#[test]
fn the_car_hides_little_of_the_road() {
    // The road is seen from so many m ahead. Beside this share of the way ahead lies the pillar of a car with a roof, and
    // above that share its roof. A racing car's bonnet is longer and higher.
    for (car, from, side, up) in [(car(), 6.0, 0.5, f64::INFINITY), (racing_car(), 7.0, 0.3, 0.35)] {
        let eyes = cabin::EYES - vec3(0.0, 0.0, car.mass_height);
        let steepest = cabin::EYES.z / from;
        for vertex in &outside_of(&car).vertices {
            let [x, y, z] = vertex.position;
            let to = vec3(x as f64, y as f64, z as f64) - eyes;
            if to.x > 0.2 && to.y.abs() < side * to.x && to.z < up * to.x {
                assert!(-to.z / to.x > steepest);
            }
        }
    }
}

fn settled(viewer: &mut Viewer, snapshot: &Snapshot) -> Picture {
    let mut picture = look(viewer, snapshot, FRAME);
    for _ in 0..200 {
        picture = look(viewer, snapshot, FRAME);
    }
    picture
}

#[test]
fn the_head_gives_way_a_little() {
    let head_under = |acceleration: Vec3, has_motion: bool| {
        let mut viewer = viewer_of(&car());
        viewer.set_motion(has_motion);
        viewer.next_angle();
        let still = eye_of(&look(&mut viewer, &at_rest(), FRAME), &at_rest());
        let mut snapshot = at_rest();
        snapshot.acceleration = acceleration + vec3(0.0, 0.0, 9.81);
        eye_of(&settled(&mut viewer, &snapshot), &snapshot) - still
    };
    // Braking at 10 m/s^2 moves it forward by 22 mm, and a left turn moves it to the right.
    assert!(are_near(head_under(vec3(-10.0, 0.0, 0.0), true), vec3(0.022, 0.0, 0.0), 1e-5));
    assert!(are_near(head_under(vec3(0.0, 10.0, 0.0), true), vec3(0.0, -0.026, 0.0), 1e-5));
    // A crash moves it no more than 35 mm each way.
    assert!(are_near(head_under(vec3(-500.0, 500.0, 500.0), true), vec3(0.035, -0.035, -0.035), 1e-5));
    assert!(head_under(vec3(-10.0, 5.0, 3.0), false) == ZERO);
}

#[test]
fn only_kerbs_shake_the_chase_camera() {
    let most_shake = |surface: SurfaceKind, height: f64, has_motion: bool| {
        let mut viewer = viewer_of(&car());
        viewer.set_motion(has_motion);
        let still = eye_of(&look(&mut viewer, &at_rest(), FRAME), &at_rest()).z;
        let mut most = 0.0f64;
        for i in 0..120 {
            let mut snapshot = at_rest();
            for wheel in &mut snapshot.wheels {
                wheel.surface = surface;
                wheel.centre.z += height * (i as f64 * 1.3).sin();
            }
            most = most.max((eye_of(&look(&mut viewer, &snapshot, FRAME), &snapshot).z - still).abs());
        }
        most
    };
    assert!(most_shake(SurfaceKind::Asphalt, 0.05, true) < 1e-6 && most_shake(SurfaceKind::Kerb, 0.05, false) < 1e-6);
    let usual = most_shake(SurfaceKind::Kerb, 0.02, true);
    assert!(usual > 0.004 && usual < 0.010);
    // Each float here is within 1e-6 or so of its value.
    assert!(most_shake(SurfaceKind::Kerb, 1.0, true) < 0.012001);
}

#[test]
fn looks_wider_at_speed_but_not_too_wide() {
    let mut viewer = viewer_of(&car());
    for (rest, most) in [(50.0, 66.0), (56.0, 64.0), (58.0, 66.0), (50.0, 50.0)] {
        let field = |viewer: &mut Viewer, speed: f64| {
            let m = look(viewer, &moving(0.0, speed, 0.0), FRAME).camera.view_projection;
            let upward = vec3(m[1] as f64, m[5] as f64, m[9] as f64).length();
            2.0 * (1.0 / upward).atan() * 180.0 / PI
        };
        assert!(near(field(&mut viewer, 0.0), rest, 1e-4));
        assert!(near(field(&mut viewer, 40.0), 0.5 * (rest + most), 1e-4));
        assert!(field(&mut viewer, 1e6) < most + 1e-3);
        viewer.next_angle();
    }
}

/// A rib tilts the ground under a point by up to 3 degrees, 60 times a second and more. The kerb below it lies still.
#[test]
fn ribs_shake_neither_the_shadows_nor_the_camera() {
    let even = Slope::new(vec3(0.02, -0.05, 1.0));
    let mut ribbed = Slope::new(vec3(0.02, -0.05, 1.0));
    let snapshot = standing_on(&even, 0.8);
    for angle in [Angle::Chase, Angle::Cockpit, Angle::Bonnet, Angle::Top] {
        let (mut one, mut other) = (on_scenery(), on_scenery());
        one.angle = angle;
        other.angle = angle;
        for i in 0..20 {
            let tilt = if i % 2 == 0 { 0.05 } else { -0.05 };
            ribbed.ground.normal = (even.ground.normal + vec3(tilt, 0.0, 0.0)).normalized_or(UP);
            let (still, shaken) = (on_road(&mut one, &even, &snapshot), on_road(&mut other, &ribbed, &snapshot));
            assert!(still.camera.view_projection == shaken.camera.view_projection);
            assert!(still.draws.len() == shaken.draws.len());
            for (a, b) in still.draws.iter().zip(&shaken.draws) {
                assert!(a.transform == b.transform);
            }
        }
    }
}

#[test]
fn a_camera_beside_the_track_looks_after_the_car() {
    let mut viewer = on_scenery();
    let post = vec3(10.0, 20.0, 9.0);
    viewer.set_shot(Some(Shot::Beside { eye: post, other: None }));
    let mut sizes = Vec::new();
    // Past the camera, and up to 180 m away. From any angle that the usual camera has.
    for x in [-150.0, -40.0, 0.0, 10.0, 60.0, 190.0] {
        let mut snapshot = moved(&at_rest(), vec3(x, 0.0, 7.0));
        snapshot.epoch = 50;
        viewer.next_angle();
        let picture = look(&mut viewer, &snapshot, FRAME);
        assert!(is_finite(&picture) && are_near(eye_of(&picture, &snapshot), post, 1e-4));
        assert!(viewer.eye() == Some(post));
        let middle = snapshot.body.position - post;
        let (across, upward, _) = project(&picture.camera, middle);
        assert!(near(across, 0.0, 1e-4) && near(upward, 0.0, 1e-4));
        let (_, above, _) = project(&picture.camera, middle + vec3(0.0, 0.0, 1.0));
        // Down is positive in a picture.
        sizes.push(-above);
        // The driver is there, also if the usual camera is in the cockpit, and shadows are around the car.
        let near_car = picture.draws.iter().filter(|draw| WHEELS.contains(&draw.mesh)).count();
        assert!(near_car == 4 && picture.draws.iter().all(|draw| draw.flags & Draw::UNSEEN == 0));
    }
    // A metre is a third of the way from the middle to the top, wherever the car is.
    assert!(sizes.iter().all(|size| near(*size, 1.0 / 3.2, 0.03)));
    viewer.set_shot(None);
    let snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    assert!(!are_near(eye_of(&look(&mut viewer, &snapshot, FRAME), &snapshot), post, 1.0));
}
