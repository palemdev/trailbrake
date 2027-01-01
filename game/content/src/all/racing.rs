//! From the files and what the player wants to a race that can begin.
//!
//! The opponents drive the player's car if there is a practised line for it on this track, and else the roadster, as
//! `Cars::rivals_of` says. The player's own has their setup besides.

use crate::cars::COMMON;
use crate::files;
use crate::qualifying::Qualifying;
use crate::worn::Worn;
use driver::Origin;
use racecraft::{field_of, Circuit, Contest, Seat, Start, Tyres};
use race::Level;
use replay::{FileHash, TrackFile};
use session::{NewTyres, NOBODY};
use settings::CARS;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tape::{CircuitFiles, Header, Place};
use tb_types::{Road, Weather};
use track::Track;

/// What a race is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceOptions {
    pub opponents: usize,
    pub laps: u32,
    /// From 0 to 100.
    pub strength: f64,
    pub grid: GridPlace,
    pub level: Level,
}

/// Where the player starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridPlace {
    Back,
    Middle,
    Front,
}

/// Who takes part, and where they start.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Of the tyres' grip that each opponent uses. The first one has the number 1.
    pub shares: Vec<f64>,
    /// The numbers of the cars from the front to the back. The player has the number 0.
    pub grid: Vec<usize>,
}

impl RaceOptions {
    /// Of a single race. The same seed gives the same one.
    pub fn field(&self, seed: u64) -> Field {
        Field { shares: self.shares(seed), grid: grid_of(self.opponents, self.grid) }
    }

    pub fn shares(&self, seed: u64) -> Vec<f64> {
        field_of(self.strength, self.opponents, seed)
    }
}

/// The track with all that the opponents need of it, for one car. All races of a game with that car use the same one.
pub struct Ring {
    circuit: Circuit,
    files: CircuitFiles,
}

/// Why there is no race in the wet, alone or with others.
pub const ONLY_DRY: &str = "races are only in the dry for now";

/// The path of a car's practised line, which is beside the track.
pub fn line_of(track: &str, car: &str) -> String {
    format!("{}.{}.line", track.strip_suffix(".track").unwrap_or(track), files::stem(car))
}

/// Whether the opponents can drive this car on this track: there is a line for it, and it was practised with these very
/// files. A car that only has the name of another one has none.
pub fn is_practised(track: &str, car: &str) -> bool {
    let Ok(line) = read(&line_of(track, car)) else { return false };
    let (Ok(track), Ok(car)) = (read(track), read(car)) else { return false };
    let of = Origin::of(&track, &car);
    [format!("track = {:016x}", of.track), format!("car = {:016x}", of.car)].iter().all(|told| line.lines().any(|line| line == told))
}

/// It has all the memory that it needs, and no tick has run.
pub struct Prepared {
    pub contest: Contest,
    /// For its recording.
    pub header: Header,
}

impl Ring {
    /// `path` is the track's file, and the car's line on it is beside it. `car_path` is the opponents' car.
    pub fn read(track: Arc<Track>, path: &str, car_path: &str) -> Result<Ring, String> {
        if track.weather().is_wet() {
            return Err(String::from(ONLY_DRY));
        }
        let (circuit, [track_text, line, car_text]) = read_circuit(track, path, car_path)?;
        let (_, name) = files::parts(path);
        let files = CircuitFiles {
            track: TrackFile::new(name, &track_text, Weather::Dry),
            line: FileHash::of(line.as_bytes()),
            car: replay::CarFile::new(&car_text).ok_or(format!("{car_path} is too long"))?,
        };
        Ok(Ring { circuit, files })
    }

    /// A race of the computer's drivers alone, for somebody to watch. `RaceOptions::grid` means nothing for it.
    pub fn prepare_show(&self, race: &RaceOptions, new_tyres: NewTyres, seed: u64) -> Result<Contest, String> {
        let shares = field_of(race.strength, race.opponents + 1, seed);
        let start = Start {
            grid: (0..shares.len()).collect(),
            seats: shares.into_iter().map(Seat::Driver).collect(),
            laps: race.laps,
            tyres: tyres(new_tyres),
            seed,
        };
        self.begin(race, &start)
    }

    /// The strength and the place at the start in `race` mean nothing, since `field` has both.
    pub fn prepare(
        &self,
        race: &RaceOptions,
        field: Field,
        own: &Worn,
        new_tyres: NewTyres,
        seed: u64,
        program: &str,
    ) -> Result<Prepared, String> {
        let own = own.file.clone().ok_or("the car's file is too long")?;
        let mut places = vec![Place::Person(own)];
        places.extend(field.shares.into_iter().map(Place::Driver));
        let header = Header {
            circuit: self.files.clone(),
            grid: field.grid,
            places,
            laps: race.laps,
            tyres: tyres(new_tyres),
            seed,
            level: race.level,
            program: String::from(program),
        };
        let start = header.start().ok_or("the car can't be read")?;
        Ok(Prepared { contest: self.begin(race, &start)?, header })
    }

    /// The opponents with these shares of the grip begin to drive their laps of qualifying, on a thread of their own.
    pub fn start_qualifying(&self, shares: &[f64], new_tyres: NewTyres, seed: u64) -> Qualifying {
        Qualifying::start(&self.circuit, shares, tyres(new_tyres), seed)
    }

    fn begin(&self, race: &RaceOptions, start: &Start) -> Result<Contest, String> {
        let contest = Contest::new(&self.circuit, start);
        contest.and_then(|contest| contest.with_level(race.level)).map_err(|refusal| refusal.to_string())
    }
}

/// The track with a car's practised line, which was practised in the dry, and with the grip of the track's weather, and the texts of the track, the line and the car.
pub(crate) fn read_circuit(track: Arc<Track>, path: &str, car_path: &str) -> Result<(Circuit, [String; 3]), String> {
    let line_path = line_of(path, car_path);
    let (track_text, line, car_text) = (read(path)?, read(&line_path)?, read(car_path)?);
    let car = car_file::parse_car(&car_text).map_err(|error| format!("{car_path}: {error}"))?.for_weather(track.weather());
    let circuit = Circuit::read(track, &car, &line, &Origin::of(&track_text, &car_text))
        .map_err(|error| format!("{line_path}: {error}"))?;
    Ok((circuit, [track_text, line, car_text]))
}

/// About one place of the rubber for each so many m, as fine as the practised line.
const GROOVE_STEP: f64 = 3.5;

/// Where the rubber lies on the road, for `Scene::with_groove`: on the line of the car that all tracks have one for. The
/// other cars drive within 1 or 2 m of it nearly everywhere. It is empty for a track without a line for that car. `cars` is
/// the content's folder, since a player's own track lies elsewhere.
pub(crate) fn groove_of(track: &Track, path: &str, cars: &str) -> Vec<f64> {
    let car = format!("{cars}/{}.car", CARS[COMMON].file);
    if !std::path::Path::new(&line_of(path, &car)).exists() {
        return Vec::new();
    }
    let Ok((circuit, _)) = read_circuit(Arc::new(track.clone()), path, &car) else { return Vec::new() };
    let length = track.info().length;
    let count = (length / GROOVE_STEP).ceil().max(1.0) as usize;
    (0..count).map(|i| circuit.offset(length * i as f64 / count as f64)).collect()
}

fn tyres(new_tyres: NewTyres) -> Tyres {
    match new_tyres {
        NewTyres::Warm => Tyres::Warm,
        NewTyres::Cold => Tyres::Cold,
    }
}

/// As in `Field`.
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
    if player == NOBODY {
        return format!("Driver {}", number + 1);
    }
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
    use driver::{Course, PractisedLine, Station};
    use track::Centre;

    /// What the picture shows of the tow is what a car has of it, for the real one behind another.
    #[test]
    fn the_air_in_the_picture_is_the_tow_of_the_physics() {
        let car = car_file::parse_car(include_str!("shipped/gt3.car")).unwrap();
        let info = sim::info(&car);
        let cars = [car.clone(), car.clone()];
        let mut together = sim::Together::new(2);
        let mut most = 0.0_f64;
        for behind in [-3.0, -1.0, 0.0, 0.5, 5.0, 15.0, 30.0, 39.0, 41.0] {
            for aside in [-3.5, -2.0, -1.0, 0.0, 0.7, 1.5, 2.5] {
                let mut states = [sim::initial(&car), sim::initial(&car)];
                for state in &mut states {
                    // High up, where no wall and no ground is.
                    state.chassis.position.z += 5.0;
                    state.chassis.velocity = math::vec3(60.0, 0.0, 0.0);
                }
                states[1].chassis.position += math::vec3(-info.length - behind, aside, 0.0);
                together.step(&cars, &tb_types::Plane::FLAT, &mut states, &[tb_types::ControlInput::NONE; 2]);
                let felt = (1.0 - together.airs()[1]) / sim::TOW;
                assert!((felt - view::tow(behind, aside, info.width)).abs() < 1e-6, "{behind} {aside} {felt}");
                most = most.max(felt);
            }
        }
        assert!(most > 0.9);
    }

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
        assert!(names(NOBODY) == ["Driver 1", "Driver 2", "Driver 3"]);
    }

    /// The car's file is with the game, wherever the track and its line are.
    #[test]
    fn a_track_from_elsewhere_has_rubber_on_its_line() {
        let folder = format!("{}/trailbrake-groove-{}", std::env::temp_dir().display(), std::process::id());
        let (track_text, car_text) = (include_str!("shipped/reference.track"), include_str!("shipped/roadster.car"));
        let track = track::parse_track(track_text).unwrap();
        let course = Course::new(track.info().length, |distance| {
            let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
            Station { distance, position, forward, left, width_left, width_right }
        });
        let count = course.stations.len();
        let line = PractisedLine { offsets: vec![1.0; count], grips: vec![1.0; count] }.text(&Origin::of(track_text, car_text));
        let (path, cars) = (format!("{folder}/tracks/own.track"), format!("{folder}/content/cars"));
        for (file, text) in [(&path, track_text), (&line_of(&path, "roadster.car"), &line), (&format!("{cars}/roadster.car"), car_text)] {
            std::fs::create_dir_all(files::parts(file).0.unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let groove = groove_of(&track, &path, &cars);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!groove.is_empty() && groove.iter().all(|offset| (offset - 1.0).abs() < 1e-6));
    }
}
