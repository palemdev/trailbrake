//! Cars and tracks from their files, and what the picture needs of them. Whatever may take longer than a frame has a
//! thread of its own.

use crate::bodywork::{CarShapes, Models};
use crate::complain;
use replay::{CarFile, TrackFile};
use sim::Car;
use std::fmt::Display;
use std::thread::{self, JoinHandle};
use tb_types::CarInfo;
use track::{Piece, Track};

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

/// The message of a failure begins with the file and the line.
pub fn read_car(path: &str, models: &Models) -> Result<NewCar, String> {
    let (car, text) = parsed("car", path, car_file::parse_car)?;
    let info = sim::info(&car);
    let shapes = models.find(path, &info);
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
    let (_, name) = parts(path);
    Ok(NewTrack { track, number: laps::number_of_track(&text), file: TrackFile::new(name, text.as_bytes()) })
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

/// Reads a car's file, and its model's, beside the game.
pub fn start_reading(path: &str, models: &Models) -> Making<Result<NewCar, String>> {
    let (path, models) = (String::from(path), models.clone());
    Making { thread: thread::spawn(move || read_car(&path, &models)) }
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
