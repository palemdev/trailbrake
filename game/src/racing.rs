//! From the files and what the player wants to a race that can begin.
//!
//! The opponents always drive the standard car, since that is the one whose line was practised, and the player drives their
//! own with its setup.

use crate::files;
use crate::worn::Worn;
use driver::Origin;
use racecraft::{field_of, Circuit, Contest, Tyres};
use replay::{FileHash, TrackFile};
use session::NewTyres;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tape::{CircuitFiles, Header, Place};
use track::Track;

/// In the content's folder for cars.
const OPPONENTS_CAR: &str = "roadster.car";

/// What a race is like.
pub struct RaceOptions {
    pub opponents: usize,
    pub laps: u32,
    /// From 0 to 100.
    pub strength: f64,
    pub grid: GridPlace,
}

/// Where the player starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridPlace {
    Back,
    Middle,
    Front,
}

/// The track with all that the opponents need of it. All races of a game use the same one.
pub struct Ring {
    circuit: Circuit,
    files: CircuitFiles,
}

/// It has all the memory that it needs, and no tick has run.
pub struct Prepared {
    pub contest: Contest,
    /// For its recording.
    pub header: Header,
}

/// The path of the opponents' car.
pub fn opponents_car(cars: &str) -> String {
    format!("{cars}/{OPPONENTS_CAR}")
}

impl Ring {
    /// `path` is the track's file, and its line is beside it.
    pub fn read(track: Arc<Track>, path: &str, cars: &str) -> Result<Ring, String> {
        let line_path = format!("{}.line", path.strip_suffix(".track").unwrap_or(path));
        let (track_text, line) = (read(path)?, read(&line_path)?);
        let car_path = opponents_car(cars);
        let car_text = read(&car_path)?;
        let car = car_file::parse_car(&car_text).map_err(|error| format!("{car_path}: {error}"))?;
        let circuit = Circuit::read(track, &car, &line, &Origin::of(&track_text, &car_text))
            .map_err(|error| format!("{line_path}: {error}"))?;
        let (_, name) = files::parts(path);
        let files = CircuitFiles {
            track: TrackFile::new(name, track_text.as_bytes()),
            line: FileHash::of(line.as_bytes()),
            car: replay::CarFile::new(&car_text).ok_or(format!("{car_path} is too long"))?,
        };
        Ok(Ring { circuit, files })
    }

    pub fn prepare(
        &self,
        race: &RaceOptions,
        own: &Worn,
        new_tyres: NewTyres,
        seed: u64,
        program: &str,
    ) -> Result<Prepared, String> {
        let own = own.file.clone().ok_or("the car's file is too long")?;
        let mut places = vec![Place::Person(own)];
        places.extend(field_of(race.strength, race.opponents, seed).into_iter().map(Place::Driver));
        let grid = grid_of(race.opponents, race.grid);
        let header = Header {
            circuit: self.files.clone(),
            grid,
            places,
            laps: race.laps,
            tyres: match new_tyres {
                NewTyres::Warm => Tyres::Warm,
                NewTyres::Cold => Tyres::Cold,
            },
            seed,
            program: String::from(program),
        };
        let start = header.start().ok_or("the car can't be read")?;
        let contest = Contest::new(&self.circuit, &start).map_err(|refusal| refusal.to_string())?;
        Ok(Prepared { contest, header })
    }
}

/// The numbers of the cars from the front to the back. The player has the number 0.
fn grid_of(opponents: usize, place: GridPlace) -> Vec<usize> {
    let mut grid: Vec<usize> = (1..=opponents).collect();
    let ahead = match place {
        GridPlace::Back => grid.len(),
        GridPlace::Middle => grid.len() / 2,
        GridPlace::Front => 0,
    };
    grid.insert(ahead, 0);
    grid
}

/// What the game calls a car. Its number stays the same for the whole race.
pub fn name_of(number: usize, player: usize) -> String {
    if number == player { String::from("You") } else { format!("Opponent {}", if number > player { number } else { number + 1 }) }
}

/// Another one each time.
pub fn some_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |passed| passed.as_nanos() as u64)
}

/// Of the content.
pub fn read(path: &str) -> Result<String, String> {
    // Git may have made the ends of the lines those of Windows, and the hashes are of the files as they are elsewhere.
    std::fs::read_to_string(path)
        .map(|text| text.replace('\r', ""))
        .map_err(|error| format!("can't read the file {path}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_starts_where_they_want_to() {
        assert!(grid_of(3, GridPlace::Front) == [0, 1, 2, 3] && grid_of(3, GridPlace::Back) == [1, 2, 3, 0]);
        assert!(grid_of(4, GridPlace::Middle) == [1, 2, 0, 3, 4] && grid_of(1, GridPlace::Back) == [1, 0]);
    }

    /// Opponents count from 1 on, whatever number the player has.
    #[test]
    fn names_leave_the_player_out() {
        let names = |player: usize| (0..3).map(|number| name_of(number, player)).collect::<Vec<_>>();
        assert!(names(0) == ["You", "Opponent 1", "Opponent 2"]);
        assert!(names(1) == ["Opponent 1", "You", "Opponent 2"]);
        assert!(names(2) == ["Opponent 1", "Opponent 2", "You"]);
    }
}
