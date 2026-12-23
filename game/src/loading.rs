//! The window while the track's picture is made. It answers to the window system all the time, shows how far things are,
//! and can be closed.

use crate::files::{self, Making, NewTrack};
use crate::painter::{graphics, upload};
use input::Devices;
use math::Vec3;
use std::time::Instant;
use tb_backend::Backend;
use tb_types::{Camera, Event, Quad, Scene};
use track::{Piece, Track};
use view::Placed;

/// How much of a frame goes into uploads, in seconds. The rest of a 60th is for the frame itself.
const UPLOAD_TIME: f64 = 0.008;
/// The bar when all pieces are made and none is uploaded.
const MADE: f32 = 0.5;

/// About one for each 10 m of a track.
const MAP_POINTS: usize = 400;

const DARK: [f32; 4] = [0.012, 0.014, 0.018, 1.0];
const RAIL: [f32; 4] = [0.05, 0.055, 0.065, 1.0];
const BAR: [f32; 4] = [0.9, 0.42, 0.02, 1.0];

pub struct Loaded {
    pub track: NewTrack,
    pub scenery: Vec<Placed>,
    /// Points of the centreline, once round.
    pub outline: Vec<Vec3>,
    pub vertices: usize,
    /// In seconds.
    pub longest_frame: f64,
    /// What the window system last said meanwhile.
    pub last_fullscreen: Option<bool>,
}

/// `None` if the window was closed.
pub fn load(
    backend: &mut Backend,
    devices: &mut Devices,
    making: Making<(NewTrack, Vec<Piece>)>,
) -> Result<Option<Loaded>, String> {
    let mut frames = Frames { before: Instant::now(), longest: 0.0, fullscreen: None };
    while !making.is_done() {
        if !frames.next(backend, devices, 0.0)? {
            return Ok(None);
        }
    }
    let (track, mut pieces) = making.take()?;
    let count = pieces.len();
    let mut scenery = Vec::new();
    let mut vertices = 0;
    let mut began = Instant::now();
    // Each piece gives its memory back as soon as the GPU has it.
    while let Some(piece) = pieces.pop() {
        let mesh = upload(backend, &piece.shape)?;
        vertices += piece.shape.vertices.len();
        scenery.push(Placed { mesh, origin: piece.origin, radius: piece.radius });
        if began.elapsed().as_secs_f64() > UPLOAD_TIME {
            let share = scenery.len() as f32 / count as f32;
            if !frames.next(backend, devices, MADE + (1.0 - MADE) * share)? {
                return Ok(None);
            }
            began = Instant::now();
        }
    }
    let outline = outline_of(&track.track);
    Ok(Some(Loaded { track, scenery, outline, vertices, longest_frame: frames.longest, last_fullscreen: frames.fullscreen }))
}

fn outline_of(track: &Track) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in 0..MAP_POINTS {
        points.push(track.centre(track.info().length * i as f64 / MAP_POINTS as f64).position);
    }
    points
}

/// Reads the track before the window opens, and begins with its picture.
pub fn start(path: &str) -> Result<Making<(NewTrack, Vec<Piece>)>, String> {
    Ok(files::start_building(files::read_track(path)?))
}

struct Frames {
    before: Instant,
    longest: f64,
    fullscreen: Option<bool>,
}

impl Frames {
    /// Waits for the screen, so a loop needs no other pause. False if the window is to close.
    fn next(&mut self, backend: &mut Backend, devices: &mut Devices, share: f32) -> Result<bool, String> {
        backend.wait().map_err(graphics)?;
        let mut events = Vec::new();
        backend.poll(&mut events).map_err(graphics)?;
        let mut commands = Vec::new();
        for event in &events {
            devices.handle(event, &mut commands);
            match *event {
                Event::Quit => return Ok(false),
                Event::Fullscreen(is_fullscreen) => self.fullscreen = Some(is_fullscreen),
                _ => {}
            }
        }
        let stats = backend.stats().map_err(graphics)?;
        let (width, height) = (stats.width as f32, stats.height as f32);
        let (x, y, w, h) = (0.35 * width, 0.5 * height, 0.3 * width, (0.006 * height).max(2.0));
        let quads = [Quad::plain(x, y, w, h, RAIL), Quad::plain(x, y, w * share.clamp(0.02, 1.0), h, BAR)];
        let scene = Scene { camera: &camera(), draws: &[], lines: &[], quads: &quads };
        if backend.draw(&scene).map_err(graphics)? == tb_backend::Frame::Skipped {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let now = Instant::now();
        self.longest = self.longest.max(now.duration_since(self.before).as_secs_f64());
        self.before = now;
        Ok(true)
    }
}

/// It sees nothing but the colour behind everything.
fn camera() -> Camera {
    Camera {
        view_projection: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        sun_direction: [0.0, 0.0, 1.0],
        ambient: 1.0,
        clear_colour: DARK,
        haze_colour: [0.0; 3],
        haze_density: 0.0,
    }
}
