//! Cars and tracks from their files, and what the picture needs of them. Whatever may take longer than a frame has a
//! thread of its own.

use crate::complain;
use replay::{CarFile, TrackFile};
use sim::Car;
use std::fmt::Display;
use std::thread::{self, JoinHandle};
use tb_types::{CarInfo, Shape};
use track::{Piece, Track};
use view::{Details, Shapes};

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

/// What the picture shows of a car, and what else depends on none.
pub struct CarShapes {
    pub least: Shapes<Shape>,
    pub details: Details<Shape>,
}

impl CarShapes {
    pub fn of(info: &CarInfo) -> CarShapes {
        CarShapes { least: view::shapes(info), details: view::details(info) }
    }
}

/// The message of a failure begins with the file and the line.
pub fn read_car(path: &str) -> Result<NewCar, String> {
    let (car, text) = parsed("car", path, car_file::parse_car)?;
    let info = sim::info(&car);
    let shapes = CarShapes::of(&info);
    let file = CarFile::new(&text);
    if file.is_none() {
        complain(&format!("{path} is too long to be recorded, so the drive isn't"));
    }
    Ok(NewCar { car, number: laps::number_of_car(&text), file, text, info, shapes })
}

pub struct NewTrack {
    pub track: Track,
    /// See `laps::number_of_track`.
    pub number: u64,
    pub file: TrackFile,
}

pub fn read_track(path: &str) -> Result<NewTrack, String> {
    let (track, text) = parsed("track", path, track::parse_track)?;
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    Ok(NewTrack { track, number: laps::number_of_track(&text), file: TrackFile::new(name, text.as_bytes()) })
}

/// The name of a file without its folder and its ending.
pub fn stem(path: &str) -> &str {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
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
pub struct Making<T> {
    thread: JoinHandle<T>,
}

impl<T> Making<T> {
    pub fn is_done(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for it if it isn't done.
    pub fn take(self) -> Result<T, String> {
        self.thread.join().map_err(|_| String::from("a thread ended early"))
    }
}

/// Reads a car's file beside the game.
pub fn start_reading(path: &str) -> Making<Result<NewCar, String>> {
    let path = String::from(path);
    Making { thread: thread::spawn(move || read_car(&path)) }
}

/// Makes the picture of a track, and gives the track back with it.
pub fn start_building(track: NewTrack) -> Making<(NewTrack, Vec<Piece>)> {
    Making {
        thread: thread::spawn(move || {
            let pieces = track.track.pieces();
            (track, pieces)
        }),
    }
}
