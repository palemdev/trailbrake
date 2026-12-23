//! Scenery, slopes, walls and what tells the driver of the car's motion.

use tb_types::{Barrier, Ground, Surface};

use super::*;

const DETAILS: Details<Mesh> = Details {
    sky: Mesh(11),
    land: Mesh(12),
    driver: Mesh(13),
    steering_wheel: Mesh(14),
    brake_lights: Mesh(15),
    caliper: Mesh(16),
    body_shadow: Mesh(17),
    wheel_shadow: Mesh(18),
    gloom: Mesh(20),
};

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

fn on_scenery() -> Viewer {
    let mut viewer = Viewer::new(&car());
    viewer.set_details(DETAILS);
    viewer.set_scenery(vec![Placed { mesh: Mesh(50), origin: vec3(10.0, 0.0, 7.0), radius: 30.0 }]);
    viewer
}

fn on_road(viewer: &mut Viewer, road: &Slope, snapshot: &Snapshot) -> Picture {
    viewer.look_on(road, snapshot, snapshot, 1.0, FRAME, SIZE, &MESHES)
}

fn draw_of(picture: &Picture, mesh: Mesh) -> Option<&Draw> {
    picture.draws.iter().find(|draw| draw.mesh == mesh)
}

/// Where the camera is in the world.
fn eye_of(picture: &Picture, snapshot: &Snapshot) -> Vec3 {
    match draw_of(picture, MESHES.body) {
        Some(body) => snapshot.body.position - place_of(body),
        None => ZERO,
    }
}

#[test]
fn scenery_replaces_the_plane() {
    let mut viewer = on_scenery();
    let snapshot = moved(&at_rest(), vec3(0.0, 0.0, 7.0));
    let picture = look(&mut viewer, &snapshot, FRAME);
    assert!(picture.lines.is_empty() && draw_of(&picture, MESHES.ground).is_none() && draw_of(&picture, MESHES.cone).is_none());
    let eye = eye_of(&picture, &snapshot);
    let place = draw_of(&picture, Mesh(50)).map_or(ZERO, place_of);
    assert!(are_near(place, vec3(10.0, 0.0, 7.0) - eye, 1e-5));
    // The land is 3 m below the lowest origin, and the sky is the last draw, round the camera.
    assert!(near(draw_of(&picture, DETAILS.land).map_or(0.0, |land| place_of(land).z), 4.0 - eye.z, 1e-5));
    assert!(picture.draws.last().is_some_and(|draw| draw.mesh == DETAILS.sky && place_of(draw) == ZERO));

    viewer.set_scenery(Vec::new());
    let picture = look(&mut viewer, &at_rest(), FRAME);
    assert!(picture.draws[0].mesh == MESHES.ground && !picture.lines.is_empty() && draw_of(&picture, DETAILS.land).is_none());
}

#[test]
fn draws_only_pieces_that_can_be_seen() {
    let mut viewer = Viewer::new(&car());
    // The camera is at x = -5.1, looks along x, and sees 50 degrees upwards and 79 across.
    let mut pieces = Vec::new();
    let mut add = |x: f64, y: f64, radius: f64| {
        let mesh = Mesh(100 + pieces.len() as i32);
        pieces.push(Placed { mesh, origin: vec3(x, y, 0.0), radius });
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
    let seen: Vec<i32> = picture.draws.iter().map(|draw| draw.mesh.0).filter(|mesh| *mesh >= 100).collect();
    assert!(seen == [100, 102, 103, 105, 107]);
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
fn shadows_lie_on_a_slope() {
    let slope = Slope::new(vec3(-0.08, 0.10, 1.0));
    let snapshot = standing_on(&slope, 0.8);
    let picture = on_road(&mut on_scenery(), &slope, &snapshot);
    let eye = eye_of(&picture, &snapshot);
    let mut count = 0;
    for draw in &picture.draws {
        if draw.mesh == DETAILS.body_shadow || draw.mesh == DETAILS.wheel_shadow {
            count += 1;
            // Along the ray from the camera, it is 1% nearer than a place 6 mm above the ground.
            let place = eye + place_of(draw) * (1.0 / 0.99);
            assert!(near((place - slope.ground.point).dot(slope.ground.normal), 0.006, 1e-5));
            for axis in 0..3 {
                assert!(near(axis_of(draw, axis).dot(slope.ground.normal), 0.0, 1e-6));
            }
            // It takes a little more light than on level ground, since this slope faces the sun.
            assert!(draw.flags == Draw::SHADOW && draw.tint[3] > 0.47 && draw.tint[3] < 0.52);
        }
    }
    assert!(count == 5);
    // The shadow of the centre of mass is straight away from the sun.
    let shadow = draw_of(&picture, DETAILS.body_shadow).map_or(ZERO, place_of);
    let way = (eye + shadow * (1.0 / 0.99) - snapshot.body.position).normalized_or(UP);
    assert!(are_near(way, -SUN, 1e-4));
}

#[test]
fn the_haze_is_in_front_of_all_but_the_background() {
    let slope = Slope::new(UP);
    let picture = on_road(&mut on_scenery(), &slope, &standing_on(&slope, 0.0));
    assert!(picture.camera.haze_density > 0.0 && picture.camera.haze_density < 0.001);
    for draw in &picture.draws {
        let is_background = draw.mesh == DETAILS.sky || draw.mesh == DETAILS.land;
        assert!((draw.flags & Draw::CLEAR != 0) == is_background);
    }
    // The plane has its own.
    let plane = look(&mut Viewer::new(&car()), &at_rest(), FRAME);
    assert!(plane.draws[0].flags == Draw::CLEAR && plane.draws[1].flags == 0);
}

#[test]
fn the_dark_under_the_car_goes_when_it_flies() {
    let gloom_at = |height: f64| {
        let snapshot = moved(&at_rest(), vec3(0.0, 0.0, height));
        let mut viewer = Viewer::new(&car());
        viewer.set_details(DETAILS);
        draw_of(&look(&mut viewer, &snapshot, FRAME), DETAILS.gloom).map_or(0.0, |draw| axis_of(draw, 0).length())
    };
    assert!(near(gloom_at(0.0), 1.0, 1e-6) && near(gloom_at(0.28), 0.5, 1e-6) && gloom_at(0.6) == 0.0);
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
    assert!(draw_of(&look(&mut viewer, &snapshot, FRAME), DETAILS.brake_lights).is_none());
    snapshot.control.brake = 0.1;
    let picture = look(&mut viewer, &snapshot, FRAME);
    // They are where the body is.
    assert!(draw_of(&picture, DETAILS.brake_lights).is_some_and(|draw| draw.transform == picture.draws[0].transform));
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
        let Some(wheel) = draw_of(&picture, DETAILS.steering_wheel) else { panic!() };
        // Its top goes to the left by the sine, and it is within reach in front of the eyes.
        assert!(near(axis_of(wheel, 2).y, f64::sin(turned), 1e-5));
        let place = place_of(wheel);
        assert!(place.x > 0.35 && place.x < 0.75 && near(place.y, 0.0, 1e-6) && place.z < -0.25 && place.z > -0.55);
        // The driver's own helmet would be in the way.
        assert!(draw_of(&picture, DETAILS.driver).is_none());
    }
}

/// In the cockpit, the road shows from 6 m ahead of the driver's eyes on.
#[test]
fn the_car_hides_little_of_the_road() {
    let car = car();
    let eyes = cabin::EYES - vec3(0.0, 0.0, car.mass_height);
    let steepest = cabin::EYES.z / 6.0;
    for vertex in &shapes(&car).body.vertices {
        let [x, y, z] = vertex.position;
        let to = vec3(x as f64, y as f64, z as f64) - eyes;
        if to.x > 0.2 && to.y.abs() < 0.5 * to.x {
            assert!(-to.z / to.x > steepest);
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
        let mut viewer = Viewer::new(&car());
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
        let mut viewer = Viewer::new(&car());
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
    let mut viewer = Viewer::new(&car());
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
