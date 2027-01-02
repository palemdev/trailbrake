//! With others on a server: what the game brings along, and what the driver is told.

use hud::{clock, Row, Table, Tag};
use math::{smooth_step, Vec3, UP};
use race::Fate;
use session::{Connection, End, Invitation, OnlineNow, OtherCar, RaceNow};
use std::path::Path;
use std::sync::Arc;
use tb_types::{Camera, Lap, LapTimes};
use timing::Details;
use track::Track;
use view::in_window;
use wire::{clean_name, content_of, Board, Drive, Entry, Level, Phase, Refusal, Role, Stage, MOST_CODE, MOST_NAME, MOST_TEXT};

use content::cars::Cars;
use content::files::stem;
use content::places::{place_of, told};
use content::racing::read;
use content::tracks::Tracks;

/// Whom to join, and as whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub address: String,
    pub name: String,
    /// To broadcast and not to drive, with the server's code for that. It is empty for a server without one.
    pub casts: Option<String>,
}

/// Of a build that has no name of its own.
const DEVELOPMENT: &str = "development";

/// All that the server wants to know. `car_path` is the file of the car that the player brings along, `cars` the folder of
/// all of them, `setup` the car's setup, as in `setups::Dressed`, and `livery` the one that the player has chosen. The track comes with the path of its file.
pub fn invitation(
    wish: &Wish,
    car_path: &str,
    cars: &str,
    track: Option<(&str, &Track)>,
    setup: &str,
    livery: usize,
) -> Result<Invitation, String> {
    let Some((track_path, track)) = track else {
        return Err(String::from("there is no track to drive on"));
    };
    let place = link::place_of(&wish.address, link::USUAL_PORT)?;
    let name = clean_name(&wish.name, MOST_NAME);
    if name.is_empty() {
        return Err(String::from("your name needs letters or digits"));
    }
    let (car, track_text) = (read(car_path)?, read(track_path)?);
    let garage = car_file::parse_garage(&car).map_err(|error| format!("{car_path}: {error}"))?;
    let driver = || Role::Driver { setup: values(setup), livery: livery as u8 };
    let request = guest::Request {
        name,
        version: version(cars),
        content: content_of(&car, &track_text),
        role: wish.casts.as_ref().map_or_else(driver, |code| Role::Caster(clean_name(code, MOST_CODE))),
    };
    Ok(Invitation { request, world: guest::World { garage, track: Arc::new(track.clone()) }, place })
}

/// What a car's setup changes, from its text.
pub fn values(setup: &str) -> wire::Values {
    car_file::parse_setup(setup).setup.values
}

/// Of the program, from a file beside the content's folder. Each release has one, and so has each server.
pub fn version(cars: &str) -> String {
    let folder = Path::new(cars).parent().and_then(Path::parent).unwrap_or(Path::new(""));
    let text = std::fs::read_to_string(folder.join("version")).unwrap_or_default();
    let version = clean_name(&text, MOST_TEXT);
    if version.is_empty() { String::from(DEVELOPMENT) } else { version }
}

/// Why there is no connection any more, or never was one. `has_it` if the game has the server's car and track, and
/// `has_tried` if it couldn't change to them.
pub fn reason(end: &End, has_it: bool, has_tried: bool, cars: &Cars, tracks: &Tracks) -> String {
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
            guest::Why::Refused(Refusal::CastersFull) => {
                String::from("All of the server's places for broadcasters are taken, or it has none.")
            }
            guest::Why::Refused(Refusal::Code) => {
                String::from("The server wants another code from whoever broadcasts. Whoever runs it knows the code.")
            }
            guest::Why::Refused(Refusal::TooManyCodes) => {
                String::from("There were too many wrong codes from your network. Wait ten seconds before the next one.")
            }
            guest::Why::OtherVersion(version) => {
                format!("The server has another version of the game: {version}. Both need the same one.")
            }
            guest::Why::Elsewhere { car, track, .. } => match place_of(cars, tracks, car, track) {
                _ if has_tried => format!("{}, and your game couldn't change to that.", told(car, track)),
                _ if has_it => format!("{} now. Try again, and your game changes to that.", told(car, track)),
                Ok(_) => String::from("The server has another car or track than your game, though the version is the same."),
                Err(missing) => format!("{}, and your game has no {missing}.", told(car, track)),
            },
        },
    }
}

/// What the driver is told as long as it holds. `followed` is whose car they watch, and `next` the key that shows another
/// one. Whoever broadcasts reads it in the corner, by `news_for_caster`, since viewers see what stands here.
pub fn lasting(now: &OnlineNow, followed: Option<usize>, next: &str) -> Option<String> {
    if now.is_caster {
        return None;
    }
    if now.connection == Connection::Lost {
        return Some(String::from("Nothing comes from the server. Your car rolls until it is back"));
    }
    let (board, own) = (now.board.as_deref()?, now.own()?);
    let followed = followed.and_then(|place| board.player(place));
    let and_whom = followed.map_or(String::new(), |other| format!(". This is {}, and {next} shows the next car", other.name));
    if own.stage == Stage::Watching {
        return Some(format!("You drive as soon as the race is over{and_whom}"));
    }
    if board.phase == Phase::Race && own.fate == wire::Fate::Disqualified && followed.is_some() {
        return Some(format!("You were disqualified for too many incident points{and_whom}"));
    }
    if board.phase == Phase::Race && own.fate == wire::Fate::Out {
        return Some(format!("Your car is out of the race{and_whom}"));
    }
    if board.phase == Phase::Qualifying {
        return qualifying(board, own, now.tick);
    }
    if board.phase == Phase::Countdown {
        return Some(format!("The race begins in {} s. The quickest laps start in front", seconds_left(board, now.tick)?));
    }
    None
}

/// On the way to the first lap: what this is. And once the time is up, whether the lap still counts.
fn qualifying(board: &Board, own: &Entry, tick: u64) -> Option<String> {
    let ends = board.ends.unwrap_or(u64::MAX);
    if tick < ends {
        let is_new = own.best.is_none() && matches!(own.drive, Drive::None | Drive::Out);
        return is_new.then(|| String::from("Qualifying: your best lap decides where you start"));
    }
    let counts = matches!(own.drive, Drive::Timed { since, is_valid: true, .. } if since <= ends);
    Some(String::from(match (counts, own.is_ready) {
        (true, false) => "The time is up. This lap still counts",
        (true, true) => "The time is up. You are ready, so nobody waits for this lap",
        _ => "The time is up. The others finish their last laps",
    }))
}

/// What only the one who broadcasts has to know.
pub fn news_for_caster(now: &OnlineNow) -> Option<String> {
    if now.connection == Connection::Lost {
        return Some(String::from("Nothing comes from the server. The cars are back as soon as it is"));
    }
    let is_empty = now.is_caster && now.board.as_ref().is_some_and(|board| board.players.is_empty());
    is_empty.then(|| String::from("Nobody is on the server but broadcasters"))
}

/// The laps of a car by the server's clock. `tick` is the car's.
pub fn laps_of(entry: &Entry, tick: u64) -> (LapTimes, Details) {
    let (lap, is_whole) = match entry.drive {
        Drive::None => (Lap::None, false),
        Drive::Out => (Lap::Out, false),
        Drive::Timed { since, sector, is_valid, is_whole } => {
            // News of the lap may be ahead of the car.
            (Lap::Timed { ticks: tick.saturating_sub(since), sector: sector as u32, is_valid }, is_whole)
        }
    };
    let laps = LapTimes { lap, last: entry.last, best: entry.best };
    (laps, Details { is_whole, current: entry.sectors, last: entry.last_sectors, laps: entry.timed as u64, ..Details::NONE })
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
    let casters = match board.casters {
        0 => None,
        1 => Some(String::from("1 broadcasts")),
        casters => Some(format!("{casters} broadcast")),
    };
    let rules = match board.level {
        Level::Off => None,
        Level::Warnings => Some(String::from("rules: warnings")),
        Level::Penalties => Some(String::from("rules: penalties")),
    };
    let foot = rules.into_iter().chain(casters).collect::<Vec<_>>().join(", ");
    Some(Table { title: board.name.clone(), note: note(board, now.tick), rows, foot })
}

/// What goes on or comes next.
pub fn note(board: &Board, tick: u64) -> String {
    let count = |number: u32, what: &str| format!("{number} {what}{}", if number == 1 { "" } else { "s" });
    let next = if board.has_qualifying { "qualifying" } else { "race" };
    match (board.phase, seconds_left(board, tick)) {
        (Phase::Race, _) => count(board.laps, "lap"),
        (Phase::Practice, None) => String::from("practice"),
        // The race waits for a second driver.
        (Phase::Practice, Some(0)) => String::from("a race needs two"),
        (Phase::Practice, Some(left)) => format!("{next} in {}:{:02}", left / 60, left % 60),
        (Phase::Qualifying, Some(0)) => String::from("last laps"),
        (Phase::Qualifying, Some(left)) => format!("qualifying {}:{:02}", left / 60, left % 60),
        (Phase::Countdown, Some(left)) => format!("race in {left} s"),
        (Phase::Results, Some(left)) => format!("practice in {left} s"),
        _ => String::new(),
    }
}

/// The quickest first, as on the grid.
fn practice_rows(board: &Board, own: Option<usize>) -> Vec<Row> {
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
            is_own: Some(entry.place as usize) == own,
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
                // With the penalties, as in the order.
                let ticks = finish.ticks_with(car.penalty);
                match winner {
                    None => {
                        winner = Some((finish.laps, ticks));
                        clock(ticks)
                    }
                    Some((laps, first)) => match laps.saturating_sub(finish.laps) {
                        0 => format!("+{:.3}", ticks.saturating_sub(first) as f64 * tb_types::DT),
                        1 => String::from("1 lap behind"),
                        laps => format!("{laps} laps behind"),
                    },
                }
            }
            Fate::Out | Fate::Empty => String::from("out"),
            Fate::Disqualified { .. } => String::from("black flag"),
            _ if entry.stage == Stage::Away => String::from("away"),
            _ => match leader {
                None => String::from("leads"),
                Some(metres) => format!("+{:.0} m", f64::max(metres - car.metres, 0.0)),
            },
        };
        leader = leader.or(Some(car.metres));
        let mut name = entry.name.clone();
        if car.penalty > 0 {
            name.push_str(&format!(" +{} s", car.penalty));
        }
        if board.phase == Phase::Results && car.points > 0 {
            name.push_str(&format!(", {} {}", car.points, if car.points == 1 { "point" } else { "points" }));
        }
        rows.push(Row {
            name,
            value,
            is_own: car.number == race.player,
            is_quiet: matches!(car.fate, Fate::Out | Fate::Empty | Fate::Disqualified { .. }) || entry.stage != Stage::Present,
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

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use tb_types::LapTime;
    use timing::Splits;

    pub(in crate::all) fn entry(place: u8, stage: Stage, best: Option<u64>) -> Entry {
        Entry {
            place,
            stage,
            name: format!("P{place}"),
            livery: 0,
            setup: [None; 8],
            setup_number: 0,
            is_ready: place == 2,
            best,
            last: None,
            drive: Drive::None,
            sectors: Splits::NONE,
            last_sectors: Splits::NONE,
            best_sectors: Splits::NONE,
            timed: 0,
            ruling: None,
            penalty: 0,
            points: 0,
            contact: None,
            fate: wire::Fate::None,
        }
    }

    pub(in crate::all) fn board(phase: Phase, ends: Option<u64>) -> Board {
        let players = vec![
            entry(0, Stage::Present, None),
            entry(2, Stage::Present, Some(90_000)),
            entry(5, Stage::Away, Some(80_000)),
        ];
        Board { name: String::from("Home"), phase, ends, go_at: 0, laps: 1, has_contact: false, level: Level::Off, has_qualifying: false, casters: 0, minute: 900, players }
    }

    fn now(board: Board) -> OnlineNow {
        OnlineNow {
            connection: Connection::Online,
            place: Some(0),
            is_caster: false,
            board: Some(Arc::new(board)),
            ping: None,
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
    fn qualifying_says_what_still_counts() {
        let mut board = Board { has_qualifying: true, ..board(Phase::Practice, Some(63_500)) };
        assert!(note(&board, 1000) == "qualifying in 1:03");
        board.phase = Phase::Qualifying;
        assert!(note(&board, 1000) == "qualifying 1:03" && note(&board, 63_500) == "last laps");
        let told = |board: &Board, tick: u64| lasting(&OnlineNow { tick, ..now(board.clone()) }, None, "R");
        assert!(told(&board, 1000).unwrap().starts_with("Qualifying"));
        let lap = |since: u64, is_valid: bool| Drive::Timed { since, sector: 0, is_valid, is_whole: true };
        board.players[0].drive = lap(63_500, true);
        assert!(told(&board, 1000).is_none() && told(&board, 64_000).unwrap().contains("still counts"));
        board.players[0].is_ready = true;
        assert!(told(&board, 64_000).unwrap().contains("nobody waits"));
        for drive in [lap(63_501, true), lap(60_000, false), Drive::Out] {
            board.players[0].drive = drive;
            assert!(told(&board, 64_000).unwrap().contains("The others"));
        }
    }

    #[test]
    fn who_watches_is_told_whom() {
        let mut board = board(Phase::Race, None);
        board.players[0].stage = Stage::Watching;
        let mut now = now(board);
        assert!(lasting(&now, Some(2), "R").unwrap().ends_with("This is P2, and R shows the next car"));
        now.connection = Connection::Lost;
        assert!(lasting(&now, None, "R").unwrap().starts_with("Nothing comes"));
        now.board = None;
        now.connection = Connection::Asking;
        assert!(lasting(&now, None, "R").is_none() && table(&now, &None).is_none());
    }

    /// The times have the penalties in them, as the order has, and in the results everybody's points are beside the name.
    #[test]
    fn penalties_and_points_are_in_the_table() {
        let home = |ticks: u64| Fate::Finished(race::Finish { ticks, past: 0.0, laps: 1 });
        let cars = [(2, home(99_000), 0, 1), (5, home(98_000), 3, 6), (0, Fate::Disqualified { since: 0 }, 0, 13)]
            .map(|(number, fate, penalty, points)| session::Standing { number, fate, metres: 0.0, penalty, points });
        let rows = |phase: Phase| {
            let race = RaceNow::new(race::Phase::Over, 103_000, 1, 0, &cars);
            let rows = table(&now(board(phase, Some(5_000))), &Some(race)).unwrap().rows;
            rows.into_iter().map(|row| format!("{}: {}", row.name, row.value)).collect::<Vec<_>>()
        };
        assert!(rows(Phase::Results) == ["P2, 1 point: 1:39.000", "P5 +3 s, 6 points: +2.000", "P0, 13 points: black flag"]);
        assert!(rows(Phase::Race) == ["P2: 1:39.000", "P5 +3 s: +2.000", "P0: black flag"]);
    }

    /// While the car is still on the road, the band says it. Then they watch the others.
    #[test]
    fn who_has_the_black_flag_watches() {
        let mut board = board(Phase::Race, None);
        board.players[0].fate = wire::Fate::Disqualified;
        let now = now(board);
        assert!(lasting(&now, None, "R").is_none());
        assert!(lasting(&now, Some(2), "R").unwrap() == "You were disqualified for too many incident points. This is P2, and R shows the next car");
    }

    #[test]
    fn whoever_broadcasts_reads_it_in_the_corner() {
        let mut now = now(board(Phase::Countdown, Some(9000)));
        assert!(lasting(&now, None, "R").is_some() && news_for_caster(&now).is_none());
        (now.is_caster, now.place) = (true, None);
        assert!(lasting(&now, None, "R").is_none() && news_for_caster(&now).is_none());
        let mut empty = board(Phase::Empty, None);
        (empty.players, empty.casters) = (Vec::new(), 2);
        assert!(table(&OnlineNow { board: Some(Arc::new(empty.clone())), ..now.clone() }, &None).unwrap().foot == "2 broadcast");
        for (level, foot) in [(Level::Warnings, "rules: warnings, 2 broadcast"), (Level::Penalties, "rules: penalties, 2 broadcast")] {
            let ruled = Board { level, ..empty.clone() };
            assert!(table(&OnlineNow { board: Some(Arc::new(ruled)), ..now.clone() }, &None).unwrap().foot == foot);
        }
        now.board = Some(Arc::new(empty));
        assert!(news_for_caster(&now).unwrap().starts_with("Nobody"));
        now.connection = Connection::Lost;
        assert!(lasting(&now, None, "R").is_none() && news_for_caster(&now).unwrap().starts_with("Nothing comes"));
    }

    #[test]
    fn the_time_of_a_lap_is_the_servers() {
        let mut entry = entry(3, Stage::Present, Some(90_000));
        let at = |entry: &Entry, tick: u64| laps_of(entry, tick);
        assert!(at(&entry, 500).0.lap == Lap::None && at(&entry, 500).0.best == Some(90_000));
        entry.drive = Drive::Out;
        assert!(at(&entry, 500).0.lap == Lap::Out && !at(&entry, 500).1.is_whole);
        entry.drive = Drive::Timed { since: 1000, sector: 1, is_valid: false, is_whole: true };
        entry.last = Some(LapTime { ticks: 91_000, is_valid: true });
        (entry.sectors, entry.last_sectors, entry.timed) = (Splits::of(&[30_000]), Splits::of(&[30_100, 60_900]), 2);
        let (laps, details) = at(&entry, 32_500);
        assert!(laps == LapTimes { lap: Lap::Timed { ticks: 31_500, sector: 1, is_valid: false }, last: entry.last, best: Some(90_000) });
        assert!(details == Details { is_whole: true, current: entry.sectors, last: entry.last_sectors, laps: 2, ..Details::NONE });
        // The car in the picture is a little behind the news.
        assert!(matches!(at(&entry, 990).0.lap, Lap::Timed { ticks: 0, .. }));
    }

    #[test]
    fn the_version_is_beside_the_content() {
        let folder = std::env::temp_dir().join(format!("trailbrake-version-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("content/cars")).unwrap();
        let cars = String::from(folder.join("content/cars").to_str().unwrap());
        assert!(version(&cars) == DEVELOPMENT);
        std::fs::write(folder.join("version"), "beta 2026-12-24 abc\r\n").unwrap();
        assert!(version(&cars) == "beta 2026-12-24 abc");
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(version("nowhere/content/cars") == DEVELOPMENT && version("content/cars") == DEVELOPMENT);
    }

    /// The game says what it lacks, or that it couldn't change, and not only that something is wrong.
    #[test]
    fn who_is_elsewhere_learns_where() {
        let cars = Cars::new("content/cars", None, Vec::new());
        let tracks = Tracks::new("content/tracks", None, false);
        let of = |car: &str, track: &str, has_it: bool, has_tried: bool| {
            let (car, track) = (String::from(car), String::from(track));
            reason(&End::Because(guest::Why::Elsewhere { car, track, content: 1 }), has_it, has_tried, &cars, &tracks)
        };
        let could = "Everybody drives the GT3 on the track Falkenbruchring there, and your game couldn't change to that.";
        assert!(of("gt3", "falkenbruch", true, true) == could);
        assert!(of("gt3", "falkenbruch", true, false).ends_with("there now. Try again, and your game changes to that."));
        assert!(of("gt3", "falkenbruch", false, false).ends_with("though the version is the same."));
        assert!(of("gt3", "oval", false, false) == "Everybody drives the GT3 on the track oval there, and your game has no oval.");
    }
}
