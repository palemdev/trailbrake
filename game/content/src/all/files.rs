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
use math::{Vec3, vec3};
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

/// The same of a track that isn't being driven on, by its file. `None` if that can't be read.
pub fn start_outline(path: &str) -> Making<Option<Vec<Vec3>>> {
    let path = String::from(path);
    making(move || parsed("track", &path, track::parse_track).ok().map(|(track, _)| outline_of(&track)))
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
    /// `None` for most copies of the game, and for a track that has nothing of its own.
    pub photo: Option<NewPhoto>,
}

/// What the world is made of, on any track.
pub struct NewLooks {
    pub images: Vec<ImageFile>,
    /// Of trees. `None` if there are no good ones.
    pub shapes: Option<Vec<TreeShape>>,
}

/// What one track has for the quality "photo".
pub struct NewPhoto {
    /// Of `Images::Plants`.
    pub sheets: ImageFile,
    pub shapes: Vec<TreeShape>,
    /// Of each shape: see `view::Kind::ends`.
    pub ends: Vec<bool>,
    pub trees: Vec<view::Tree>,
    /// None of the other qualities' trees stay beside them.
    pub are_all: bool,
    /// `Images::SCANS` are surfaces.
    pub has_scans: bool,
    /// See `photo::Plants`.
    pub map: u16,
    pub glazed: [u16; 2],
    /// The sum of the parts of the scenery that something better stands in for: `scenery::Part`.
    pub left_out: u16,
    /// Of the track, in m.
    pub length: f64,
}

/// Where a track gets its looks from. The folder is that with the images of the world, and beside it is `photo`, of which the
/// track's part is always read.
pub enum LooksFrom {
    Folder(String),
    /// The graphics card has what any track needs.
    Card { folder: String, has_woods: bool },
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
    let (looks, has_sheets, has_woods, photo) = match looks {
        // What the card can't show is left out later.
        LooksFrom::Card { folder, has_woods } => (None, true, has_woods, start_photo(&folder, &track)),
        LooksFrom::Folder(folder) => {
            let images = read_images(&folder);
            // Without the holes of their sheets, leaves and people would be solid squares.
            let has_sheets = images.iter().any(|file| file.kind == Images::Sheet && file.layers == scenery::SHEETS);
            let shapes = if has_sheets { read_trees(&folder) } else { None };
            let has_woods = shapes.is_some();
            let photo = start_photo(&folder, &track);
            (Some(NewLooks { images, shapes }), has_sheets, has_woods, photo)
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
        (trees, plain, scenery::pieces_told(&track.track, &track.scene, photo.is_some(), tell))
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
    let photo = photo.and_then(|photo| photo.take().ok().flatten()).filter(|photo| {
        let rests = pieces.iter().filter(|piece| piece.has(photo.left_out)).count();
        let count = pieces.len() + rests + scenery::DISTANCES * photo.shapes.len();
        if count <= MOST_PIECES {
            return true;
        }
        complain(&format!("the track has {count} parts for the best quality, which is too many, so there is nothing of its own for it"));
        false
    });
    scenery::leave_out(&mut pieces, photo.as_ref().map_or(0, |photo| photo.left_out));
    Built { track, pieces, trees, pools, posts: posts.take().unwrap_or_default(), looks, photo }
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
    // Only the quality "photo" needs it, and only some copies of the game have it.
    let path = format!("{folder}/../photo/sky.images");
    if let Ok(bytes) = std::fs::read(&path) {
        match ImageFile::read(bytes) {
            Ok(file) if file.kind == Images::Sky => images.push(file),
            Ok(_) => complain(&format!("no sky from {path}: it has other images")),
            Err(error) => complain(&format!("no sky from {path}: {error}")),
        }
    }
    images
}

/// The surfaces that all tracks share: those of `Images::SCANS`, which come between the ground and the kits.
const SURFACES: &str = "surfaces.images";

/// Of the sheets of a map of the land, in pixels: as in backend/shaders/land.glsl.
const MAP_SIDE: u32 = 1024;

/// Reads what the track has for the quality "photo", while its pieces are made. `None` if there is nothing to read, or if the light of
/// that quality is missing, without which nobody is offered it.
fn start_photo(folder: &str, track: &NewTrack) -> Option<Making<Option<NewPhoto>>> {
    let (folder, file, length) = (String::from(folder), track.source.0.clone(), track.track.info().length);
    has_photo(&folder, &file).then(|| making(move || read_photo(&folder, &file, length)))
}

fn has_photo(folder: &str, file: &str) -> bool {
    let photo = format!("{folder}/../photo");
    std::path::Path::new(&format!("{photo}/sky.images")).is_file() && std::path::Path::new(&format!("{photo}/{}", stem(file))).is_dir()
}

/// From the folder `photo/TRACK`, where `file` is the name of the track's file and `length` its length in m. All of it or nothing.
fn read_photo(folder: &str, file: &str, length: f64) -> Option<NewPhoto> {
    let photo = format!("{folder}/../photo");
    let folder = format!("{photo}/{}", stem(file));
    let read = |name: &str| std::fs::read(format!("{folder}/{name}")).map_err(|error| format!("{name}: {error}"));
    let all = || {
        let sheets = ImageFile::read(read("plants.images")?).map_err(|error| format!("plants.images: {error}"))?;
        let shapes = scenery::read_trees(&read("plants.shapes")?).map_err(|error| format!("plants.shapes: {error}"))?;
        let plants = photo::read_plants(&read("plants.places")?, shapes.len()).map_err(|error| format!("plants.places: {error}"))?;
        // Else the numbers in the shapes and on the walls would stand for other sheets.
        let ground = Images::SCANS.start as u32;
        if sheets.kind != Images::Plants || sheets.layers < ground {
            return Err(format!("plants.images: it has {} sheets of the kind {:?}, and not at least {ground} of plants", sheets.layers, sheets.kind));
        }
        let sheets = if plants.has_scans {
            let shared = std::fs::read(format!("{photo}/{SURFACES}")).map_err(|error| format!("../{SURFACES}: {error}"))?;
            let shared = ImageFile::read(shared).map_err(|error| format!("../{SURFACES}: {error}"))?;
            if shared.layers != Images::SCANS.len() as u32 {
                return Err(format!("../{SURFACES}: it has {} sheets and not {}", shared.layers, Images::SCANS.len()));
            }
            sheets.with_between(ground, &shared).map_err(|error| format!("../{SURFACES} and plants.images: {error}"))?
        } else {
            sheets
        };
        if plants.map != 0 {
            good_map(sheets.layers, sheets.side, plants.map as u32)?;
        }
        if (plants.glazed[0] + plants.glazed[1]) as u32 > sheets.layers {
            return Err(String::from("plants.places: it has sheets with panes that aren't in plants.images"));
        }
        if !((plants.length - length).abs() < 0.5) {
            return Err(format!("plants.places: it is for a track of {:.1} m, and this one has {length:.1}", plants.length));
        }
        // As low as a lawn, or else it would vanish before one's eyes.
        let mut ends = vec![false; shapes.len()];
        for plant in plants.plants.iter().filter(|plant| plant.ends) {
            ends[plant.kind] = true;
        }
        let may_end = |(shape, &ends): (&TreeShape, &bool)| !ends || (shape.height <= view::LAWN && shape.shapes.iter().all(|one| !one.indices.is_empty()));
        if !shapes.iter().zip(&ends).all(may_end) || plants.plants.iter().any(|plant| plant.ends != ends[plant.kind]) {
            return Err(String::from("plants.places: what ends as a lawn isn't one with three shapes, or does so only in some places"));
        }
        let tree = |&photo::Plant { kind, foot, turn, size, brightness, is_flat, .. }: &photo::Plant| {
            let front = is_flat.then(|| vec3(turn.sin(), -turn.cos(), 0.0));
            view::Tree { kind, foot, turn, size, tint: [brightness; 3], front }
        };
        Ok(NewPhoto { sheets, shapes, ends, trees: plants.plants.iter().map(tree).collect(), are_all: plants.are_all, has_scans: plants.has_scans, map: plants.map, glazed: plants.glazed, left_out: plants.left_out | if plants.has_scans { scenery::Part::PLAIN } else { 0 }, length })
    };
    all().map_err(|error: String| complain(&format!("nothing for the best quality from {folder}/{error}"))).ok()
}

/// Whether a map of the land can be from the layer `first` on.
fn good_map(layers: u32, side: u32, first: u32) -> Result<(), String> {
    // The shares and the colours of one tile, or of four.
    let count = layers.saturating_sub(first);
    if count != 2 && count != 8 {
        return Err(format!("plants.places: its map of the land would have {count} sheets, and not 2 or 8"));
    }
    if side != MAP_SIDE {
        return Err(format!("plants.images: its map of the land has sheets of {side} pixels, and not {MAP_SIDE}"));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Of nothing, or of one plant that has no shape.
    fn write(folder: &str, layers: u32, first_row: [f32; 8]) {
        std::fs::create_dir_all(folder).unwrap();
        let blocks = vec![7; layers as usize * 48];
        std::fs::write(format!("{folder}/plants.images"), scenery::write_images(Images::Plants, 4, layers, &blocks)).unwrap();
        // One kind with three empty shapes. The files of images have the same sum of what follows.
        let (nothing, mut shapes) = ([0; 24], Vec::from(b"TBTS"));
        for number in [16u32, 1, 0] {
            shapes.extend_from_slice(&number.to_le_bytes());
        }
        shapes.extend_from_slice(&scenery::write_images(Images::Plants, 4, 1, &nothing)[24..32]);
        shapes.extend_from_slice(&nothing);
        std::fs::write(format!("{folder}/plants.shapes"), shapes).unwrap();
        let rows: Vec<u8> = [first_row, [0.0, first_row[1], 2.0, 3.0, 0.0, 1.0, 1.0, 0.0]].iter().flatten().flat_map(|number| number.to_le_bytes()).collect();
        std::fs::write(format!("{folder}/plants.places"), rows).unwrap();
    }

    #[test]
    fn each_track_has_its_own_plants_or_none() {
        let content = format!("{}/trailbrake-photo-{}", std::env::temp_dir().display(), std::process::id());
        let _ = std::fs::remove_dir_all(&content);
        let images = format!("{content}/images");
        std::fs::create_dir_all(&images).unwrap();
        let row = |length: f32, has_scans: f32| [-1.0, length, 1.0, has_scans, 0.0, 0.0, 0.0, 0.0];
        write(&format!("{content}/photo/one"), 12, row(1000.0, 0.0));
        write(&format!("{content}/photo/two"), 13, row(2000.0, 1.0));
        let with_map = |map: f32| [-1.0, 5000.0, 1.0, 1.0, 0.0, map, 0.0, 0.0];
        write(&format!("{content}/photo/map"), 15, with_map(61.0));
        write(&format!("{content}/photo/short"), 15, with_map(60.0));
        write(&format!("{content}/photo/damaged"), 11, row(3000.0, 1.0));
        write(&format!("{content}/photo/full"), 81, row(4000.0, 1.0));
        assert!(read_photo(&images, "two.track", 2000.0).is_none());
        let surfaces = |layers: usize| std::fs::write(format!("{content}/photo/{SURFACES}"), scenery::write_images(Images::Plants, 4, layers as u32, &vec![9; layers * 48])).unwrap();
        surfaces(47);
        assert!(read_photo(&images, "two.track", 2000.0).is_none());
        surfaces(48);
        let one = read_photo(&images, "one.track", 1000.2).unwrap();
        assert!(one.sheets.layers == 12 && !one.has_scans && one.trees.len() == 1 && one.trees[0].foot.x == 1000.0);
        let two = read_photo(&images, "two.track", 2000.0).unwrap();
        assert!(two.sheets.layers == 61 && two.has_scans && two.trees[0].foot.x == 2000.0);
        // Sheets of 4 pixels are too small for a map.
        assert!(two.map == 0 && read_photo(&images, "map.track", 5000.0).is_none() && read_photo(&images, "short.track", 5000.0).is_none());
        assert!(good_map(63, 1024, 61).is_ok() && good_map(69, 1024, 61).is_ok());
        assert!(good_map(63, 512, 61).is_err() && good_map(64, 1024, 61).is_err() && good_map(61, 1024, 61).is_err());
        // The shared ones are in the middle.
        for (sheet, expected) in [(0, 7), (11, 7), (12, 9), (59, 9), (60, 7)] {
            assert!(two.sheets.blocks()[sheet * 48..(sheet + 1) * 48].iter().all(|byte| *byte == expected));
        }
        // Nothing without three shapes ends as a lawn, or it would vanish from afar.
        let path = format!("{content}/photo/one/plants.places");
        let mut rows = std::fs::read(&path).unwrap();
        rows[60..64].copy_from_slice(&2f32.to_le_bytes());
        std::fs::write(&path, rows).unwrap();
        assert!(read_photo(&images, "one.track", 1000.0).is_none());
        // A track without a folder has nothing of another one, and neither has one of the same name.
        assert!(read_photo(&images, "three.track", 1000.0).is_none() && read_photo(&images, "one.track", 2000.0).is_none());
        write(&format!("{content}/photo/endless"), 12, row(f32::NAN, 0.0));
        assert!(read_photo(&images, "endless.track", 1000.0).is_none());
        // Without the sky nobody is offered the quality, so nobody waits for its files.
        let is_offered = |file: &str| has_photo(&images, file);
        assert!(!is_offered("one.track"));
        std::fs::write(format!("{content}/photo/sky.images"), []).unwrap();
        assert!(is_offered("one.track") && !is_offered("three.track"));
        assert!(read_photo(&images, "damaged.track", 3000.0).is_none() && read_photo(&images, "full.track", 4000.0).is_none());
        let _ = std::fs::remove_dir_all(&content);
    }
}
