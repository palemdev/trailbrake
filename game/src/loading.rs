//! The window while the track's picture is made. It answers to the window system all the time, shows how far things are,
//! and can be closed.

use crate::files::{self, Built, LooksFrom, Making, NewTrack, Preview, Progress};
use crate::painter::{discard_track, graphics, plant, upload, upload_looks, upload_photo, upload_pools, Looks, Photo};
use curtain::{Curtain, Facts, Goal};
use input::Devices;
use scenery::{Piece, Post};
use std::time::Instant;
use tb_backend::Backend;
use tb_types::{Camera, Event, Headset, Mirror, Scene, Weather};
use view::{Middle, Placed, Woods};

/// Which share of the time from one image to the next goes into uploads. With more, some images come late, and the line
/// jerks.
const UPLOAD_SHARE: f64 = 0.5;
/// The time between two images is taken to be between these, in s.
const SHORTEST: f64 = 1.0 / 240.0;
const USUAL: f64 = 1.0 / 60.0;
/// The share of the work when all pieces are made and none is uploaded.
pub const MADE: f64 = 0.85;
/// The longest that one frame counts for the animation, in s. The first one alone takes some 0.1 s, and the line would
/// jump after it.
const LONGEST: f64 = 0.034;

/// A track whose picture is being made, and how far that is.
pub type Begun = (Making<Built>, Progress);

pub struct Loaded {
    pub track: NewTrack,
    pub scenery: Vec<Placed>,
    pub woods: Woods,
    pub photo: Photo,
    /// Cameras beside the track.
    pub posts: Vec<Post>,
    pub pools: Option<view::Pools>,
    /// For the next track.
    pub looks: Looks,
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
    let Built { track, mut pieces, trees, posts, pools, looks, photo } = built;
    let (looks, corners) = match (looks, there) {
        (_, Some(there)) => (there, 0),
        (Some(looks), None) => upload_looks(backend, looks)?,
        (None, None) => return Err(String::from("the images of the world are missing")),
    };
    let photo = upload_photo(backend, photo)?;
    let woods = plant(&looks, &photo, &track, trees, &mut pieces);
    let mut scenery = Vec::new();
    match upload_pieces(backend, devices, frames, pieces, &mut scenery, failing) {
        Ok(Some(vertices)) => {
            let pools = match upload_pools(backend, pools) {
                Ok(pools) => pools,
                Err(message) => {
                    let _ = discard_track(backend, &scenery, &photo);
                    return Err(message);
                }
            };
            Ok(Some(Loaded { track, scenery, woods, photo, posts, pools, looks, vertices: corners + vertices }))
        }
        Ok(None) => Ok(None),
        Err(message) => {
            // It says only the first thing that went wrong.
            let _ = discard_track(backend, &scenery, &photo);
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
        scenery.push(Placed { mesh, origin: piece.origin, radius: piece.radius, level: piece.level, casts: piece.casts, flags: piece.flags, when: crate::painter::when(piece.when) });
        if began.elapsed().as_secs_f64() > UPLOAD_SHARE * frames.interval {
            let share = scenery.len() as f64 / count as f64;
            if !frames.next(backend, devices, MADE + (1.0 - MADE) * share)? {
                return Ok(None);
            }
            began = Instant::now();
        }
    }
    Ok(Some(vertices))
}

/// For the curtain.
pub fn facts(name: &str, preview: Preview) -> Facts {
    Facts { name: String::from(name), length: preview.length, corners: Some(preview.corners.len()).filter(|count| *count > 0), outline: preview.outline }
}

/// Reads the track before the window opens, and begins with its picture.
pub fn start(path: &str, cars: &str, weather: Weather, images: &str) -> Result<Begun, String> {
    let progress = Progress::new();
    Ok((files::start_building(files::read_track(path, cars, weather)?, LooksFrom::Folder(String::from(images)), &progress), progress))
}

/// Those of the window meanwhile.
pub struct Frames {
    before: Instant,
    /// In seconds.
    pub longest: f64,
    /// What the window system said last.
    pub fullscreen: Option<bool>,
    /// The window lies over three monitors, and the outline is on the middle one.
    has_three: bool,
    /// The monitor's, from one image to the next, in s.
    interval: f64,
    /// How long the last frame took.
    last: f64,
    pub curtain: Curtain,
    /// All that happened, for the pages.
    pub events: Vec<Event>,
}

impl Frames {
    pub fn new(has_three: bool, curtain: Curtain) -> Frames {
        Frames { before: Instant::now(), longest: 0.0, fullscreen: None, has_three, interval: USUAL, last: USUAL, curtain, events: Vec::new() }
    }

    /// Those of another track, with the same curtain. The window may be on another monitor by now.
    pub fn begin_again(&mut self, has_three: bool) {
        (self.before, self.longest, self.fullscreen, self.has_three) = (Instant::now(), 0.0, None, has_three);
        (self.interval, self.last) = (USUAL, USUAL);
        self.events.clear();
    }

    /// Until the track with this name is made. `None` if the window was closed.
    pub fn wait<T>(
        &mut self,
        backend: &mut Backend,
        devices: &mut Devices,
        making: Making<T>,
        progress: &Progress,
        name: &str,
    ) -> Result<Option<T>, String> {
        while !making.is_done() {
            self.tell(name, progress);
            if !self.next(backend, devices, MADE * progress.share())? {
                return Ok(None);
            }
        }
        self.tell(name, progress);
        making.take().map(Some)
    }

    fn tell(&mut self, name: &str, progress: &Progress) {
        if self.curtain.wants_facts(name) {
            let facts = progress.preview().map(|preview| facts(name, preview));
            self.curtain.show(name, facts.as_ref());
        }
    }

    /// Until the animation at the start of the game has had its time. False if the window was closed.
    pub fn finish(&mut self, backend: &mut Backend, devices: &mut Devices) -> Result<bool, String> {
        while !self.curtain.is_done() {
            if !self.next(backend, devices, 1.0)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Waits for the screen, so a loop needs no other pause. False if the window is to close.
    fn next(&mut self, backend: &mut Backend, devices: &mut Devices, share: f64) -> Result<bool, String> {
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
                Event::Key { down: true, .. }
                | Event::MouseButton { down: true, .. }
                | Event::PadButton { down: true, .. }
                | Event::WheelButton { down: true, .. } => self.curtain.skip(),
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
        self.curtain.pass(self.before.elapsed().as_secs_f64().min(LONGEST), Goal::Dark, share);
        let mut quads = self.curtain.quads(size);
        for quad in &mut quads {
            quad.x += beside.0 as f32;
        }
        let camera = Camera::blank(curtain::DARK);
        let scene = Scene { camera: &camera, draws: &[], lines: &[], quads: &quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &headset };
        let is_hidden = backend.draw(&scene).map_err(graphics)? == tb_backend::Frame::Skipped;
        if is_hidden {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let now = Instant::now();
        let took = now.duration_since(self.before).as_secs_f64();
        self.longest = self.longest.max(took);
        // After a late image, the next one may come early, so two of them count. A hidden window doesn't wait for the monitor.
        if !is_hidden {
            self.interval = self.interval.min(0.5 * (self.last + took)).max(SHORTEST);
        }
        self.last = if is_hidden { USUAL } else { took };
        self.before = now;
        Ok(true)
    }
}
