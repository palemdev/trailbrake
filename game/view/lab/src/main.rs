//! Draws the simulated car in a few poses, on the plane and on a hilly road, from all angles, into raw images. It also
//! counts what a whole track takes and measures the time of `look`.
//!
//!     tools/rbuild build //game/view/lab:view_lab //backend:shaders
//!     tools/offscreen bazel-bin/game/view/lab/view_lab CAR_FILE SHADER_FOLDER OUT_FOLDER [WIDTH HEIGHT]
//!
//! Each image is OUT_FOLDER/NAME.rgba. `magick -size 1280x720 -depth 8 NAME.rgba NAME.png` makes a PNG of it.

mod road;

use math::{vec3, Quat, Vec3, FORWARD, UP};
use road::HillRoad;
use sim::{Car, Observer, State};
use std::process::ExitCode;
use std::time::Instant;
use tb_backend::{Backend, Config, Error};
use tb_types::{ControlInput, Mesh, Plane, Road, Scene, Segment, Shape, Snapshot, DT};
use view::{Details, Placed, Shapes, Viewer};

const REST: ControlInput = ControlInput::NONE;

/// The car as `session` runs it, with the last two ticks.
struct Drive {
    car: Car,
    state: State,
    observer: Observer,
    previous: Snapshot,
    latest: Snapshot,
}

impl Drive {
    fn new(car: &Car) -> Drive {
        let state = sim::initial(car);
        let mut observer = Observer::new(car);
        let still = observer.begin(car, &Plane::FLAT, &state);
        Drive { car: car.clone(), state, observer, previous: still, latest: still }
    }

    /// Rolls straight ahead in a gear that suits the speed.
    fn at_speed(car: &Car, speed: f64, gear: i32) -> Drive {
        let mut drive = Drive::new(car);
        let state = &mut drive.state;
        state.chassis.velocity = vec3(speed, 0.0, 0.0);
        state.powertrain.wheel_spin = [speed / 0.302; 4];
        state.powertrain.gear = gear;
        state.powertrain.next_gear = gear;
        let ratio = car.powertrain.gear_ratios[(gear - 1) as usize] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = speed / 0.302 * ratio;
        drive
    }

    fn step(&mut self, control: ControlInput) {
        self.step_on(&Plane::FLAT, control);
    }

    fn step_on<R: Road>(&mut self, road: &R, control: ControlInput) {
        self.previous = self.latest;
        match sim::step(&self.car, road, &mut self.state, &control) {
            Ok(feedback) => {
                self.latest = self.observer.after(&self.car, road, &self.state, &control, &feedback);
            }
            Err(fault) => println!("fault: {fault:?}"),
        }
    }

    fn steps(&mut self, control: ControlInput, seconds: f64) {
        for _ in 0..(seconds / DT) as usize {
            self.step(control);
        }
    }

    /// The car's place, but sliding: it points `angle` to the left of where it goes, and the driver steers by `steering`.
    fn turned(&mut self, angle: f64, steering: f64) {
        for snapshot in [&mut self.previous, &mut self.latest] {
            let body = &mut snapshot.body;
            body.orientation = Quat::about(vec3(0.0, 0.0, 1.0), angle).times(body.orientation);
            let more = (steering - snapshot.control.steering) * self.car.chassis.steering_lock;
            snapshot.wheels[0].steer += more;
            snapshot.wheels[1].steer += more;
            snapshot.control.steering = steering;
        }
    }
}

const ANGLES: [&str; 4] = ["chase", "cockpit", "bonnet", "top"];

/// A car on the hilly road, with a camera of each angle that has followed it all the way.
struct Tour {
    road: HillRoad,
    drive: Drive,
    viewers: Vec<Viewer>,
    near: Segment,
}

impl Tour {
    fn begin(studio: &Studio, car: &Car, distance: f64, lane: f64, speed: f64) -> Option<Tour> {
        let road = HillRoad::new()?;
        let mut drive = Drive::new(car);
        let frame = road.frame(distance);
        drive.state = sim::standing(car, &road, frame.position + frame.across * lane, frame.forward);
        let state = &mut drive.state;
        state.chassis.velocity = frame.forward * speed;
        state.powertrain.wheel_spin = [speed / 0.302; 4];
        let gear = if speed < 15.0 { 1 } else if speed < 28.0 { 2 } else { 3 };
        state.powertrain.gear = gear;
        state.powertrain.next_gear = gear;
        let ratio = car.powertrain.gear_ratios[(gear - 1) as usize] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = (speed / 0.302 * ratio).max(90.0);
        drive.latest = drive.observer.begin(car, &road, &drive.state);
        drive.previous = drive.latest;
        let mut viewers = Vec::new();
        for turns in 0..ANGLES.len() {
            let mut viewer = studio.viewer(car);
            viewer.set_scenery(studio.scenery.clone());
            for _ in 0..turns {
                viewer.next_angle();
            }
            viewers.push(viewer);
        }
        Some(Tour { road, drive, viewers, near: Segment::UNKNOWN })
    }

    /// The lab's driver, at 60 frames per second.
    fn go(&mut self, studio: &Studio, seconds: f64, wish: f64, lane: f64) {
        for tick in 0..(seconds / DT) as usize {
            let body = self.drive.latest.body;
            let ahead = body.orientation.rotate(FORWARD);
            let (steering, throttle, brake) =
                road::driven(&self.road, body.position, ahead, body.velocity.length(), &mut self.near, wish, lane);
            let control = ControlInput { steering, throttle, brake, ..REST };
            self.drive.step_on(&self.road, control);
            if tick % 16 == 0 {
                self.look(studio, 0.016);
            }
        }
    }

    fn look(&mut self, studio: &Studio, frame_time: f64) {
        for viewer in &mut self.viewers {
            viewer.look_on(&self.road, &self.drive.previous, &self.drive.latest, 0.5, frame_time, studio.size(), &studio.meshes);
        }
    }

    fn draw(&mut self, studio: &mut Studio, name: &str) -> Result<(), Error> {
        for (viewer, angle) in self.viewers.iter_mut().zip(ANGLES) {
            let picture =
                viewer.look_on(&self.road, &self.drive.previous, &self.drive.latest, 0.5, 0.0, studio.size(), &studio.meshes);
            studio.save(&format!("{name}_{angle}"), &picture)?;
        }
        let latest = &self.drive.latest;
        println!("{name}: {:.1} m/s, {:?}", latest.body.velocity.length(), latest.wheels.map(|wheel| wheel.surface));
        Ok(())
    }
}

struct Studio {
    backend: Backend,
    meshes: Shapes<Mesh>,
    details: Details<Mesh>,
    scenery: Vec<Placed>,
    /// Of each mesh by its handle.
    triangles: Vec<(Mesh, usize)>,
    width: u32,
    height: u32,
    folder: String,
}

impl Studio {
    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn viewer(&self, car: &Car) -> Viewer {
        let mut viewer = Viewer::new(&sim::info(car));
        viewer.set_details(self.details);
        viewer
    }

    fn draw(&mut self, name: &str, viewer: &mut Viewer, drive: &Drive, frame_time: f64) -> Result<(), Error> {
        let picture = viewer.look(&drive.previous, &drive.latest, 0.5, frame_time, self.size(), &self.meshes);
        self.save(name, &picture)
    }

    fn save(&mut self, name: &str, picture: &view::Picture) -> Result<(), Error> {
        let scene = Scene { camera: &picture.camera, draws: &picture.draws, lines: &picture.lines, quads: &[] };
        let mut rgba = vec![0u8; (self.width * self.height * 4) as usize];
        self.backend.draw_offscreen(self.width, self.height, &scene, &mut rgba)?;
        let mut triangles = 0;
        for draw in &picture.draws {
            triangles += self.triangles.iter().find(|(mesh, _)| *mesh == draw.mesh).map_or(0, |(_, count)| *count);
        }
        println!("{name}: {} draws, {triangles} triangles, {} lines", picture.draws.len(), picture.lines.len() / 2);
        if let Err(error) = std::fs::write(&format!("{}/{name}.rgba", self.folder), &rgba) {
            println!("{name}: {error}");
        }
        Ok(())
    }

    /// From all angles, with a camera that has settled.
    fn draw_all(&mut self, name: &str, drive: &Drive) -> Result<(), Error> {
        let mut viewer = self.viewer(&drive.car);
        for angle in ANGLES {
            self.draw(&format!("{name}_{angle}"), &mut viewer, drive, 0.0)?;
            viewer.next_angle();
        }
        Ok(())
    }
}

fn poses(studio: &mut Studio, car: &Car) -> Result<(), Error> {
    let mut rest = Drive::new(car);
    rest.steps(REST, 0.5);
    studio.draw_all("rest", &rest)?;

    let mut lock = Drive::new(car);
    lock.steps(ControlInput { steering: 1.0, ..REST }, 0.2);
    studio.draw_all("lock", &lock)?;

    let mut corner = Drive::at_speed(car, 22.0, 3);
    corner.steps(ControlInput { steering: 0.15, throttle: 0.35, ..REST }, 2.5);
    println!("corner: {:?}", corner.latest.acceleration);
    studio.draw_all("corner", &corner)?;

    let mut brake = Drive::at_speed(car, 45.0, 4);
    brake.steps(ControlInput { throttle: 0.3, ..REST }, 0.5);
    brake.steps(ControlInput { brake: 0.65, ..REST }, 0.6);
    println!("brake: {:?}", brake.latest.acceleration);
    studio.draw_all("brake", &brake)?;

    for (name, degrees) in [("slide", 20.0f64), ("spin", 60.0)] {
        // To the left, with the wheels turned against it.
        let mut slide = Drive::at_speed(car, 22.0, 3);
        slide.steps(ControlInput { steering: 0.15, throttle: 0.35, ..REST }, 1.5);
        let now = slide.latest.body;
        let ahead = now.orientation.rotate(vec3(1.0, 0.0, 0.0));
        let slips = now.velocity.y.atan2(now.velocity.x) - ahead.y.atan2(ahead.x);
        slide.turned(degrees * std::f64::consts::PI / 180.0 + slips, -0.45);
        studio.draw_all(name, &slide)?;
    }

    let mut fast = Drive::at_speed(car, 60.0, 5);
    fast.steps(ControlInput { throttle: 1.0, ..REST }, 2.0);
    studio.draw_all("fast", &fast)
}

/// Close to the car from a few sides, by a picture whose camera is moved here.
fn portraits(studio: &mut Studio, car: &Car) -> Result<(), Error> {
    for (name, brake, from, at) in [
        ("front", 0.0, vec3(4.2, 2.6, 1.3), vec3(0.2, 0.0, 0.5)),
        ("side", 0.0, vec3(0.1, 5.4, 1.0), vec3(0.1, 0.0, 0.5)),
        ("back", 1.0, vec3(-3.9, 2.2, 1.6), vec3(-0.3, 0.0, 0.5)),
        ("above", 0.0, vec3(-1.2, 3.0, 4.6), vec3(0.1, 0.0, 0.4)),
        ("nose", 0.0, vec3(3.6, -0.9, 0.7), vec3(0.6, -0.1, 0.5)),
    ] {
        let mut rest = Drive::new(car);
        rest.steps(ControlInput { brake, steering: 0.4, ..REST }, 0.5);
        let mut viewer = studio.viewer(car);
        let mut picture = viewer.look(&rest.previous, &rest.latest, 0.5, 0.0, studio.size(), &studio.meshes);
        // Where the old camera was, against the body's middle.
        let place = picture.draws[1].transform;
        let body = vec3(place[12] as f64, place[13] as f64, place[14] as f64 - 0.47);
        let shift = body + from;
        for draw in &mut picture.draws {
            if draw.mesh == studio.meshes.cone || draw.mesh == studio.details.cone_shadow {
                // Out of the way, high above.
                draw.transform[14] = 1e6;
            } else if draw.mesh != studio.details.sky {
                draw.transform[12] -= shift.x as f32;
                draw.transform[13] -= shift.y as f32;
                draw.transform[14] -= shift.z as f32;
            }
        }
        picture.lines.clear();
        let forward = (at - from).normalized_or(FORWARD);
        let left = UP.cross(forward).normalized_or(UP);
        let up = forward.cross(left);
        let (x, y) = (left * -(1.9 / 16.0 * 9.0), up * -1.9);
        let row = |i: usize, v: Vec3, m: &mut [f32; 16]| {
            (m[i], m[4 + i], m[8 + i], m[12 + i]) = (v.x as f32, v.y as f32, v.z as f32, 0.0);
        };
        let m = &mut picture.camera.view_projection;
        row(0, x, m);
        row(1, y, m);
        row(3, forward, m);
        studio.save(&format!("portrait_{name}"), &picture)?;
    }
    Ok(())
}

/// Places on the hilly road: distance, lane, speed, and how long it drives before the picture.
fn tours(studio: &mut Studio, car: &Car, road: &HillRoad) -> Result<(), Error> {
    let (mut steepest, mut deepest, mut tightest, mut crest, mut sunny) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..(road.length / 5.0) as usize {
        let distance = 5.0 * i as f64;
        let frame = road.frame(distance);
        if frame.forward.z > road.frame(steepest).forward.z {
            steepest = distance;
        }
        if frame.forward.z < road.frame(deepest).forward.z {
            deepest = distance;
        }
        if frame.curvature.abs() > road.frame(tightest).curvature.abs() {
            tightest = distance;
        }
        if frame.position.z > road.frame(crest).position.z {
            crest = distance;
        }
        if frame.forward.dot(view::SUN) > road.frame(sunny).forward.dot(view::SUN) {
            sunny = distance;
        }
    }
    println!(
        "climb {:.3}, fall {:.3}, radius {:.0} m",
        road.frame(steepest).forward.z,
        road.frame(deepest).forward.z,
        1.0 / road.frame(tightest).curvature.abs()
    );
    let side = if road.frame(tightest).curvature > 0.0 { 1.0 } else { -1.0 };
    for (name, distance, lane, speed) in [
        ("up", steepest - 60.0, 0.0, 30.0),
        ("down", deepest - 60.0, 2.0, 30.0),
        ("crest", crest - 70.0, -2.0, 35.0),
        ("bank", tightest - 50.0, 0.0, 24.0),
        ("kerb", tightest - 50.0, side * 6.4, 20.0),
        ("sun", sunny - 60.0, 0.0, 30.0),
        ("grass", crest - 60.0, 9.5, 20.0),
    ] {
        if let Some(mut tour) = Tour::begin(studio, car, distance, lane, speed) {
            tour.go(studio, 2.2, speed, lane);
            tour.draw(studio, name)?;
            compare(&mut tour, studio, car);
        }
    }
    // Before a wall, which would be between the camera and the car.
    if let Some(mut tour) = Tour::begin(studio, car, crest, 11.8, 0.0) {
        let across = tour.road.frame(crest).left * -1.0;
        let place = tour.road.frame(crest);
        tour.drive.state = sim::standing(car, &tour.road, place.position + place.across * 11.8, across);
        tour.drive.latest = tour.drive.observer.begin(car, &tour.road, &tour.drive.state);
        tour.drive.previous = tour.drive.latest;
        tour.look(studio, 0.0);
        tour.draw(studio, "wall")?;
    }
    if let Some(mut tour) = Tour::begin(studio, car, deepest, 0.0, 30.0) {
        // In the air, with its nose up.
        for snapshot in [&mut tour.drive.previous, &mut tour.drive.latest] {
            snapshot.body.position.z += 1.2;
            snapshot.body.orientation = snapshot.body.orientation.times(Quat::about(vec3(0.0, 1.0, 0.0), -0.12));
            for wheel in &mut snapshot.wheels {
                wheel.load = 0.0;
                wheel.centre.z -= 0.06;
            }
        }
        tour.look(studio, 0.0);
        tour.draw(studio, "air")?;
    }
    Ok(())
}

/// How well `look`, which goes by the wheels, agrees with `look_on`, which knows the road.
fn compare(tour: &mut Tour, studio: &Studio, car: &Car) {
    let mut blind = studio.viewer(car);
    blind.set_scenery(studio.scenery.clone());
    let mut seeing = studio.viewer(car);
    seeing.set_scenery(studio.scenery.clone());
    let (a, b, size) = (&tour.drive.previous, &tour.drive.latest, studio.size());
    let guess = blind.look(a, b, 0.5, 0.0, size, &studio.meshes);
    let known = seeing.look_on(&tour.road, a, b, 0.5, 0.0, size, &studio.meshes);
    // The body's shadow is the second draw. Its place says where the plane is.
    let (p, q) = (guess.draws[1].transform, known.draws[1].transform);
    let gap: Vec<f32> = (12..15).map(|i| 1000.0 * ((p[i] - guess.draws[0].transform[i]) - (q[i] - known.draws[0].transform[i]))).collect();
    println!("  the shadow by the wheels against the one by the road: {gap:.1?} mm");
}

fn timed(name: &str, mut work: impl FnMut() -> usize) {
    let mut times = Vec::new();
    let mut sum = 0;
    for _ in 0..4000 {
        let begin = Instant::now();
        sum += work();
        times.push(begin.elapsed().as_nanos() as f64 * 0.001);
    }
    times.sort_by(|a, b| a.total_cmp(b));
    println!("{name}: median {:.1} us, 99th percentile {:.1} us ({} draws)", times[2000], times[3960], sum / 4000);
}

fn benchmark(studio: &Studio, car: &Car, road: &HillRoad) {
    let mut flat = Drive::at_speed(car, 30.0, 3);
    flat.steps(REST, 0.1);
    let size = studio.size();
    for turns in 0..ANGLES.len() {
        let mut plane = studio.viewer(car);
        let mut hills = studio.viewer(car);
        hills.set_scenery(studio.scenery.clone());
        for _ in 0..turns {
            plane.next_angle();
            hills.next_angle();
        }
        let angle = ANGLES[turns];
        timed(&format!("look on the plane, {angle}"), || {
            plane.look(&flat.previous, &flat.latest, 0.5, 0.016, size, &studio.meshes).draws.len()
        });
        if let Some(tour) = Tour::begin(studio, car, 500.0, 0.0, 30.0) {
            let (a, b) = (&tour.drive.previous, &tour.drive.latest);
            timed(&format!("look on the hills, {angle}"), || hills.look(a, b, 0.5, 0.016, size, &studio.meshes).draws.len());
            timed(&format!("look_on the hills, {angle}"), || hills.look_on(road, a, b, 0.5, 0.016, size, &studio.meshes).draws.len());
        }
    }
}

fn run(car: &Car, words: &[String], width: u32, height: u32) -> Result<(), Error> {
    let config =
        Config { width, height, audio_rate: 48000, validation: true, headless: true, audio: false, vsync: false };
    let mut backend = Backend::start(&config, "Trailbrake view lab", &words[2])?;
    let mut triangles = Vec::new();
    let mut upload = |shape: &Shape| -> Result<Mesh, Error> {
        let mesh = backend.create_mesh(&shape.vertices, &shape.indices)?;
        triangles.push((mesh, shape.indices.len() / 3));
        Ok(mesh)
    };
    let info = sim::info(car);
    let shapes = view::shapes(&info);
    let meshes = Shapes {
        body: upload(&shapes.body)?,
        wheel: upload(&shapes.wheel)?,
        ground: upload(&shapes.ground)?,
        cone: upload(&shapes.cone)?,
    };
    let details = view::details(&info).try_map(|shape| upload(&shape))?;
    let Some(road) = HillRoad::new() else {
        println!("the road isn't a curve");
        return Ok(());
    };
    let mut scenery = Vec::new();
    let (mut vertices, mut most, mut faces) = (0, 0, 0);
    for part in road.parts() {
        vertices += part.shape.vertices.len();
        faces += part.shape.indices.len() / 3;
        most = most.max(part.shape.vertices.len());
        scenery.push(Placed { mesh: upload(&part.shape)?, origin: part.origin, radius: part.radius });
    }
    println!("the road: {:.0} m, {} pieces, {vertices} vertices, {faces} triangles, at most {most} vertices each", road.length, scenery.len());
    for (name, mesh) in [
        ("body", meshes.body),
        ("wheel", meshes.wheel),
        ("driver", details.driver),
        ("steering wheel", details.steering_wheel),
        ("body shadow", details.body_shadow),
        ("sky", details.sky),
        ("land", details.land),
    ] {
        println!("{name}: {} triangles", triangles.iter().find(|(own, _)| *own == mesh).map_or(0, |(_, count)| *count));
    }
    let mut studio = Studio { backend, meshes, details, scenery, triangles, width, height, folder: words[3].clone() };
    portraits(&mut studio, car)?;
    poses(&mut studio, car)?;
    tours(&mut studio, car, &road)?;
    benchmark(&studio, car, &road);
    println!("validation errors: {}", studio.backend.stats()?.validation_errors);
    studio.backend.close()
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    if words.len() != 4 && words.len() != 6 {
        eprintln!("usage: view_lab CAR_FILE SHADER_FOLDER OUT_FOLDER [WIDTH HEIGHT]");
        return ExitCode::from(2);
    }
    let size = if words.len() == 6 { (words[4].parse(), words[5].parse()) } else { (Ok(1280), Ok(720)) };
    let (Ok(width), Ok(height)) = size else {
        eprintln!("the size has to be two whole numbers");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(&words[1]) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{}: {error}", words[1]);
            return ExitCode::from(2);
        }
    };
    let Ok(car) = car_file::parse_car(&text) else {
        eprintln!("{}: not a car", words[1]);
        return ExitCode::from(2);
    };
    match run(&car, &words, width, height) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:?}");
            ExitCode::FAILURE
        }
    }
}
