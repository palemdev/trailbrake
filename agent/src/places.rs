//! The tracks and cars that come with the game, as far as an agent needs them.

use std::fs;

use lap_head::{number_of_car, number_of_track};
use tb_text::{read_leniently, Reader};
use track::{parse_track, Track};

/// No track has more.
const MOST_CORNERS: usize = 60;

pub struct TrackFile {
    /// Without its folder and ending.
    pub name: String,
    pub title: String,
    pub number: u64,
    pub track: Track,
    pub corners: Vec<Corner>,
}

pub struct CarFile {
    pub name: String,
    pub text: String,
    pub number: u64,
}

pub struct Content {
    pub tracks: Vec<TrackFile>,
    pub cars: Vec<CarFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    pub name: String,
    /// Such as `8, 9`.
    pub numbers: String,
    /// In m along the track. The end is before the beginning if the start line is in between.
    pub from: f64,
    pub to: f64,
    pub is_right: bool,
    /// In degrees.
    pub angle: f64,
    /// In m, from the first one to the last.
    pub radius: Vec<f64>,
}

impl Content {
    /// What can't be read is left out, since the agent can do without. The log of the agent's app says so.
    pub fn read(folder: &str) -> Content {
        let mut content = Content { tracks: Vec::new(), cars: Vec::new() };
        for (name, text) in texts(&format!("{folder}/tracks"), ".track") {
            let corners = fs::read_to_string(format!("{folder}/tracks/{name}.corners")).map_or(Vec::new(), |text| corners_of(&text));
            match parse_track(&text) {
                Ok(track) => {
                    let title = read_leniently(&text, |from| from.words_if("track", "name")).value.unwrap_or(name.clone());
                    content.tracks.push(TrackFile { number: number_of_track(&text), name, title, track, corners });
                }
                Err(error) => eprintln!("TrailbrakeAgent: {name}.track: {error}"),
            }
        }
        for (name, text) in texts(&format!("{folder}/cars"), ".car") {
            content.cars.push(CarFile { number: number_of_car(&text), name, text });
        }
        content
    }

    pub fn track(&self, name: &str) -> Result<&TrackFile, String> {
        let names = || self.tracks.iter().map(|track| track.name.as_str()).collect::<Vec<&str>>().join(", ");
        self.tracks.iter().find(|track| track.name == name).ok_or_else(|| format!("There is no track {name}. There are {}.", names()))
    }

    pub fn car(&self, name: &str) -> Result<&CarFile, String> {
        let names = || self.cars.iter().map(|car| car.name.as_str()).collect::<Vec<&str>>().join(", ");
        self.cars.iter().find(|car| car.name == name).ok_or_else(|| format!("There is no car {name}. There are {}.", names()))
    }
}

/// All files of a folder with this ending, by name. Git may have made the ends of the lines those of Windows.
fn texts(folder: &str, ending: &str) -> Vec<(String, String)> {
    let mut texts = Vec::new();
    let Ok(entries) = fs::read_dir(folder) else {
        eprintln!("TrailbrakeAgent: there is no folder {folder}");
        return texts;
    };
    for entry in entries.flatten() {
        let Ok(file) = entry.file_name().into_string() else { continue };
        let Some(name) = file.strip_suffix(ending) else { continue };
        if let Ok(text) = fs::read_to_string(format!("{folder}/{file}")) {
            texts.push((String::from(name), text.replace('\r', "")));
        }
    }
    texts.sort();
    texts
}

/// Made by `tools/track/track.py`.
pub fn corners_of(text: &str) -> Vec<Corner> {
    read_leniently(text, |from| {
        let mut corners = Vec::new();
        for number in 1..=MOST_CORNERS {
            let section = format!("corner {number}");
            if !from.has_section(&section) {
                break;
            }
            corners.push(corner(from, &section));
        }
        corners
    })
    .value
}

fn corner(from: &mut Reader<'_>, section: &str) -> Corner {
    Corner {
        name: from.words_if(section, "name").unwrap_or_default(),
        numbers: from.words_if(section, "numbers").unwrap_or_default(),
        from: from.number_or(section, "from", 0.0, 0.0, 1e6),
        to: from.number_or(section, "to", 0.0, 0.0, 1e6),
        is_right: from.choice_or(section, "side", &["left", "right"], 0) == 1,
        angle: from.number_or(section, "angle", 0.0, 0.0, 1e4),
        radius: from.list(section, "radius"),
    }
}
