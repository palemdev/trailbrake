//! The loop of the main thread, which owns the window. The car runs on the thread of `session`.

use crate::options::Options;
use crate::picture;
use crate::rumble::Rumble;
use crate::script::Driver;
use crate::statistics::Statistics;
use hud::Hud;
use input::Devices;
use play::{Command, Phase, RawInput};
use s2_math::vec3;
use s2_sim::{Car, Plane};
use session::{Reading, Session};
use std::thread;
use std::time::{Duration, Instant};
use tb_backend::{Backend, Config, Error, Event, Frame, Mesh, Scene, Texture, Vertex};
use view::{Picture, Shape, Shapes, Viewer};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The backend doesn't wait for the screen when it skips a frame, so the loop does.
const HIDDEN_PAUSE_MS: u64 = 10;

/// All that turns a reading into a frame.
struct Painter {
    viewer: Viewer,
    hud: Hud,
    meshes: Shapes<Mesh>,
}

impl Painter {
    fn paint(&mut self, reading: &Reading, frame_time: f64, frames_per_second: f64, size: (u32, u32)) -> (Picture, Vec<tb_backend::Quad>) {
        let Reading { previous, latest, share, phase } = reading;
        // The camera's springs stop with the car. They would swing on in the still picture, and lag after the pause.
        let camera_time = if *phase == Phase::Running { frame_time } else { 0.0 };
        let picture = self.viewer.look(previous, latest, *share, camera_time, size, &self.meshes);
        (picture, self.hud.quads(latest, *phase, frames_per_second, size))
    }
}

/// Gives the statistics, or says what went wrong.
pub fn play(options: &Options, car: Car) -> Result<String, String> {
    let config = Config {
        width: WIDTH,
        height: HEIGHT,
        audio_rate: 48000,
        validation: options.validation,
        headless: false,
        audio: false,
        vsync: true,
    };
    let mut backend = match Backend::start(&config, &options.name, &options.shaders) {
        Ok(backend) => backend,
        Err(Error::File) => return Err(format!("the shaders in {} are missing or damaged", options.shaders)),
        Err(error) => return Err(format!("can't open the window: {error:?}")),
    };
    match driven(&mut backend, options, car) {
        Ok(report) => match backend.close() {
            Ok(()) => Ok(report),
            Err(error) => Err(format!("{report}\nthe backend didn't end well: {error:?}")),
        },
        // The backend ends when it is dropped, and the session has ended already.
        Err(message) => Err(message),
    }
}

fn graphics(error: Error) -> String {
    match error {
        Error::DeviceLost => String::from("the graphics card stopped responding"),
        _ => format!("the backend failed: {error:?}"),
    }
}

fn uploaded(backend: &mut Backend, shape: &Shape) -> Result<Mesh, String> {
    let made = if shape.vertices.is_empty() || shape.indices.is_empty() {
        // The backend refuses a mesh with nothing in it, so this is a triangle without an area.
        let corner = Vertex { position: [0.0; 3], normal: [0.0, 0.0, 1.0], colour: [0.0; 4] };
        backend.create_mesh(&[corner; 3], &[0, 1, 2])
    } else {
        backend.create_mesh(&shape.vertices, &shape.indices)
    };
    made.map_err(graphics)
}

fn painter(backend: &mut Backend, car: &Car) -> Result<Painter, String> {
    let shapes = view::shapes(car);
    let meshes = Shapes {
        body: uploaded(backend, &shapes.body)?,
        wheel: uploaded(backend, &shapes.wheel)?,
        ground: uploaded(backend, &shapes.ground)?,
        cone: uploaded(backend, &shapes.cone)?,
    };
    let letters = hud::letters();
    let texture: Texture = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(graphics)?;
    Ok(Painter { viewer: Viewer::new(car), hud: Hud::new(car, texture), meshes })
}

/// What the events ask for. Quitting and the focus are handled here as well as by `input`. Either may ask twice.
fn take_events(backend: &mut Backend, devices: &mut Devices, commands: &mut Vec<Command>) -> Result<(), String> {
    let mut events = Vec::new();
    backend.poll(&mut events).map_err(graphics)?;
    for event in &events {
        devices.handle(event, commands);
        match event {
            Event::Quit => commands.push(Command::Quit),
            Event::Focus(false) | Event::Minimised(true) => commands.push(Command::Pause),
            _ => {}
        }
    }
    Ok(())
}

/// False if the game is to end.
fn obey(commands: &[Command], session: &Session, viewer: &mut Viewer) -> bool {
    for command in commands {
        match command {
            Command::Quit => return false,
            Command::Reset => session.reset(),
            Command::Pause => session.set_paused(true),
            Command::TogglePause => match session.read().phase {
                Phase::Running => session.set_paused(true),
                Phase::Paused => session.set_paused(false),
                Phase::Faulted => {}
            },
            Command::NextCamera => viewer.next_angle(),
        }
    }
    true
}

fn driven(backend: &mut Backend, options: &Options, car: Car) -> Result<String, String> {
    let mut painter = painter(backend, &car)?;
    let mut devices = Devices::new();
    let mut script = options.script.map(Driver::new);
    let mut rumble = Rumble::new();
    let mut statistics = Statistics::new();
    let powertrain = car.powertrain.clone();
    let ground = Plane { normal: vec3(0.0, 0.0, 1.0), grip: 1.0 };
    let Some(session) = Session::start(car, ground) else {
        return Err(String::from("the car isn't valid"));
    };
    // The driver begins when ready, and the pause lists the controls.
    session.set_paused(script.is_none() && !options.go);

    let start = Instant::now();
    let mut read_at = start;
    let mut was_shown = false;
    let mut frames = 0;
    let mut commands = Vec::new();
    while options.frames.is_none_or(|most| frames < most) {
        commands.clear();
        // First of all, so that the picture shows what the driver does now and not a frame ago.
        backend.wait().map_err(graphics)?;
        take_events(backend, &mut devices, &mut commands)?;
        let mut raw: RawInput = devices.raw();
        if let Some(driver) = &mut script {
            // A script doesn't care about the focus or the keys, but the window can still be closed.
            commands.retain(|command| *command == Command::Quit);
            raw = driver.next(start.elapsed().as_secs_f64(), &session.read().latest, &powertrain, &mut commands);
        }
        // Before the commands, so that a reset knows of the shifts that came with it and doesn't apply them.
        session.drive(&raw);
        if !obey(&commands, &session, &mut painter.viewer) {
            break;
        }

        let reading = session.read();
        let now = Instant::now();
        let frame_time = now.duration_since(read_at).as_secs_f64();
        read_at = now;
        statistics.read(&reading, frame_time);
        rumble.feed(backend, devices.pad(), &reading.latest, reading.phase, frame_time);

        let stats = backend.stats().map_err(graphics)?;
        let size = (stats.width.max(1), stats.height.max(1));
        let (picture, quads) = painter.paint(&reading, frame_time, statistics.frames_per_second(), size);
        let scene = Scene { camera: &picture.camera, draws: &picture.draws, lines: &picture.lines, quads: &quads };
        let is_shown = backend.draw(&scene).map_err(graphics)? == Frame::Shown;
        if is_shown && was_shown {
            statistics.shown(frame_time, read_at.elapsed().as_secs_f64());
        }
        if !is_shown {
            thread::sleep(Duration::from_millis(HIDDEN_PAUSE_MS));
        }
        was_shown = is_shown;
        frames += 1;
    }

    if let Some(path) = &options.picture {
        take_picture(backend, &mut painter, &session.read(), statistics.frames_per_second(), path)?;
    }
    let timing = session.stop();
    Ok(statistics.report(&backend.stats().map_err(graphics)?, &timing))
}

fn take_picture(backend: &mut Backend, painter: &mut Painter, reading: &Reading, frames_per_second: f64, path: &str) -> Result<(), String> {
    let (picture, quads) = painter.paint(reading, 0.0, frames_per_second, (WIDTH, HEIGHT));
    let scene = Scene { camera: &picture.camera, draws: &picture.draws, lines: &picture.lines, quads: &quads };
    let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    backend.draw_offscreen(WIDTH, HEIGHT, &scene, &mut rgba).map_err(graphics)?;
    picture::write(path, WIDTH, HEIGHT, &rgba)
}
