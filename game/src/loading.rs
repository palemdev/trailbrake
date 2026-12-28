//! The window while the track's picture is made. It answers to the window system all the time, shows how far things are,
//! and can be closed.

use crate::files::{self, Built, LooksFrom, Making, NewTrack};
use crate::monitors::Middle;
use crate::painter::{discard_track, graphics, plant, upload, upload_looks, Looks};
use input::Devices;
use math::Vec3;
use scenery::Piece;
use std::time::Instant;
use tb_backend::Backend;
use tb_types::{Camera, Event, Headset, Mirror, Quad, Scene, Weather};
use track::Track;
use view::{Placed, Woods};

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
    pub woods: Woods,
    /// For the next track.
    pub looks: Looks,
    /// Points of the centreline, once round.
    pub outline: Vec<Vec3>,
    pub vertices: usize,
}

/// Gives the picture of a track to the graphics card, and `there` is what it has already. `None` if the window was closed.
/// If it fails, the card has none of the track. `failing` is `--fail-track`.
pub fn load(
    backend: &mut Backend,
    devices: &mut Devices,
    frames: &mut Frames,
    built: Built,
    there: Option<Looks>,
    failing: Option<u64>,
) -> Result<Option<Loaded>, String> {
    let Built { track, mut pieces, trees, looks } = built;
    let (looks, corners) = match (looks, there) {
        (_, Some(there)) => (there, 0),
        (Some(looks), None) => upload_looks(backend, looks)?,
        (None, None) => return Err(String::from("the images of the world are missing")),
    };
    let woods = plant(&looks, &track, trees, &mut pieces);
    let mut scenery = Vec::new();
    match upload_pieces(backend, devices, frames, pieces, &mut scenery, failing) {
        Ok(Some(vertices)) => {
            let outline = outline_of(&track.track);
            Ok(Some(Loaded { track, scenery, woods, looks, outline, vertices: corners + vertices }))
        }
        Ok(None) => Ok(None),
        Err(message) => {
            // It says only the first thing that went wrong.
            let _ = discard_track(backend, &scenery);
            Err(message)
        }
    }
}

/// Gives the number of vertices, or `None` if the window was closed.
fn upload_pieces(
    backend: &mut Backend,
    devices: &mut Devices,
    frames: &mut Frames,
    mut pieces: Vec<Piece>,
    scenery: &mut Vec<Placed>,
    failing: Option<u64>,
) -> Result<Option<usize>, String> {
    let count = pieces.len();
    let mut vertices = 0;
    let mut began = Instant::now();
    // Each piece gives its memory back as soon as the GPU has it.
    while let Some(piece) = pieces.pop() {
        if failing == Some(scenery.len() as u64) {
            return Err(String::from("the graphics card doesn't take the track, as --fail-track asks"));
        }
        let mesh = upload(backend, &piece.shape)?;
        vertices += piece.shape.vertices.len();
        scenery.push(Placed { mesh, origin: piece.origin, radius: piece.radius, casts: piece.casts, flags: piece.flags });
        if began.elapsed().as_secs_f64() > UPLOAD_TIME {
            let share = scenery.len() as f32 / count as f32;
            if !frames.next(backend, devices, MADE + (1.0 - MADE) * share)? {
                return Ok(None);
            }
            began = Instant::now();
        }
    }
    Ok(Some(vertices))
}

pub fn outline_of(track: &Track) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in 0..MAP_POINTS {
        points.push(track.centre(track.info().length * i as f64 / MAP_POINTS as f64).position);
    }
    points
}

/// Reads the track before the window opens, and begins with its picture.
pub fn start(path: &str, weather: Weather, images: &str) -> Result<Making<Built>, String> {
    Ok(files::start_building(files::read_track(path, weather)?, LooksFrom::Folder(String::from(images))))
}

/// Those of the window meanwhile.
pub struct Frames {
    before: Instant,
    /// In seconds.
    pub longest: f64,
    /// What the window system said last.
    pub fullscreen: Option<bool>,
    /// The window lies over three monitors, and the bar is on the middle one.
    has_three: bool,
    /// All that happened, for the pages.
    pub events: Vec<Event>,
}

impl Frames {
    pub fn new(has_three: bool) -> Frames {
        Frames { before: Instant::now(), longest: 0.0, fullscreen: None, has_three, events: Vec::new() }
    }

    /// Until it is made. `None` if the window was closed.
    pub fn wait<T>(&mut self, backend: &mut Backend, devices: &mut Devices, making: Making<T>) -> Result<Option<T>, String> {
        while !making.is_done() {
            if !self.next(backend, devices, 0.0)? {
                return Ok(None);
            }
        }
        making.take().map(Some)
    }

    /// Waits for the screen, so a loop needs no other pause. False if the window is to close.
    fn next(&mut self, backend: &mut Backend, devices: &mut Devices, share: f32) -> Result<bool, String> {
        backend.wait().map_err(graphics)?;
        let mut events = Vec::new();
        backend.poll(&mut events).map_err(graphics)?;
        let mut commands = Vec::new();
        for event in &events {
            // The mouse has nothing to steer yet.
            if !matches!(event, Event::MouseMove { .. } | Event::MouseButton { down: true, .. }) {
                devices.handle(event, &mut commands);
            }
            match *event {
                Event::Quit => return Ok(false),
                Event::Fullscreen(is_fullscreen) => self.fullscreen = Some(is_fullscreen),
                _ => {}
            }
        }
        self.events.append(&mut events);
        let stats = backend.stats().map_err(graphics)?;
        // It shows nothing before it was asked where the eyes are.
        let is_worn = backend.headset().map_err(graphics)?.wants_picture && backend.eyes().map_err(graphics)?.is_some();
        // On a big screen, since there is no car yet.
        let headset = if is_worn { view::screen_of(view::PANE) } else { Headset::NONE };
        let window = if is_worn { view::PANE } else { (stats.width, stats.height) };
        let Middle { size, beside } = Middle::of(window, self.has_three && !is_worn);
        let (width, height) = (size.0 as f32, size.1 as f32);
        let (x, y, w, h) = (beside.0 as f32 + 0.35 * width, 0.5 * height, 0.3 * width, (0.006 * height).max(2.0));
        let quads = [Quad::plain(x, y, w, h, RAIL), Quad::plain(x, y, w * share.clamp(0.02, 1.0), h, BAR)];
        let camera = Camera::blank(DARK);
        let scene = Scene { camera: &camera, draws: &[], lines: &[], quads: &quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &headset };
        if backend.draw(&scene).map_err(graphics)? == tb_backend::Frame::Skipped {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let now = Instant::now();
        self.longest = self.longest.max(now.duration_since(self.before).as_secs_f64());
        self.before = now;
        Ok(true)
    }
}
