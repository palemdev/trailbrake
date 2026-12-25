//! With others on a server: what the game brings along, and what the driver is told.

use hud::{clock, Row, Table, Tag};
use math::{smooth_step, Vec3, UP};
use race::Fate;
use session::{Connection, End, Invitation, OnlineNow, OtherCar, RaceNow};
use std::path::Path;
use std::sync::Arc;
use tb_types::Camera;
use track::Track;
use wire::{clean_name, content_of, Board, Entry, Phase, Refusal, Stage, MOST_NAME, MOST_TEXT};

use crate::options::Options;
use crate::racing::{opponents_car, read};

/// Whom to join, and as whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub address: String,
    pub name: String,
}

/// Of a build that has no name of its own.
const DEVELOPMENT: &str = "development";

/// All that the server wants to know. `setup` is that of the car, as in `setups::Dressed`.
pub fn invitation(wish: &Wish, options: &Options, track: &Option<Track>, setup: &str) -> Result<Invitation, String> {
    let (Some(track_path), Some(track)) = (&options.track, track) else {
        return Err(String::from("there is no track to drive on"));
    };
    let place = link::place_of(&wish.address, link::USUAL_PORT)?;
    let name = clean_name(&wish.name, MOST_NAME);
    if name.is_empty() {
        return Err(String::from("your name needs letters or digits"));
    }
    let car_path = opponents_car(&options.cars);
    let (car, track_text) = (read(&car_path)?, read(track_path)?);
    let garage = car_file::parse_garage(&car).map_err(|error| format!("{car_path}: {error}"))?;
    let request = guest::Request {
        name,
        version: version(&options.cars),
        content: content_of(&car, &track_text),
        setup: values(setup),
    };
    Ok(Invitation { request, world: guest::World { garage, track: Arc::new(track.clone()) }, place })
}

/// What a car's setup changes, from its text.
pub fn values(setup: &str) -> wire::Values {
    car_file::parse_setup(setup).setup.values
}

/// Of the program, from a file beside the content's folder. Each release has one, and so has each server.
fn version(cars: &str) -> String {
    let folder = Path::new(cars).parent().and_then(Path::parent).unwrap_or(Path::new(""));
    let text = std::fs::read_to_string(folder.join("version")).unwrap_or_default();
    let version = clean_name(&text, MOST_TEXT);
    if version.is_empty() { String::from(DEVELOPMENT) } else { version }
}

/// Why there is no connection any more, or never was one.
pub fn reason(end: &End) -> String {
    match end {
        End::NotFound(message) => format!("There is no such server: {message}."),
        End::Because(why) => match why {
            guest::Why::Left => String::from("You have left the server."),
            guest::Why::NoAnswer => String::from(
                "The server doesn't answer. Is the address right, and is the server running? A firewall may be in the way too.",
            ),
            guest::Why::Refused(Refusal::Full) => String::from("The server is full."),
            guest::Why::Refused(Refusal::TooManyFromHere) => {
                String::from("There are as many players from your network as the server allows.")
            }
            guest::Why::Refused(Refusal::Name) => String::from("The server can't show your name. Choose another one."),
            guest::Why::OtherVersion(version) => {
                format!("The server has another version of the game: {version}. Both need the same one.")
            }
            guest::Why::OtherContent => {
                String::from("The server has another car or track than your game, though the version is the same.")
            }
        },
    }
}

/// What the driver is told as long as it holds. `next` is the key that shows another car.
pub fn lasting(now: &OnlineNow, next: &str) -> Option<String> {
    if now.connection == Connection::Lost {
        return Some(String::from("Nothing comes from the server. Your car rolls until it is back"));
    }
    let (board, own) = (now.board.as_deref()?, now.own()?);
    let followed = now.followed.and_then(|place| board.player(place));
    let and_whom = followed.map_or(String::new(), |other| format!(". This is {}, and {next} shows the next car", other.name));
    if own.stage == Stage::Watching {
        return Some(format!("You drive as soon as the race is over{and_whom}"));
    }
    if board.phase == Phase::Race && own.fate == wire::Fate::Out {
        return Some(format!("Your car is out of the race{and_whom}"));
    }
    if board.phase == Phase::Countdown {
        return Some(format!("The race begins in {} s. The quickest laps start in front", seconds_left(board, now.tick)?));
    }
    None
}

fn seconds_left(board: &Board, tick: u64) -> Option<u64> {
    board.ends.map(|ends| ends.saturating_sub(tick).div_ceil(1000))
}

/// Who is there. In a race, `race` says where they are.
pub fn table(now: &OnlineNow, race: &Option<RaceNow>) -> Option<Table> {
    let board = now.board.as_deref()?;
    let rows = match race {
        Some(race) if matches!(board.phase, Phase::Race | Phase::Results) => race_rows(board, race),
        _ => practice_rows(board, now.place),
    };
    Some(Table { title: board.name.clone(), note: note(board, now.tick), rows })
}

fn note(board: &Board, tick: u64) -> String {
    let count = |number: u32, what: &str| format!("{number} {what}{}", if number == 1 { "" } else { "s" });
    match (board.phase, seconds_left(board, tick)) {
        (Phase::Race, _) => count(board.laps, "lap"),
        (Phase::Practice, None) => String::from("practice"),
        // The race waits for a second driver.
        (Phase::Practice, Some(0)) => String::from("a race needs two"),
        (Phase::Practice, Some(left)) => format!("race in {}:{:02}", left / 60, left % 60),
        (Phase::Countdown, Some(left)) => format!("race in {left} s"),
        (Phase::Results, Some(left)) => format!("practice in {left} s"),
        _ => String::new(),
    }
}

/// The quickest first, as on the grid.
fn practice_rows(board: &Board, own: usize) -> Vec<Row> {
    let mut entries: Vec<&Entry> = board.players.iter().collect();
    entries.sort_by_key(|entry| entry.best.unwrap_or(u64::MAX));
    let row = |entry: &&Entry| {
        let time = entry.best.map_or(String::from("-"), clock);
        let value = match entry.stage {
            Stage::Present | Stage::Accepted => time,
            Stage::Away => String::from("away"),
            Stage::Watching => String::from("watches"),
        };
        Row {
            name: if entry.is_ready { format!("{}, ready", entry.name) } else { entry.name.clone() },
            value,
            is_own: entry.place as usize == own,
            is_quiet: entry.stage != Stage::Present || entry.best.is_none(),
        }
    };
    entries.iter().map(row).collect()
}

/// From the first to the last: how far they are behind while they drive, and then their times.
fn race_rows(board: &Board, race: &RaceNow) -> Vec<Row> {
    let (mut leader, mut winner) = (None, None);
    let mut rows = Vec::new();
    for car in race.standings() {
        let Some(entry) = board.player(car.number) else { continue };
        let value = match car.fate {
            Fate::Finished(finish) => {
                let first = *winner.get_or_insert(finish);
                match first.laps.saturating_sub(finish.laps) {
                    0 if first == finish => clock(finish.ticks),
                    0 => format!("+{:.3}", finish.ticks.saturating_sub(first.ticks) as f64 * tb_types::DT),
                    1 => String::from("1 lap behind"),
                    laps => format!("{laps} laps behind"),
                }
            }
            Fate::Out | Fate::Empty => String::from("out"),
            _ if entry.stage == Stage::Away => String::from("away"),
            _ => match leader {
                None => String::from("leads"),
                Some(metres) => format!("+{:.0} m", f64::max(metres - car.metres, 0.0)),
            },
        };
        leader = leader.or(Some(car.metres));
        rows.push(Row {
            name: entry.name.clone(),
            value,
            is_own: car.number == race.player,
            is_quiet: matches!(car.fate, Fate::Out | Fate::Empty) || entry.stage != Stage::Present,
        });
    }
    rows
}

/// Above the middle of a car, where its name is, in m.
const ABOVE: f64 = 1.1;
/// A name is there in full up to the first distance, and gone from the second one on.
const NEAR: f64 = 70.0;
const FAR: f64 = 160.0;

/// The names above the cars that the camera sees from `eye`. `size` is that of the window.
pub fn tags(names: &[(usize, String)], cars: &[OtherCar], share: f64, camera: &Camera, eye: Vec3, size: (u32, u32)) -> Vec<Tag> {
    let mut tags = Vec::new();
    for car in cars {
        let Some((_, text)) = names.iter().find(|(number, _)| *number == car.number) else { continue };
        let (before, after) = (car.previous.body.position, car.latest.body.position);
        // It doesn't drive from where it was to where it was put.
        let middle = if car.previous.epoch == car.latest.epoch { before.blend(after, share) } else { after };
        let from_eye = middle + UP * ABOVE - eye;
        let Some((right, down)) = in_window(camera, from_eye) else { continue };
        let distance = from_eye.length();
        tags.push((distance, Tag {
            text: text.clone(),
            x: 0.5 * (1.0 + right) * size.0 as f64,
            y: 0.5 * (1.0 + down) * size.1 as f64,
            solid: car.solid * (1.0 - smooth_step(NEAR, FAR, distance)),
        }));
    }
    // The nearest is drawn last, over all others.
    tags.sort_by(|a, b| b.0.total_cmp(&a.0));
    tags.into_iter().map(|(_, tag)| tag).collect()
}

/// To the right and down from the middle, each -1 to 1 in the window. `None` behind the camera.
fn in_window(camera: &Camera, from_eye: Vec3) -> Option<(f64, f64)> {
    let m = &camera.view_projection;
    let row = |i: usize| {
        m[i] as f64 * from_eye.x + m[4 + i] as f64 * from_eye.y + m[8 + i] as f64 * from_eye.z + m[12 + i] as f64
    };
    let depth = row(3);
    if depth > 0.5 { Some((row(0) / depth, row(1) / depth)) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(place: u8, stage: Stage, best: Option<u64>) -> Entry {
        Entry {
            place,
            stage,
            name: format!("P{place}"),
            setup: [None; 8],
            setup_number: 0,
            is_ready: place == 2,
            best,
            last: None,
            fate: wire::Fate::None,
        }
    }

    fn board(phase: Phase, ends: Option<u64>) -> Board {
        let players = vec![
            entry(0, Stage::Present, None),
            entry(2, Stage::Present, Some(90_000)),
            entry(5, Stage::Away, Some(80_000)),
        ];
        Board { name: String::from("Home"), phase, ends, go_at: 0, laps: 1, has_contact: false, players }
    }

    fn now(board: Board) -> OnlineNow {
        OnlineNow {
            connection: Connection::Online,
            place: 0,
            board: Some(Arc::new(board)),
            tick: 1000,
            followed: None,
            standings: Vec::new(),
        }
    }

    #[test]
    fn the_quickest_is_first_in_practice() {
        let table = table(&now(board(Phase::Practice, Some(63_500))), &None).unwrap();
        let names: Vec<&str> = table.rows.iter().map(|row| row.name.as_str()).collect();
        assert!(names == ["P5", "P2, ready", "P0"] && table.note == "race in 1:03");
        assert!(table.rows[0].value == "away" && table.rows[1].value == "1:30.000" && table.rows[2].is_own);
        let note = |phase, ends| note(&board(phase, ends), 1000);
        assert!(note(Phase::Practice, None) == "practice" && note(Phase::Practice, Some(10)) == "a race needs two");
        assert!(note(Phase::Race, None) == "1 lap" && note(Phase::Countdown, Some(1001)) == "race in 1 s");
    }

    #[test]
    fn who_watches_is_told_whom() {
        let mut board = board(Phase::Race, None);
        board.players[0].stage = Stage::Watching;
        let mut now = OnlineNow { followed: Some(2), ..now(board) };
        assert!(lasting(&now, "R").unwrap().ends_with("This is P2, and R shows the next car"));
        now.connection = Connection::Lost;
        assert!(lasting(&now, "R").unwrap().starts_with("Nothing comes"));
        now.board = None;
        now.connection = Connection::Asking;
        assert!(lasting(&now, "R").is_none() && table(&now, &None).is_none());
    }

    /// A camera that looks along x, as wide as high, with 1 m at a distance of 1 m to the edge.
    #[test]
    fn a_place_is_where_the_camera_shows_it() {
        let mut camera = Camera::blank([0.0; 4]);
        // To the right is -y, down is -z, and the depth is x.
        camera.view_projection = [0.0; 16];
        camera.view_projection[4] = -1.0;
        camera.view_projection[9] = -1.0;
        camera.view_projection[3] = 1.0;
        let at = |x: f64, y: f64, z: f64| in_window(&camera, math::vec3(x, y, z));
        assert!(at(10.0, 0.0, 0.0) == Some((0.0, 0.0)) && at(10.0, -5.0, 2.0) == Some((0.5, -0.2)));
        assert!(at(-10.0, 1.0, 0.0).is_none() && at(0.0, 0.0, 0.0).is_none() && at(f64::NAN, 0.0, 0.0).is_none());
    }

    #[test]
    fn the_version_is_beside_the_content() {
        let folder = std::env::temp_dir().join(format!("trailbrake-version-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("content/cars")).unwrap();
        let cars = String::from(folder.join("content/cars").to_str().unwrap());
        assert!(version(&cars) == DEVELOPMENT);
        std::fs::write(folder.join("version"), "alpha 2026-12-24 abc\r\n").unwrap();
        assert!(version(&cars) == "alpha 2026-12-24 abc");
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(version("nowhere/content/cars") == DEVELOPMENT && version("content/cars") == DEVELOPMENT);
    }
}
