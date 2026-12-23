//! Draws the simulated car in a few poses, from all three angles, into raw images.
//!
//!     tools/rbuild build //game/view/lab:view_lab //backend:shaders
//!     tools/offscreen bazel-bin/game/view/lab/view_lab CAR_FILE SHADER_FOLDER OUT_FOLDER [WIDTH HEIGHT]
//!
//! Each image is OUT_FOLDER/NAME.rgba. `magick -size 1280x720 -depth 8 NAME.rgba NAME.png` makes a PNG of it.

use play::Snapshot;
use s2_math::{vec3, Quat, ZERO};
use s2_sim::{Car, ControlInput, Feedback, Plane, State, DT};
use std::process::ExitCode;
use tb_backend::{Backend, Config, Error, Mesh, Scene};
use view::{Shape, Shapes, Viewer};

const REST: ControlInput = ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 };

/// The car as `session` runs it, with the last two ticks.
struct Drive {
    car: Car,
    surface: Plane,
    previous: Snapshot,
    latest: Snapshot,
}

impl Drive {
    fn new(car: &Car) -> Drive {
        let state = s2_sim::initial(car);
        let feedback = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO };
        let still = Snapshot { state, epoch: 0, wheel_angle: [0.0; 4], control: REST, feedback };
        Drive { car: car.clone(), surface: Plane { normal: vec3(0.0, 0.0, 1.0), grip: 1.0 }, previous: still, latest: still }
    }

    /// Rolls straight ahead in a gear that suits the speed.
    fn at_speed(car: &Car, speed: f64, gear: i32) -> Drive {
        let mut drive = Drive::new(car);
        let state: &mut State = &mut drive.latest.state;
        state.chassis.velocity = vec3(speed, 0.0, 0.0);
        state.powertrain.wheel_spin = [speed / 0.302; 4];
        state.powertrain.gear = gear;
        state.powertrain.next_gear = gear;
        let ratio = car.powertrain.gear_ratios[(gear - 1) as usize] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = speed / 0.302 * ratio;
        drive
    }

    fn step(&mut self, control: ControlInput) {
        self.previous = self.latest;
        let next = &mut self.latest;
        match s2_sim::step(&self.car, &self.surface, &mut next.state, &control) {
            Ok(feedback) => next.feedback = feedback,
            Err(fault) => println!("fault: {fault:?}"),
        }
        next.control = control;
        for i in 0..4 {
            let turned = next.wheel_angle[i] + next.state.powertrain.wheel_spin[i] * DT;
            next.wheel_angle[i] = turned.rem_euclid(2.0 * std::f64::consts::PI);
        }
    }

    fn steps(&mut self, control: ControlInput, seconds: f64) {
        for _ in 0..(seconds / DT) as usize {
            self.step(control);
        }
    }

    /// The driver's steering and the car's place, but sliding: the car points `angle` to the left of where it goes.
    fn turned(&mut self, angle: f64) {
        for snapshot in [&mut self.previous, &mut self.latest] {
            let chassis = &mut snapshot.state.chassis;
            chassis.orientation = Quat::about(vec3(0.0, 0.0, 1.0), angle).times(chassis.orientation);
        }
    }
}

struct Studio {
    backend: Backend,
    meshes: Shapes<Mesh>,
    width: u32,
    height: u32,
    folder: String,
}

impl Studio {
    fn upload(backend: &mut Backend, name: &str, shape: &Shape) -> Result<Mesh, Error> {
        println!("{name}: {} vertices, {} triangles", shape.vertices.len(), shape.indices.len() / 3);
        backend.create_mesh(&shape.vertices, &shape.indices)
    }

    fn draw(&mut self, name: &str, viewer: &mut Viewer, drive: &Drive, frame_time: f64) -> Result<(), Error> {
        let size = (self.width, self.height);
        let picture = viewer.look(&drive.previous, &drive.latest, 0.5, frame_time, size, &self.meshes);
        let scene = Scene { camera: &picture.camera, draws: &picture.draws, lines: &picture.lines, quads: &[] };
        let mut rgba = vec![0u8; (self.width * self.height * 4) as usize];
        self.backend.draw_offscreen(self.width, self.height, &scene, &mut rgba)?;
        println!("{name}: {} draws, {} lines", picture.draws.len(), picture.lines.len() / 2);
        if let Err(error) = std::fs::write(&format!("{}/{name}.rgba", self.folder), &rgba) {
            println!("{name}: {error}");
        }
        Ok(())
    }

    /// From all three angles, with a camera that has settled.
    fn draw_all(&mut self, name: &str, drive: &Drive) -> Result<(), Error> {
        let mut viewer = Viewer::new(&drive.car);
        for angle in ["chase", "cockpit", "top"] {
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
    println!("corner: {:?}", corner.latest.feedback.acceleration);
    studio.draw_all("corner", &corner)?;

    let mut brake = Drive::at_speed(car, 45.0, 4);
    brake.steps(ControlInput { throttle: 0.3, ..REST }, 0.5);
    brake.steps(ControlInput { brake: 0.65, ..REST }, 0.6);
    println!("brake: {:?}", brake.latest.feedback.acceleration);
    studio.draw_all("brake", &brake)?;

    for (name, degrees) in [("slide", 20.0f64), ("spin", 60.0)] {
        // To the left, with the wheels turned against it.
        let mut slide = Drive::at_speed(car, 22.0, 3);
        slide.steps(ControlInput { steering: 0.15, throttle: 0.35, ..REST }, 1.5);
        let now = slide.latest.state.chassis;
        let ahead = now.orientation.rotate(vec3(1.0, 0.0, 0.0));
        let slips = now.velocity.y.atan2(now.velocity.x) - ahead.y.atan2(ahead.x);
        slide.turned(degrees * std::f64::consts::PI / 180.0 + slips);
        slide.previous.control.steering = -0.45;
        slide.latest.control.steering = -0.45;
        studio.draw_all(name, &slide)?;
    }

    let mut fast = Drive::at_speed(car, 60.0, 5);
    fast.steps(ControlInput { throttle: 1.0, ..REST }, 2.0);
    studio.draw_all("fast", &fast)
}

fn run(car: &Car, words: &[String], width: u32, height: u32) -> Result<(), Error> {
    let config =
        Config { width, height, audio_rate: 48000, validation: true, headless: true, audio: false, vsync: false };
    let mut backend = Backend::start(&config, "Trailbrake view lab", &words[2])?;
    let shapes = view::shapes(car);
    let meshes = Shapes {
        body: Studio::upload(&mut backend, "body", &shapes.body)?,
        wheel: Studio::upload(&mut backend, "wheel", &shapes.wheel)?,
        ground: Studio::upload(&mut backend, "ground", &shapes.ground)?,
        cone: Studio::upload(&mut backend, "cone", &shapes.cone)?,
    };
    let mut studio = Studio { backend, meshes, width, height, folder: words[3].clone() };
    poses(&mut studio, car)?;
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
    let Ok(car) = s2_data::parse_car(&text) else {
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
