//! The files that a drive depends on.

use sim::Car;
use std::sync::Arc;
use tb_types::Weather;

use fields::{Checksum, Stop};

/// A car file may have so many bytes and lines. The roadster's has 10 kB in 210 lines.
pub(super) const MOST_TEXT: u32 = 64 * 1024;
/// The parser compares each line with those before it, so many short ones would take it long.
const MOST_LINES: usize = 2000;

/// Says which file a car or a track came from, by its bytes. It tells files apart, and isn't safe against forgery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHash(pub u64);

impl FileHash {
    /// For a road that comes from no file, such as a plane.
    pub const NO_FILE: FileHash = FileHash(0);

    pub fn of(bytes: &[u8]) -> FileHash {
        let mut hash = Checksum::new();
        hash.add(bytes);
        FileHash(hash.value())
    }
}

/// The whole text of a car file, with its hash. A clone shares the text, so it costs next to nothing.
///
/// Make it where the file is read, not on the simulation's thread, since `new` goes through the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarFile {
    hash: FileHash,
    text: Arc<str>,
}

impl CarFile {
    /// `None` if the text has more than 64 KiB or 2000 lines. It isn't parsed here: give it a text that
    /// `car_file::parse_car` took, or the recording counts as damaged.
    pub fn new(text: &str) -> Option<CarFile> {
        if text.len() > MOST_TEXT as usize || text.lines().count() > MOST_LINES {
            return None;
        }
        Some(CarFile { hash: FileHash::of(text.as_bytes()), text: Arc::from(text) })
    }

    pub fn hash(&self) -> FileHash {
        self.hash
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn car(&self) -> Result<Car, Stop> {
        car_file::parse_car(&self.text).map_err(|_| Stop::Damaged)
    }
}

/// Which file the track came from. Its text isn't recorded, since it is long and rarely changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackFile {
    /// For people, such as "falkenbruch.track". At most 64 bytes are kept.
    pub name: String,
    /// This is what counts.
    pub hash: FileHash,
}

impl TrackFile {
    /// A drive in the dry doesn't notice the track's water, so the hash is without it. That also keeps the recordings from
    /// before the tracks had any.
    pub fn new(name: &str, text: &str, weather: Weather) -> TrackFile {
        let hash = match weather.is_wet() {
            true => FileHash::of(text.as_bytes()),
            false => FileHash::of(tb_text::without_section(text, "water").as_bytes()),
        };
        TrackFile { name: String::from(name), hash }
    }

    /// For a road that comes from no file, such as a plane.
    pub fn none() -> TrackFile {
        TrackFile { name: String::new(), hash: FileHash::NO_FILE }
    }
}
