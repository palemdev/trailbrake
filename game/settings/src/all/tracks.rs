//! The one list of the tracks that the player can choose.
//!
//! To add a track, put its file into `content/tracks` and a line here.

/// A track that comes with the game.
pub struct Track {
    /// Its file's name without the ending, which is also its name in the settings and that of its laps' folder.
    pub file: &'static str,
    pub name: &'static str,
    /// A sentence for who chooses.
    pub about: &'static str,
    /// Players get it. Otherwise only `--all-tracks` offers it, which test versions have.
    pub is_ready: bool,
}

pub const TRACKS: [Track; 3] = [
    Track {
        file: "falkenbruch",
        name: "Falkenbruchring",
        about: "Nearly level, with fast bends between woods and stands.",
        is_ready: true,
    },
    Track {
        file: "rabenkamm",
        name: "Rabenkamm",
        about: "Up to a ridge and down again. Some bends show themselves late.",
        is_ready: true,
    },
    Track {
        file: "moewenkai",
        name: "Möwenkai",
        about: "Through a harbour town, between walls all the way.",
        is_ready: true,
    },
];

/// What the player calls the track whose file has this name, without the ending. Any other file is called by its own name.
pub fn name_of_track(file: &str) -> &str {
    TRACKS.iter().find(|track| track.file == file).map_or(file, |track| track.name)
}

/// For the row of `Setting::Track`.
pub(super) const FILES: [&str; 3] = [TRACKS[0].file, TRACKS[1].file, TRACKS[2].file];
pub(super) const NAMES: [&str; 3] = [TRACKS[0].name, TRACKS[1].name, TRACKS[2].name];
