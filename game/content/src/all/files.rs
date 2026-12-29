//! Cars and tracks from their files, and what the picture needs of them. Whatever may take longer than a frame has a
//! thread of its own.

use crate::bodywork::{CarShapes, Models};
use crate::complain;
use coach::Corner;
use crate::racing::groove_of;
use replay::{CarFile, TrackFile};
use sim::Car;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use math::Vec3;
use tb_types::{CarInfo, Weather};
use scenery::{ImageFile, Piece, Pools, Post, Scene, Tree, TreeShape};
use tb_types::Images;
use track::Track;

/// A valid car with all that the main thread needs of it.
pub struct NewCar {
    pub car: Car,
    /// See `laps::number_of_car`.
    pub number: u64,
    /// `None` if it is too long for a recording.
    pub file: Option<CarFile>,
    /// What its file says.
    pub text: String,
    pub info: CarInfo,
    pub shapes: CarShapes,
}

/// On the tyres for this weather. The message of a failure begins with the file and the line.
pub fn read_car(path: &str, models: &Models, weather: Weather) -> Result<NewCar, String> {
    let BareCar { car, number, file, text, info } = read_bare_car(path, weather)?;
    let shapes = models.find(path, &info);
    if file.is_none() {
        complain(&format!("{path} is too long to be recorded, so the drive isn't"));
    }
    Ok(NewCar { car, number, file, text, info, shapes })
}

/// The same without its picture, which doesn't go by the weather.
pub fn read_bare_car(path: &str, weather: Weather) -> Result<BareCar, String> {
    let (car, text) = parsed("car", path, car_file::parse_car)?;
    let car = car.for_weather(weather);
    let info = sim::info_in(&car, weather);
    Ok(BareCar { car, number: laps::number_of_car(&text, weather), file: CarFile::new(&text), text, info })
}

pub struct NewTrack {
    pub track: Track,
    /// See `laps::number_of_track`.
    pub number: u64,
    pub file: TrackFile,
    /// What stands beside it, and where the rubber lies on it.
    pub scene: Scene,
    pub preview: Preview,
    /// Of its file, with the file's name.
    pub source: (String, String),
}

impl NewTrack {
    /// The same one in another weather, whose picture has the same shapes. It has no scene, which that picture was made of.
    pub fn in_weather(&self, weather: Weather) -> NewTrack {
        let (name, text) = &self.source;
        NewTrack {
            track: self.track.clone().in_weather(weather),
            number: laps::number_of_track(text, weather),
            file: TrackFile::new(name, text, weather),
            scene: Scene::default(),
            preview: self.preview.clone(),
            source: self.source.clone(),
        }
    }
}

/// A car without its picture.
pub struct BareCar {
    pub car: Car,
    pub number: u64,
    pub file: Option<CarFile>,
    pub text: String,
    pub info: CarInfo,
}

/// `cars` is the content's folder for them.
pub fn read_track(path: &str, cars: &str, weather: Weather) -> Result<NewTrack, String> {
    let (track, text) = parsed("track", path, track::parse_track)?;
    let track = track.in_weather(weather);
    let (_, name) = parts(path);
    let (scene, preview) = (read_scene(path, &track).with_groove(groove_of(&track, path, cars)), Preview::of(path, &track));
    let file = TrackFile::new(name, &text, weather);
    let source = (String::from(name), text);
    Ok(NewTrack { track, number: laps::number_of_track(&source.1, weather), file, scene, preview, source })
}

/// From the file beside the track's that ends in `.scene`. Without a good one, there are only walls and stands.
fn read_scene(path: &str, track: &Track) -> Scene {
    let path = format!("{}.scene", path.strip_suffix(".track").unwrap_or(path));
    if !std::path::Path::new(&path).exists() {
        return Scene::default();
    }
    let read = std::fs::read_to_string(&path).map_err(|error| error.to_string());
    match read.and_then(|text| scenery::read_scene(&text, track.info().length).map_err(|error| error.to_string())) {
        Ok(scene) => scene,
        Err(error) => {
            complain(&format!("{path}: {error}, so there is little beside the track"));
            Scene::default()
        }
    }
}

/// The folder that a path names, if it does, and the file's name. Windows takes two characters between them.
pub fn parts(path: &str) -> (Option<&str>, &str) {
    match path.rfind(|c: char| c == '/' || c == std::path::MAIN_SEPARATOR) {
        Some(at) => (Some(&path[..at]), &path[at + 1..]),
        None => (None, path),
    }
}

/// The name of a file without its folder and its ending.
pub fn stem(path: &str) -> &str {
    let (_, name) = parts(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// With the file's text.
fn parsed<T, E: Display>(
    what: &str,
    path: &str,
    parse: impl Fn(&str) -> Result<T, E>,
) -> Result<(T, String), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Err(format!("can't read the {what} file {path}: {error}")),
    };
    match parse(&text) {
        Ok(it) => Ok((it, text)),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

/// Something that a thread makes while the main thread goes on.
pub enum Making<T> {
    Thread(JoinHandle<T>),
    /// Made at once, where there are no threads.
    Made(T),
}

impl<T> Making<T> {
    pub fn is_done(&self) -> bool {
        match self {
            Making::Thread(thread) => thread.is_finished(),
            Making::Made(_) => true,
        }
    }

    /// Waits for it if it isn't done.
    pub fn take(self) -> Result<T, String> {
        match self {
            Making::Thread(thread) => thread.join().map_err(|_| String::from("a thread ended early")),
            Making::Made(made) => Ok(made),
        }
    }
}

/// On a thread of its own, except in a browser, which has none.
pub fn making<T: Send + 'static>(make: impl FnOnce() -> T + Send + 'static) -> Making<T> {
    if cfg!(target_family = "wasm") { Making::Made(make()) } else { Making::Thread(thread::spawn(make)) }
}

/// Reads a car's file, and its model's, beside the game.
pub fn start_reading(path: &str, models: &Models, weather: Weather) -> Making<Result<NewCar, String>> {
    let (path, models) = (String::from(path), models.clone());
    making(move || read_car(&path, &models, weather))
}

/// What one can show of a track as soon as its file is read.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    /// In m.
    pub length: f64,
    /// Empty if no file has them.
    pub corners: Vec<Corner>,
    /// Points of the centreline, once round.
    pub outline: Vec<Vec3>,
}

/// About one for each 10 m of a track.
const OUTLINE_POINTS: usize = 400;

impl Preview {
    /// `path` is the track's, beside whose file is that of the corners.
    fn of(path: &str, track: &Track) -> Preview {
        let corners = std::fs::read_to_string(format!("{}.corners", path.strip_suffix(".track").unwrap_or(path)));
        let corners = corners.map_or(Vec::new(), |text| coach::corners_of(&text));
        Preview { length: track.info().length, corners, outline: outline_of(track) }
    }
}

/// Points of the centreline, once round.
pub fn outline_of(track: &Track) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in 0..OUTLINE_POINTS {
        points.push(track.centre(track.info().length * i as f64 / OUTLINE_POINTS as f64).position);
    }
    points
}

/// How far a thread is with a track, for whoever waits for it.
#[derive(Clone)]
pub struct Progress(Arc<Told>);

struct Told {
    /// In thousandths.
    share: AtomicU32,
    has_failed: AtomicBool,
    preview: Mutex<Option<Preview>>,
}

impl Progress {
    pub fn new() -> Progress {
        Progress(Arc::new(Told { share: AtomicU32::new(0), has_failed: AtomicBool::new(false), preview: Mutex::new(None) }))
    }

    /// From 0 to 1, where all is made that the graphics card is to get.
    pub fn share(&self) -> f64 {
        self.0.share.load(Ordering::Relaxed) as f64 * 1e-3
    }

    /// The track can't be read, so none will come.
    pub fn has_failed(&self) -> bool {
        self.0.has_failed.load(Ordering::Relaxed)
    }

    /// Once the file is read.
    pub fn preview(&self) -> Option<Preview> {
        self.0.preview.lock().unwrap().clone()
    }

    pub(crate) fn fail(&self) {
        self.0.has_failed.store(true, Ordering::Relaxed);
    }

    fn reach(&self, share: f64) {
        self.0.share.store((1e3 * share) as u32, Ordering::Relaxed);
    }

    fn show(&self, preview: Preview) {
        *self.0.preview.lock().unwrap() = Some(preview);
    }
}

/// The shares of the work when the images are read, and when the trees are placed.
const READ: f64 = 0.15;
const PLANTED: f64 = 0.2;

/// A track with its picture.
pub struct Built {
    pub track: NewTrack,
    pub pieces: Vec<Piece>,
    /// Empty if there is nothing to make them of. Plain ones are among the pieces then.
    pub trees: Vec<Tree>,
    /// Cameras beside the track.
    pub posts: Vec<Post>,
    /// The light of the lamps beside the track.
    pub pools: Option<Pools>,
    /// `None` if the graphics card has them already.
    pub looks: Option<NewLooks>,
}

/// What the world is made of, on any track.
pub struct NewLooks {
    pub images: Vec<ImageFile>,
    /// Of trees. `None` if there are no good ones.
    pub shapes: Option<Vec<TreeShape>>,
    /// Of the quality "photo", for the few copies of the game that have them.
    pub photo: Option<NewPlants>,
}

/// Plants made from scans, which only one track has.
#[derive(Clone)]
pub struct NewPlants {
    pub shapes: Vec<TreeShape>,
    pub trees: Vec<view::Tree>,
    /// None of the other qualities' trees stay beside them.
    pub are_all: bool,
    /// Of the track, in m.
    length: f64,
}

impl NewPlants {
    pub fn are_for(&self, track: &NewTrack) -> bool {
        (self.length - track.track.info().length).abs() < 0.5
    }
}

/// Where a track gets its looks from.
pub enum LooksFrom {
    /// The folder with the images.
    Folder(String),
    /// The graphics card has them.
    Card { has_woods: bool },
}

/// The backend holds 4096 meshes, and trees and cars need some of them.
const MOST_PIECES: usize = 3600;

/// Makes the picture of a track.
pub fn start_building(track: NewTrack, looks: LooksFrom, progress: &Progress) -> Making<Built> {
    let progress = progress.clone();
    progress.show(track.preview.clone());
    making(move || build(track, looks, &progress))
}

/// Reads a track beside the game, and makes its picture.
pub fn start_track(path: &str, cars: &str, weather: Weather, looks: LooksFrom, progress: &Progress) -> Making<Result<Built, String>> {
    let (path, cars, progress) = (String::from(path), String::from(cars), progress.clone());
    making(move || match read_track(&path, &cars, weather) {
        Ok(track) => {
            progress.show(track.preview.clone());
            Ok(build(track, looks, &progress))
        }
        Err(message) => {
            progress.fail();
            Err(message)
        }
    })
}

fn build(mut track: NewTrack, looks: LooksFrom, progress: &Progress) -> Built {
    let (looks, has_sheets, has_woods) = match looks {
        // What the card can't show is left out later.
        LooksFrom::Card { has_woods } => (None, true, has_woods),
        LooksFrom::Folder(folder) => {
            let images = read_images(&folder);
            // Without the holes of their sheets, leaves and people would be solid squares.
            let has_sheets = images.iter().any(|file| file.kind == Images::Sheet && file.layers == scenery::SHEETS);
            let shapes = if has_sheets { read_trees(&folder) } else { None };
            let has_woods = shapes.is_some();
            (Some(NewLooks { photo: read_plants(&folder, &images), images, shapes }), has_sheets, has_woods)
        }
    };
    progress.reach(READ);
    // They take some 100 ms, for which nobody is to wait.
    let course = track.track.clone();
    let posts = making(move || scenery::posts(&course));
    let make = |track: &NewTrack| {
        let trees = if has_woods { scenery::trees(&track.track, &track.scene) } else { Vec::new() };
        let plain = if has_woods { Vec::new() } else { scenery::plain_trees(&track.track, &track.scene) };
        progress.reach(PLANTED);
        let tell = |share| progress.reach(PLANTED + (1.0 - PLANTED) * share);
        (trees, plain, scenery::pieces_told(&track.track, &track.scene, tell))
    };
    let (mut trees, mut plain, mut pieces) = make(&track);
    let count = pieces.len() + plain.len();
    if count > MOST_PIECES {
        complain(&format!("the track has {count} parts, which is too many, so there is little beside it"));
        // The trees too, since some stand on banks.
        track.scene = track.scene.without_things();
        (trees, plain, pieces) = make(&track);
    }
    if !has_sheets {
        scenery::leave_out_sheets(&mut pieces);
    }
    pieces.append(&mut plain);
    let pools = scenery::pools(&track.track, &track.scene);
    Built { track, pieces, trees, pools, posts: posts.take().unwrap_or_default(), looks }
}

/// Without a good file, what it is for has plain colours.
fn read_images(folder: &str) -> Vec<ImageFile> {
    let mut images = Vec::new();
    if !std::path::Path::new(folder).is_dir() {
        complain(&format!("there are no images in {folder}, so surfaces are plain"));
        return images;
    }
    for name in ["colour", "normal", "sheet"] {
        let path = format!("{folder}/{name}.images");
        let read = match std::fs::read(&path) {
            Ok(bytes) => ImageFile::read(bytes).map_err(String::from),
            Err(error) => Err(error.to_string()),
        };
        match read {
            Ok(file) => images.push(file),
            Err(error) => complain(&format!("no images from {path}, so their surfaces are plain: {error}")),
        }
    }
    // Only the quality "photo" needs these, and only some copies of the game have them.
    for name in ["sky", "plants"] {
        let path = format!("{folder}/../photo/{name}.images");
        let Ok(bytes) = std::fs::read(&path) else { continue };
        match ImageFile::read(bytes) {
            Ok(file) => images.push(file),
            Err(error) => complain(&format!("no images from {path}: {error}")),
        }
    }
    images
}

/// A square metre of grass changes from one shape to the next as if it were so high, in m.
const LAWN: f64 = 1.0;

fn read_plants(folder: &str, images: &[ImageFile]) -> Option<NewPlants> {
    images.iter().find(|file| file.kind == Images::Plants)?;
    let read = |name: &str| std::fs::read(format!("{folder}/../photo/{name}")).map_err(|error| error.to_string());
    let all = || {
        let mut shapes = scenery::read_trees(&read("plants.shapes")?)?;
        for shape in shapes.iter_mut().filter(|shape| shape.shapes[2].indices.is_empty()) {
            shape.height = shape.height.max(LAWN);
        }
        let plants = photo::read_plants(&read("plants.places")?, shapes.len())?;
        let tree = |&photo::Plant { kind, foot, turn, size, brightness }: &photo::Plant| view::Tree { kind, foot, turn, size, tint: [brightness; 3] };
        Ok(NewPlants { shapes, trees: plants.plants.iter().map(tree).collect(), are_all: plants.are_all, length: plants.length })
    };
    all().map_err(|error: String| complain(&format!("no plants for the best quality: {error}"))).ok()
}

fn read_trees(folder: &str) -> Option<Vec<TreeShape>> {
    let path = format!("{folder}/trees.shapes");
    let read = std::fs::read(&path).map_err(|error| error.to_string());
    match read.and_then(|bytes| scenery::read_trees(&bytes).map_err(String::from)) {
        Ok(shapes) if shapes.len() == scenery::KINDS => Some(shapes),
        Ok(_) => {
            complain(&format!("{path} is of another version, so trees are plain"));
            None
        }
        Err(error) => {
            complain(&format!("no trees from {path}, so they are plain: {error}"));
            None
        }
    }
}
