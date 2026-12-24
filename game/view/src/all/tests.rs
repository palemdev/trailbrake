//! The pictures as numbers. The car is a round one, so that distances can be worked out by hand.

use math::{vec3, wrap_half, Quat, Vec3, FORWARD, LEFT, UP, ZERO};
use tb_types::{AidsReport, AxleInfo, Body, ControlInput, Ribs, SurfaceKind, Wheel};

use super::pose::blend_snapshots;
use super::*;

mod world;

const PI: f64 = std::f64::consts::PI;
const SIZE: (u32, u32) = (1280, 720);
const FRAME: f64 = 1.0 / 60.0;
const MESHES: Shapes<Mesh> = Shapes { body: Mesh(1), wheel: Mesh(2), ground: Mesh(3), cone: Mesh(4) };
/// Where the draws of a picture are: the ground, then the body, the wheels and the landmarks, each with its shadow.
const BODY: usize = 1;
const FIRST_WHEEL: usize = 3;
const FIRST_LANDMARK: usize = 11;

fn axle(position: f64) -> AxleInfo {
    AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.3,
        wheel_width: 0.2,
        load_at_rest: 2450.0,
        peak_slip_ratio: 0.1,
        peak_slip_tangent: 0.15,
        warm_from: 30.0,
        warm_to: 80.0,
    }
}

fn car() -> CarInfo {
    CarInfo {
        front: axle(1.2),
        rear: axle(-1.2),
        mass_height: 0.5,
        steering_lock: 0.5,
        idle_speed: 95.0,
        speed_limit: 785.0,
        peak_torque: 215.0,
        cylinders: 4,
        shift_speeds: vec![740.0, 740.0],
        gear_ratios: vec![13.0, 9.0, 6.0],
    }
}

/// The tyres are pressed in by 10 mm.
fn wheel_at(x: f64, y: f64) -> Wheel {
    Wheel {
        centre: vec3(x, y, -0.21),
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load: 2450.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
    }
}

fn at_rest() -> Snapshot {
    Snapshot {
        tick: 0,
        epoch: 3,
        fault: None,
        body: Body { position: vec3(0.0, 0.0, 0.5), velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: vec3(0.0, 0.0, 9.81),
        wheels: [wheel_at(1.2, 0.75), wheel_at(1.2, -0.75), wheel_at(-1.2, 0.75), wheel_at(-1.2, -0.75)],
        engine_speed: 95.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
    }
}

/// Level, pointing `heading` and moving `travel`, both in radians from x.
fn moving(heading: f64, speed: f64, travel: f64) -> Snapshot {
    let mut snapshot = at_rest();
    snapshot.body.orientation = Quat::about(UP, heading);
    snapshot.body.velocity = vec3(speed * travel.cos(), speed * travel.sin(), 0.0);
    snapshot
}

fn moved(snapshot: &Snapshot, by: Vec3) -> Snapshot {
    let mut moved = *snapshot;
    moved.body.position += by;
    moved
}

fn look(viewer: &mut Viewer, snapshot: &Snapshot, frame_time: f64) -> Picture {
    viewer.look(snapshot, snapshot, 1.0, frame_time, SIZE, &MESHES)
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn are_near(a: Vec3, b: Vec3, tolerance: f64) -> bool {
    (a - b).length() <= tolerance
}

/// Where the origin of a draw is, relative to the camera.
fn place_of(draw: &Draw) -> Vec3 {
    let m = &draw.transform;
    vec3(m[12] as f64, m[13] as f64, m[14] as f64)
}

/// One of its columns: where a unit along that axis of the mesh ends up.
fn axis_of(draw: &Draw, axis: usize) -> Vec3 {
    let m = &draw.transform;
    vec3(m[axis * 4] as f64, m[axis * 4 + 1] as f64, m[axis * 4 + 2] as f64)
}

/// As the GPU works it out: right and down from the middle, each -1 to 1 in the picture, and w.
fn project(camera: &Camera, place: Vec3) -> (f64, f64, f64) {
    let m = &camera.view_projection;
    let row = |i: usize| {
        m[i] as f64 * place.x + m[4 + i] as f64 * place.y + m[8 + i] as f64 * place.z + m[12 + i] as f64
    };
    (row(0) / row(3), row(1) / row(3), row(3))
}

/// Where the camera looks, in the ground plane.
fn view_angle(picture: &Picture) -> f64 {
    let m = &picture.camera.view_projection;
    (m[7] as f64).atan2(m[3] as f64)
}

fn is_finite(picture: &Picture) -> bool {
    let mut is_finite = true;
    for x in picture.camera.view_projection {
        is_finite = is_finite && x.is_finite();
    }
    for draw in &picture.draws {
        for x in draw.transform {
            is_finite = is_finite && x.is_finite();
        }
    }
    for line in &picture.lines {
        for x in line.position {
            is_finite = is_finite && x.is_finite();
        }
        is_finite = is_finite && line.colour[3] >= 0.0 && line.colour[3] <= 1.0;
    }
    is_finite && picture.lines.len() % 2 == 0
}

/// The smallest and the largest coordinates.
fn bounds(shape: &Shape) -> ([f32; 3], [f32; 3]) {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for vertex in &shape.vertices {
        for i in 0..3 {
            low[i] = low[i].min(vertex.position[i]);
            high[i] = high[i].max(vertex.position[i]);
        }
    }
    (low, high)
}

fn all_shapes() -> Vec<Shape> {
    let Shapes { body, wheel, ground, cone } = shapes(&car());
    let mut all = vec![body, wheel, ground, cone];
    let more = details(&car()).try_map(|shape| -> Result<(), ()> {
        all.push(shape);
        Ok(())
    });
    assert!(more.is_ok() && all.len() == 13);
    all
}

fn length_of(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[test]
fn shapes_are_whole() {
    for shape in all_shapes() {
        assert!(!shape.vertices.is_empty() && !shape.indices.is_empty() && shape.indices.len() % 3 == 0);
        for index in &shape.indices {
            assert!((*index as usize) < shape.vertices.len());
        }
        for vertex in &shape.vertices {
            // Without one, the sun doesn't count.
            let normal = length_of(vertex.normal);
            assert!((normal - 1.0).abs() < 1e-5 || normal == 0.0);
            assert!(length_of(vertex.position).is_finite() && length_of([vertex.colour[0], vertex.colour[1], vertex.colour[2]]) < 13.0);
        }
    }
    let count = |shape: &Shape| shape.indices.len() / 3;
    assert!(count(&shapes(&car()).body) < 7000 && count(&shapes(&car()).wheel) < 2000);
}

#[test]
fn triangles_go_round_their_normals() {
    for shape in all_shapes() {
        for corners in shape.indices.chunks(3) {
            let corner = |k: usize| shape.vertices[corners[k] as usize];
            let wide = |[x, y, z]: [f32; 3]| vec3(x as f64, y as f64, z as f64);
            let at = |k: usize| wide(corner(k).position);
            let normal = wide(corner(0).normal) + wide(corner(1).normal) + wide(corner(2).normal);
            let around = (at(1) - at(0)).cross(at(2) - at(0));
            // Slivers have no direction.
            assert!(around.dot(normal) >= -1e-7);
        }
    }
}

#[test]
fn shapes_have_the_cars_size() {
    let shapes = shapes(&car());
    let (low, high) = bounds(&shapes.wheel);
    assert!((high[0] - 0.3).abs() < 1e-5 && (low[2] + 0.3).abs() < 1e-5 && (high[1] - 0.1).abs() < 1e-5);
    let (low, high) = bounds(&shapes.body);
    // The ground is 0.5 m below the centre of mass.
    assert!(low[2] > -0.41 && low[2] < -0.35 && high[2] < 0.8);
    // It goes beyond the wheels at 1.2 m by their radius, and is not much wider than the track.
    assert!(high[0] > 1.6 && high[0] < 2.2 && low[0] < -1.6 && low[0] > -2.2);
    assert!(high[1] < 0.95 && (high[1] + low[1]).abs() < 1e-5);
}

/// In full bump, the tyres stay clear of the arches above them.
#[test]
fn wheels_fit_under_the_body() {
    let shape = shapes(&car()).body;
    for vertex in &shape.vertices {
        let [x, y, z] = vertex.position;
        // Over the tyre at rest, whose centre is 0.29 m above the ground.
        for axle in [1.2, -1.2] {
            let is_beside = (y.abs() - 0.75).abs() < 0.1 && (x - axle).abs() < 0.3;
            if is_beside {
                let height = z + 0.5 - (0.29 + 0.06);
                assert!(((x - axle) * (x - axle) + height * height).sqrt() > 0.3);
            }
        }
    }
}

#[test]
fn wheels_touch_the_ground_at_rest() {
    let car = car();
    let pose = blend_snapshots(&at_rest(), &at_rest(), 0.5);
    for i in 0..4 {
        let side = if i % 2 == 0 { 0.75 } else { -0.75 };
        let end = if i < 2 { 1.2 } else { -1.2 };
        // The round shape goes as deep into the ground as the tyre is pressed in.
        assert!(are_near(pose.wheels[i].position, vec3(end, side, 0.29), 1e-9));
    }
    // The body's lowest point is a hand above the ground.
    let (low, _) = bounds(&shapes(&car).body);
    let bottom = pose.body.position.z + low[2] as f64;
    assert!(bottom > 0.09 && bottom < 0.15);
    // The picture has them in the same places, relative to each other.
    let picture = look(&mut Viewer::new(&car), &at_rest(), FRAME);
    let ground = place_of(&picture.draws[0]);
    assert!(near(place_of(&picture.draws[FIRST_WHEEL]).z - ground.z, 0.29, 1e-6));
    assert!(near(place_of(&picture.draws[BODY]).z - ground.z, 0.5, 1e-6));
}

#[test]
fn wheels_steer_lean_and_follow_the_body() {
    let mut snapshot = moving(0.7, 20.0, 0.7);
    snapshot.wheels[0].steer = 0.3;
    snapshot.wheels[1].lean = -0.1;
    let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
    // On top of the body's 0.7 rad.
    assert!(are_near(pose.wheels[0].orientation.rotate(FORWARD), vec3(1.0f64.cos(), 1.0f64.sin(), 0.0), 1e-12));
    // Its top goes to the car's right, so what is to its left goes up.
    assert!(near(pose.wheels[1].orientation.rotate(LEFT).z, 0.1f64.sin(), 1e-12));
    let side = Quat::about(UP, 0.7).rotate(vec3(-1.2, 0.75, 0.0));
    assert!(are_near(pose.wheels[2].position, side + vec3(0.0, 0.0, 0.29), 1e-12));
}

#[test]
fn a_wheel_rolls_forward() {
    let mut snapshot = at_rest();
    for wheel in &mut snapshot.wheels {
        wheel.angle = 0.5 * PI;
    }
    let pose = blend_snapshots(&snapshot, &snapshot, 1.0);
    // After a quarter turn, what was the wheel's top is in front.
    let top = pose.wheels[2].orientation.rotate(UP);
    assert!(top.x > 0.999);
}

#[test]
fn poses_blend_the_shortest_way() {
    let before = moving(3.1, 10.0, 0.0);
    let mut after = moved(&moving(3.2, 20.0, 0.0), vec3(1.0, 2.0, 0.0));
    after.wheels[3].centre.z = -0.17;
    after.wheels[3].steer = 0.1;
    // The same rotation, with the other sign.
    let turn = after.body.orientation;
    after.body.orientation = Quat { w: -turn.w, x: -turn.x, y: -turn.y, z: -turn.z };
    let pose = blend_snapshots(&before, &after, 0.5);
    let ahead = pose.body.orientation.rotate(vec3(1.0, 0.0, 0.0));
    assert!(are_near(ahead, vec3(3.15f64.cos(), 3.15f64.sin(), 0.0), 1e-9));
    assert!(are_near(pose.body.position, vec3(0.5, 1.0, 0.5), 1e-12) && near(pose.body.velocity.x, 15.0, 1e-12));
    assert!(near(pose.wheels[3].position.z, 0.31, 1e-12));
    let ahead = pose.wheels[3].orientation.rotate(vec3(1.0, 0.0, 0.0));
    assert!(are_near(ahead, vec3(3.2f64.cos(), 3.2f64.sin(), 0.0), 1e-9));
}

#[test]
fn never_blends_across_epochs() {
    let car = car();
    let before = moved(&at_rest(), vec3(100.0, 0.0, 0.0));
    let mut after = at_rest();
    after.epoch = 4;
    let mut viewer = Viewer::new(&car);
    // Turned round before the reset, so that the camera has to swing back at once.
    look(&mut viewer, &moved(&moving(PI, 0.0, 0.0), vec3(100.0, 0.0, 0.0)), FRAME);
    let picture = viewer.look(&before, &after, 0.3, FRAME, SIZE, &MESHES);
    let fresh = look(&mut Viewer::new(&car), &after, FRAME);
    assert!(picture.camera.view_projection == fresh.camera.view_projection);
    for i in 0..picture.draws.len() {
        assert!(picture.draws[i].transform == fresh.draws[i].transform);
    }
}

#[test]
fn chases_from_behind_and_above() {
    let mut viewer = Viewer::new(&car());
    for heading in [0.0, 1.0, -2.5, PI] {
        let mut snapshot = moving(heading, 15.0, heading);
        snapshot.epoch = (heading * 10.0) as i64 as u64;
        let picture = look(&mut viewer, &snapshot, FRAME);
        let car = place_of(&picture.draws[BODY]);
        let ahead = vec3(heading.cos(), heading.sin(), 0.0);
        let behind = car.dot(ahead);
        assert!(behind > 4.5 && behind < 6.5 && near(car.cross(ahead).z, 0.0, 1e-5));
        assert!(place_of(&picture.draws[0]).z < -1.5);
        // It is in the middle, in the lower half, and all of it fits.
        let (right, down, _) = project(&picture.camera, car);
        assert!(near(right, 0.0, 1e-5) && down > 0.1 && down < 0.7);
        for wheel in 0..4 {
            let (right, down, _) = project(&picture.camera, place_of(&picture.draws[FIRST_WHEEL + 2 * wheel]));
            assert!(right.abs() < 0.5 && down > 0.1 && down < 0.9);
        }
        // Left is left: the left front wheel is on that side, and up is up.
        let (wheel, _, _) = project(&picture.camera, place_of(&picture.draws[FIRST_WHEEL]));
        assert!(wheel < 0.0 && project(&picture.camera, car + UP).1 < down);
    }
}

#[test]
fn a_slide_shows_as_an_angle_of_the_car() {
    let slide = 20.0 * PI / 180.0;
    // It goes along x and points to the left.
    let picture = look(&mut Viewer::new(&car()), &moving(slide, 20.0, 0.0), FRAME);
    // 0.7 of it is taken over by the camera, so it looks 6 degrees to the left of where the car goes.
    assert!(near(view_angle(&picture), 0.3 * slide, 1e-6));
    // Slowly, the camera goes by where the car points.
    let picture = look(&mut Viewer::new(&car()), &moving(slide, 1.5, 0.0), FRAME);
    assert!(near(view_angle(&picture), slide, 1e-6));
}

#[test]
fn is_steady_at_rest_and_in_reverse() {
    let mut viewer = Viewer::new(&car());
    for i in 0..200 {
        // A speed that flickers around zero, and then a reverse gear.
        let speed = if i < 100 { 1e-3 * ((i % 3) as f64 - 1.0) } else { -0.1 * (i - 100) as f64 };
        let picture = look(&mut viewer, &moving(0.4, speed, 0.4), FRAME);
        assert!(near(view_angle(&picture), 0.4, 1e-6));
    }
}

#[test]
fn a_spin_does_not_throw_the_picture_round() {
    let mut viewer = Viewer::new(&car());
    // Along x at 15 m/s, while the car turns round at 2.5 rad/s, twice.
    let yaw_rate = 2.5;
    let mut before = view_angle(&look(&mut viewer, &moving(0.0, 15.0, 0.0), 0.0));
    let mut most = 0.0f64;
    for i in 1..(4.0 * PI / (yaw_rate * FRAME)) as usize {
        let heading = yaw_rate * FRAME * i as f64;
        let now = view_angle(&look(&mut viewer, &moving(heading, 15.0, 0.0), FRAME));
        most = most.max(wrap_half(now - before).abs() / FRAME);
        before = now;
    }
    // From 60 degrees on, the camera gives back 0.35 of each degree, and the spring goes a little beyond.
    assert!(most > 1.3 * yaw_rate && most < 1.6 * yaw_rate);
}

/// The camera's direction after 1.5 s in which the car starts to turn, at a frame rate and with a tick of 1 ms.
fn after_turning_in(frames_per_second: f64) -> f64 {
    let heading_at = |time: f64| if time > 0.2 { 0.6 * (time - 0.2) * (time - 0.2) } else { 0.0 };
    let mut viewer = Viewer::new(&car());
    look(&mut viewer, &moving(0.0, 0.0, 0.0), 0.0);
    let mut angle = 0.0;
    for i in 1..(1.5 * frames_per_second + 0.5) as usize + 1 {
        let time = i as f64 / frames_per_second;
        // The picture lies between two ticks.
        let tick = (time * 1000.0).floor();
        let previous = moving(heading_at(tick * 0.001), 0.0, 0.0);
        let latest = moving(heading_at((tick + 1.0) * 0.001), 0.0, 0.0);
        let share = time * 1000.0 - tick;
        angle = view_angle(&viewer.look(&previous, &latest, share, 1.0 / frames_per_second, SIZE, &MESHES));
    }
    angle
}

#[test]
fn swings_the_same_at_any_frame_rate() {
    let fine = after_turning_in(1000.0);
    // The car has turned by 0.6 * 1.3^2 rad. The turn gets faster all the time by 1.2 rad/s^2, so the camera stays behind
    // by about 1.2 / 9^2 = 0.015 rad.
    assert!(near(fine, 0.6 * 1.69 - 1.2 / 81.0, 1e-3));
    for rate in [30.0, 60.0, 144.0, 240.0] {
        assert!(near(after_turning_in(rate), fine, 1e-3));
    }
}

#[test]
fn does_not_lag_in_a_steady_turn_or_at_speed() {
    let car = car();
    let mut viewer = Viewer::new(&car);
    let mut distance = 0.0;
    for i in 0..300 {
        let time = i as f64 * FRAME;
        // 1 rad/s at 60 m/s.
        let snapshot = moved(&moving(time, 60.0, time), vec3(60.0 * time.sin(), 60.0 - 60.0 * time.cos(), 0.0));
        let picture = look(&mut viewer, &snapshot, FRAME);
        let to_car = place_of(&picture.draws[BODY]);
        distance = (to_car.x * to_car.x + to_car.y * to_car.y).sqrt();
        assert!(distance > 5.0 && distance < 6.5);
        if i > 60 {
            let behind = wrap_half(view_angle(&picture) - time);
            assert!(near(behind, 0.0, 1e-3));
        }
    }
    // 1.2 m * 60 / 100 more than at rest.
    assert!(near(distance, 5.1 + 0.72, 1e-4));
}

#[test]
fn settles_after_a_jump() {
    let mut spring = follow::Spring::at(0.0);
    let mut most = 0.0f64;
    // The target jumps within one frame, and stays there. Real ones don't, since a reset snaps.
    for _ in 0..120 {
        spring = spring.advanced(1.0, 9.0, FRAME);
        most = most.max(spring.value);
    }
    // Without lag behind an even motion, it has to go too far by 1 / e^2 = 0.14 once.
    assert!(near(spring.value, 1.0, 1e-3) && near(spring.speed, 0.0, 1e-3) && most < 1.14);
}

#[test]
fn copes_with_any_frame_time() {
    let mut viewer = Viewer::new(&car());
    look(&mut viewer, &moving(0.0, 20.0, 0.0), 0.0);
    for frame_time in [0.0, 1e-12, 1e-7, 1.0, 1e9, -1.0, f64::NAN, f64::INFINITY, 0.0] {
        let picture = look(&mut viewer, &moving(1.0, 20.0, 1.0), frame_time);
        assert!(is_finite(&picture));
        let angle = view_angle(&picture);
        assert!(angle > -0.01 && angle < 1.2);
    }
    // After a second, it is where it should be.
    assert!(near(view_angle(&look(&mut viewer, &moving(1.0, 20.0, 1.0), 1.0)), 1.0, 1e-2));
}

#[test]
fn stays_above_the_ground() {
    let mut viewer = Viewer::new(&car());
    for height in [0.5, 0.0, -20.0] {
        let mut snapshot = moved(&at_rest(), vec3(0.0, 0.0, height - 0.5));
        // Nose up, so that the cockpit looks at the sky and the chase camera would be low.
        snapshot.body.orientation = Quat::about(vec3(0.0, 1.0, 0.0), -1.0);
        for _ in 0..4 {
            let picture = look(&mut viewer, &snapshot, 1.0);
            assert!(place_of(&picture.draws[0]).z < -0.29 && is_finite(&picture));
            viewer.next_angle();
        }
    }
}

#[test]
fn angles_take_turns() {
    let mut viewer = Viewer::new(&car());
    assert!(viewer.angle() == Angle::Chase);
    viewer.next_angle();
    assert!(viewer.angle() == Angle::Cockpit);
    let cockpit = look(&mut viewer, &moving(0.3, 20.0, 0.3), FRAME);
    // Within the car, and looking where it points.
    assert!(place_of(&cockpit.draws[BODY]).length() < 1.0 && near(view_angle(&cockpit), 0.3, 1e-6));
    viewer.next_angle();
    assert!(viewer.angle() == Angle::Bonnet);
    let bonnet = look(&mut viewer, &moving(0.3, 20.0, 0.3), FRAME);
    let body = place_of(&bonnet.draws[BODY]);
    assert!(near(view_angle(&bonnet), 0.3, 1e-6) && body.length() < 1.2 && body.dot(vec3(0.3f64.cos(), 0.3f64.sin(), 0.0)) < -0.5);
    viewer.next_angle();
    assert!(viewer.angle() == Angle::Top);
    let top = look(&mut viewer, &moving(0.3, 20.0, 0.3), FRAME);
    // The way that the car goes is up.
    let place = place_of(&top.draws[BODY]);
    let (right, down, away) = project(&top.camera, place);
    let (_, further, _) = project(&top.camera, place + vec3(0.3f64.cos(), 0.3f64.sin(), 0.0));
    assert!(near(right, 0.0, 1e-5) && further < down && down < 0.9 && away > 20.0);
    viewer.next_angle();
    assert!(viewer.angle() == Angle::Chase);
}

#[test]
fn looks_the_same_far_from_the_origin() {
    let car = car();
    // A whole number of the widest grid's steps.
    let far = vec3(50_000.0, -50_000.0, 0.0);
    let (mut here, mut there) = (Viewer::new(&car), Viewer::new(&car));
    for _ in 0..4 {
        for i in 0..5 {
            let time = i as f64 * FRAME;
            let mut before = moved(&moving(0.3, 30.0, 0.2), vec3(7.3 + 30.0 * time, 2.1, 0.0));
            for wheel in &mut before.wheels {
                wheel.angle = 1.0 + time;
            }
            let after = moved(&before, vec3(0.03, 0.006, 0.0));
            let a = here.look(&before, &after, 0.37, FRAME, SIZE, &MESHES);
            let b = there.look(&moved(&before, far), &moved(&after, far), 0.37, FRAME, SIZE, &MESHES);
            assert!(a.camera.view_projection == b.camera.view_projection);
            for i in 0..FIRST_LANDMARK {
                for k in 0..16 {
                    assert!((a.draws[i].transform[k] - b.draws[i].transform[k]).abs() < 1e-5);
                }
            }
            assert!(a.lines.len() == b.lines.len());
            for i in 0..a.lines.len() {
                for k in 0..3 {
                    assert!((a.lines[i].position[k] - b.lines[i].position[k]).abs() < 1e-4);
                }
                assert!((a.lines[i].colour[3] - b.lines[i].colour[3]).abs() < 1e-5);
            }
        }
        here.next_angle();
        there.next_angle();
    }
}

#[test]
fn takes_any_window() {
    let mut viewer = Viewer::new(&car());
    let snapshot = moving(0.0, 20.0, 0.0);
    for size in [(0, 0), (0, 720), (1280, 0), (1, 16384), (16384, 1), (u32::MAX, 1), (1, u32::MAX), (720, 1280), (3440, 1440)] {
        for _ in 0..4 {
            let picture = viewer.look(&snapshot, &snapshot, 1.0, FRAME, size, &MESHES);
            assert!(is_finite(&picture) && picture.lines.len() < 1 << 20);
            // Pixels are square: a step to the left takes as many of them as a step up.
            let m = &picture.camera.view_projection;
            let across = (m[0] as f64 * m[0] as f64 + m[4] as f64 * m[4] as f64 + m[8] as f64 * m[8] as f64).sqrt();
            let upward = (m[1] as f64 * m[1] as f64 + m[5] as f64 * m[5] as f64 + m[9] as f64 * m[9] as f64).sqrt();
            let shape = size.0.max(1) as f64 / size.1.max(1) as f64;
            assert!(near(across * shape / upward, 1.0, 1e-5));
            viewer.next_angle();
        }
        // The whole width of the car fits, in a window that is higher than wide too.
        let picture = viewer.look(&snapshot, &snapshot, 1.0, FRAME, size, &MESHES);
        assert!(project(&picture.camera, place_of(&picture.draws[FIRST_WHEEL + 4])).0.abs() < 0.6);
    }
}

#[test]
fn depth_is_reversed() {
    let picture = look(&mut Viewer::new(&car()), &at_rest(), FRAME);
    let m = &picture.camera.view_projection;
    // The row of depth is only the near distance, so depth is 0.1 / w: 1 at 0.1 m and 0 at infinity.
    assert!(m[2] == 0.0 && m[6] == 0.0 && m[10] == 0.0 && m[14] == 0.1);
}

/// Undoes the pull towards the camera, and gives the place on the ground relative to the camera.
fn on_ground(line: &LineVertex, eye_height: f64) -> Vec3 {
    let [x, y, z] = line.position;
    let place = vec3(x as f64, y as f64, z as f64);
    place * (-eye_height / place.z)
}

#[test]
fn lines_stand_still_on_the_ground() {
    let car = car();
    for shift in [0.0, 0.7, 3.1, 1234.5] {
        let snapshot = moved(&at_rest(), vec3(shift, 0.5 * shift, 0.0));
        let picture = look(&mut Viewer::new(&car), &snapshot, FRAME);
        let eye = snapshot.body.position - place_of(&picture.draws[BODY]);
        assert!(picture.lines.len() > 1000);
        for i in 0..picture.lines.len() / 2 {
            let (a, b) = (&picture.lines[2 * i], &picture.lines[2 * i + 1]);
            // They come nearer than the ground, so that it doesn't hide them.
            assert!((a.position[2] as f64) > -eye.z && (b.position[2] as f64) > -eye.z);
            let (from, to) = (on_ground(a, eye.z) + eye, on_ground(b, eye.z) + eye);
            // Each goes along x or y, on a multiple of 2 m, or beside one of 50 m.
            let is_along_x = (from.y - to.y).abs() < (from.x - to.x).abs();
            let at = if is_along_x { from.y } else { from.x };
            assert!(near(if is_along_x { to.y } else { to.x }, at, 2e-3));
            let from_even = (at - 2.0 * (at / 2.0).round()).abs();
            assert!(from_even < 2e-3 || near(from_even, 0.06, 2e-3));
        }
    }
}

/// The ground is a plane, so its depth differs from one row of pixels to the next. A line that is a pixel wide
/// shows whole only if it is nearer than the ground in the next row.
#[test]
fn the_ground_never_hides_a_line() {
    let mut viewer = Viewer::new(&car());
    for _ in 0..4 {
        let picture = look(&mut viewer, &at_rest(), FRAME);
        let height = -place_of(&picture.draws[0]).z;
        let m = &picture.camera.view_projection;
        let pixels = 360.0 * (m[1] as f64 * m[1] as f64 + m[5] as f64 * m[5] as f64 + m[9] as f64 * m[9] as f64).sqrt();
        for line in &picture.lines {
            let [x, y, z] = line.position;
            let (right, down, depth) = project(&picture.camera, vec3(x as f64, y as f64, z as f64));
            let ground = project(&picture.camera, on_ground(line, height));
            if ground.2 > 0.5 {
                // Nothing moves in the picture. From one row of pixels to the next, 1 / depth of the ground changes by
                // up to 1 / (pixels * height).
                assert!(near(right, ground.0, 1e-3 * (1.0 + right.abs())) && near(down, ground.1, 1e-3 * (1.0 + down.abs())));
                assert!(1.0 / depth - 1.0 / ground.2 >= 0.9 / (pixels * height));
            }
        }
        viewer.next_angle();
    }
}

#[test]
fn shadows_lie_on_the_ground() {
    let mut snapshot = moving(0.4, 20.0, 0.4);
    snapshot.body.orientation =
        Quat::about(UP, 0.4).times(Quat::about(vec3(1.0, 0.0, 0.0), 0.1));
    let picture = look(&mut Viewer::new(&car()), &snapshot, FRAME);
    let ground = place_of(&picture.draws[0]).z;
    let mut i = 2;
    while i < picture.draws.len() {
        let shadow = &picture.draws[i];
        assert!(near(place_of(shadow).z, ground + 0.006, 1e-6));
        for axis in 0..3 {
            assert!(near(axis_of(shadow, axis).z, 0.0, 1e-6));
        }
        // The ground keeps the ambient light.
        let sun = (1.0 - AMBIENT) * SUN.z;
        assert!(shadow.flags == Draw::SHADOW && near(shadow.tint[3] as f64, sun / (sun + AMBIENT), 1e-6));
        i += 2;
    }
}

#[test]
fn landmarks_stand_still_and_apart() {
    let car = car();
    let first = look(&mut Viewer::new(&car), &at_rest(), FRAME);
    let step = vec3(33.3, -7.7, 0.0);
    let second = look(&mut Viewer::new(&car), &moved(&at_rest(), step), FRAME);
    assert!(first.draws.len() == second.draws.len() && first.draws.len() > 100);
    for i in FIRST_LANDMARK..first.draws.len() {
        assert!(are_near(place_of(&first.draws[i]) - step, place_of(&second.draws[i]), 1e-4));
    }
    let all = landmarks::all();
    for i in 0..all.len() {
        // The car starts at the origin, 5 m from the nearest.
        assert!(all[i].x.abs() > 4.0 || all[i].y.abs() > 4.0);
        for k in 0..i {
            let (x, y) = (all[i].x - all[k].x, all[i].y - all[k].y);
            assert!((x * x + y * y).sqrt() > 3.0);
        }
    }
}

fn ghost_of(picture: &Picture) -> Vec<&Draw> {
    picture.draws.iter().filter(|draw| draw.flags & Draw::SHADOW == 0 && draw.tint[3] < 1.0).collect()
}

#[test]
fn a_ghost_is_a_car_without_shadows() {
    let mut viewer = Viewer::new(&car());
    let here = moving(0.0, 30.0, 0.0);
    let there = moved(&moving(0.4, 30.0, 0.4), vec3(10.0, 2.0, 0.0));
    let without = look(&mut viewer, &here, FRAME);
    assert!(ghost_of(&without).is_empty());
    viewer.set_ghost(Some(Ghost { car: there, solid: 0.5 }));
    let with = look(&mut viewer, &here, 0.0);
    let ghost = ghost_of(&with);
    assert!(ghost.len() == 5 && with.draws.len() == without.draws.len() + 5);
    assert!(ghost.iter().all(|draw| draw.tint == [1.0, 1.0, 1.0, 0.5]));
    // The player's car is where it was, and the ghost 10 m ahead with its nose to the left.
    let ahead = place_of(ghost[0]) - place_of(&with.draws[BODY]);
    assert!(ghost[0].mesh == MESHES.body && are_near(ahead, vec3(10.0, 2.0, 0.0), 1e-4));
    assert!(are_near(axis_of(ghost[0], 0), vec3(0.4f64.cos(), 0.4f64.sin(), 0.0), 1e-6));
    let eye = viewer.eye().unwrap();
    assert!(are_near(place_of(&with.draws[BODY]), here.body.position - eye, 1e-4));

    // One that is as good as gone isn't drawn, and neither is one that was taken away.
    for ghost in [Some(Ghost { car: there, solid: 0.0 }), Some(Ghost { car: there, solid: f64::NAN }), None] {
        viewer.set_ghost(ghost);
        assert!(look(&mut viewer, &here, 0.0).draws.len() == without.draws.len());
    }
}

#[test]
fn a_ghost_that_brakes_shows_it() {
    let mut viewer = Viewer::new(&car());
    viewer.set_details(details(&car()).try_map(|_| Ok::<Mesh, ()>(Mesh(9))).unwrap());
    let mut there = moved(&at_rest(), vec3(20.0, 0.0, 0.0));
    let mut count = |there: &Snapshot| {
        viewer.set_ghost(Some(Ghost { car: *there, solid: 0.4 }));
        ghost_of(&look(&mut viewer, &at_rest(), FRAME)).len()
    };
    let rolling = count(&there);
    there.control.brake = 1.0;
    assert!(rolling == 10 && count(&there) == 11);
}
