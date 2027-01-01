mod pages;

use std::fs;
use std::thread;
use std::time::Duration;

use coach::{corners_of, Attempt, First, Goal, Now, Part, Plan, Range, Report, Review, Start, State, Then, Verdict};
use json::Json;
use math::vec3;
use mcp::Tools;
use tb_types::{TrackPoint, Weather, KMH_PER_M_S};
use trace::{Path, Recorder, Sample};

use crate::disk::Disk;
use crate::drive::Drive;
use crate::orders;
use crate::places::Content;
use crate::tools::{stamp, Desk};

const ROUND: f64 = 1000.0;
const TIME: u64 = 1_798_467_302;

/// From `from` on for `way` m, at 50 m/s, but slower by `loss` between 950 and 50 m, where the brake is on from 900 m to 950 m and the
/// throttle comes at 60 m.
fn path(from: f64, way: f64, loss: f64) -> Path {
    path_on(ROUND, from, way, |place| if (50.0..950.0).contains(&place) { 50.0 } else { 50.0 - loss })
}

/// On a track that is so long, with these speeds.
fn path_on(round: f64, from: f64, way: f64, speed_at: impl Fn(f64) -> f64) -> Path {
    let mut recorder = Recorder::new();
    let (mut along, mut time) = (from, 0);
    while along <= from + way {
        let place = along.rem_euclid(round);
        let speed = speed_at(place);
        let mut sample = Sample { time, ..Sample::NOTHING };
        let car = &mut sample.snapshot;
        car.tick = time;
        car.gear = 3;
        car.body.velocity = vec3(speed, 0.0, 0.0);
        car.place = Some(TrackPoint { distance: place, offset: 2.0 });
        car.control.brake = if (900.0..950.0).contains(&place) { 0.8 } else { 0.0 };
        car.control.throttle = if (60.0..900.0).contains(&place) { 1.0 } else { 0.0 };
        recorder.push(&sample, time == 0);
        along += speed * 0.02;
        time += 20;
    }
    recorder.path().unwrap()
}

const CORNER: &str = "[corner 1]\nname = Kehre\nnumbers = 1, 2\nfrom = 950\nto = 50\nside = left\nangle = 90\nradius = 60, 30\n";

/// The start line is in the middle of it, as an attempt may have it.
#[test]
fn a_corner_over_the_start_line_is_told_and_compared() {
    let corners = corners_of(CORNER);
    assert!(corners.len() == 1 && corners[0].radius == [60.0, 30.0] && !corners[0].is_right);
    let mut slow = Drive::new(path(800.0, 400.0, 10.0), ROUND).unwrap();
    let mut quick = Drive::new(path(850.0, 300.0, 0.0), ROUND).unwrap();
    let told = slow.corners(&corners, None, None, Some(&quick));
    for words in ["Kehre: braking from 900 m at 180 km/h", "lowest 144.0 km/h", "in gear 3", "full throttle from 60 m", "offsets 2.0 / 2.0 / 2.0"] {
        assert!(told.contains(words), "{words} isn't in: {told}");
    }
    // 100 m at 40 m/s and at 50 m/s.
    let lost = told.split("in Kehre: +").nth(1).and_then(|rest| rest.split(' ').next()).unwrap().parse::<f64>().unwrap();
    assert!((lost - 0.5).abs() < 0.03, "{told}");
    // Outside of the corner there is none to tell of.
    assert!(slow.corners(&corners, Some(820.0), Some(900.0), None).is_empty());
    let table = slow.table(Some(940.0), Some(20.0), 10.0, &[0], Some(&mut quick));
    let places: Vec<f64> = table.lines().skip(1).map(|line| line.split(", ").next().unwrap().parse().unwrap()).collect();
    assert_eq!(places, [940.0, 950.0, 960.0, 970.0, 980.0, 990.0, 0.0, 10.0, 20.0], "{table}");
    assert!(table.lines().all(|line| line.split(", ").count() == 15), "{table}");
    assert!((slow.time_at(0.0, false).unwrap() - 4.25).abs() < 0.03 && slow.time_at(700.0, false).is_none_or(|time| time == 0.0));
    let long = slow.table(None, None, 0.2, &[], None);
    assert!(long.lines().count() < 800 && long.contains("Go on with from = "), "{}", long.lines().count());
}

/// Drives past places with these speeds, with the brake on where the last one is true.
fn drive_of(from: f64, way: f64, speed_at: impl Fn(f64) -> (f64, bool)) -> Drive {
    let mut recorder = Recorder::new();
    let (mut along, mut time) = (from, 0);
    while along <= from + way {
        let place = along.rem_euclid(ROUND);
        let (speed, is_braking) = speed_at(place);
        let mut sample = Sample { time, ..Sample::NOTHING };
        let car = &mut sample.snapshot;
        (car.tick, car.gear) = (time, 3);
        car.body.velocity = vec3(speed, 0.0, 0.0);
        car.place = Some(TrackPoint { distance: place, offset: 0.0 });
        car.control.brake = if is_braking { 0.8 } else { 0.0 };
        recorder.push(&sample, time == 0);
        along += speed * 0.02;
        time += 20;
    }
    Drive::new(recorder.path().unwrap(), ROUND).unwrap()
}

const TWO: &str = "[corner 1]\nname = Erste\nnumbers = 1\nfrom = 100\nto = 200\nside = left\nangle = 90\nradius = 60, 60\n
[corner 2]\nname = Zweite\nnumbers = 2\nfrom = 500\nto = 600\nside = right\nangle = 90\nradius = 60, 60\n";

/// From 60 m/s down to 30 between 400 and 480 m, and a dab for the balance in the corner.
fn into_the_second(place: f64) -> (f64, bool) {
    match place {
        400.0..480.0 => (60.0 - (place - 400.0) * 0.375, true),
        480.0..540.0 => (30.0, false),
        540.0..545.0 => (29.0, true),
        545.0..650.0 => (28.9, false),
        _ => (60.0, false),
    }
}

#[test]
fn braking_begins_where_it_begins() {
    let corners = corners_of(TWO);
    // The attempt begins after the first corner, so that isn't in it.
    for from in [0.0, 250.0] {
        let told = drive_of(from, 700.0, into_the_second).corners(&corners, None, None, None);
        let line = told.lines().find(|line| line.starts_with("Zweite")).unwrap();
        assert!(line.contains("braking from 40") && line.contains("at 21") && !line.contains("again"), "{told}");
        assert_eq!(told.contains("Erste"), from == 0.0, "{told}");
    }
}

/// A lap begins a few cm after the line, and its place 0 is there. Its end is there, too.
#[test]
fn a_whole_lap_has_a_beginning_and_an_end() {
    let corners = corners_of(TWO);
    let mut slow = drive_of(0.04, 999.9, into_the_second);
    let quick = drive_of(0.4, 999.5, |_| (60.0, false));
    assert_eq!(slow.time_at(0.0, false), Some(0.0));
    assert_eq!(slow.time_at(0.0, true), Some(slow.seconds()));
    assert!(slow.table(Some(0.0), Some(50.0), 10.0, &[], None).lines().count() > 5);
    let told = slow.corners(&corners, None, None, Some(&quick));
    // What is lost in each part is together what the lap loses.
    let parts = told.lines().filter(|line| line.starts_with("- "));
    let lost: f64 = parts.map(|line| line.split(": ").nth(1).unwrap().trim_end_matches(" s").parse::<f64>().unwrap()).sum();
    assert!((lost - (slow.seconds() - quick.seconds())).abs() < 0.005, "{lost}: {told}");
    // One that is compared with itself loses nothing, also just before the line, where a lap could be at its beginning.
    for begin in [0.04, 999.98] {
        let (mut one, mut same) = (drive_of(begin, 1000.02, into_the_second), drive_of(begin, 1000.02, into_the_second));
        assert_eq!(one.time_at(0.0, true), Some(one.seconds()));
        for (from, to) in [(None, None), (Some(0.0), Some(0.0)), (None, Some(0.0)), (Some(996.0), None), (Some(550.0), Some(998.0))] {
            let table = one.table(from, to, 1.0, &[], Some(&mut same));
            let numbers = table.lines().skip(1).filter(|line| !line.starts_with("This is as much"));
            let rows: Vec<Vec<f64>> = numbers.map(|line| line.split(", ").map(|value| value.parse().unwrap_or(0.0)).collect()).collect();
            assert!(rows.len() > 2 && rows.iter().all(|row| row.len() == 14 && row[8].abs() < 0.0011), "{begin} {from:?} {to:?}: {table}");
            let told = one.corners(&corners, from, to, Some(&same));
            assert!(told.lines().filter(|line| line.starts_with("- ")).all(|line| line.ends_with("0.000 s")), "{told}");
        }
        let last = one.table(Some(996.0), None, 1.0, &[], None);
        assert!(last.lines().nth(1).unwrap().starts_with("996.0"), "{last}");
    }
    // An attempt that rolls back at its end: the furthest place counts, and not where it stood last.
    let spun = || {
        let mut recorder = Recorder::new();
        for step in 0..500u64 {
            let mut sample = Sample { time: step * 20, ..Sample::NOTHING };
            let place = if step < 300 { 300.0 + step as f64 } else { 600.0 - (step - 300) as f64 * 0.05 };
            sample.snapshot.tick = sample.time;
            sample.snapshot.place = Some(TrackPoint { distance: place, offset: 0.0 });
            recorder.push(&sample, step == 0);
        }
        Drive::new(recorder.path().unwrap(), ROUND).unwrap()
    };
    let told = spun().corners(&corners, None, None, Some(&spun()));
    assert!(told.lines().last().unwrap().ends_with("0.000 s"), "{told}");
    let nowhere = drive_of(300.0, 100.0, |_| (60.0, false)).table(Some(700.0), None, 10.0, &[], None);
    assert!(nowhere.contains("It goes from 300 m to "), "{nowhere}");
}

fn json(text: &str) -> Json {
    json::read(text).unwrap()
}

fn ordered(text: &str) -> Result<Plan, String> {
    orders::plan(&json(text), "ring", "roadster", |lap, place, _| if lap == "one" { Ok(place / 50.0) } else { Err(String::from("no lap")) })
}

#[test]
fn a_wish_becomes_a_plan() {
    let plan = ordered(
        r#"{"title":"Later","note":"Brake\nlater.","start":{"place":800,"speed":180,"offset":-2.5,"gear":4},"end_place":100,"tyres":"cold","abs":false,
        "setup":{"name":"Mine","values":{"powertrain.brake_bias":0.61}}}"#,
    )
    .unwrap();
    let exercise = &plan.exercises[0];
    assert_eq!((exercise.note.as_deref(), exercise.has_abs, exercise.has_traction_control), (Some("Brake later."), Some(false), None));
    let Start::Driven { speed: Some(speed), offset: Some(offset), gear: Some(4), place, end } = exercise.start else { panic!("{exercise:?}") };
    assert!((speed.least * KMH_PER_M_S - 180.0).abs() < 0.01 && offset.least == -2.5 && (place, end) == (800.0, 100.0));
    assert!(exercise.setup.as_ref().unwrap().values.iter().flatten().eq([&0.61]));
    let piece = ordered(r#"{"title":"Again","start":{"lap":"one","from_place":100,"to_time":7.5}}"#).unwrap();
    assert_eq!(piece.exercises[0].start, Start::Piece { lap: String::from("one"), from: 2.0, to: 7.5 });
}

#[test]
fn a_set_with_goals_and_ranges_becomes_a_plan() {
    let plan = ordered(
        r#"{"title":"One","start":{"place":800,"speed":195,"speed_to":180,"offset":1},"end_place":100,"goal":{"times":3,"braking":40,"last_speed":180,"faster_by":3.6},
        "more":[{"title":"Two","start":{"lap":"one","from_place":100,"to_place":300},"goal":{"then":"next"}},{"title":"Three","start":{"place":1},"end_place":90}]}"#,
    )
    .unwrap();
    let [one, two, three] = &plan.exercises[..] else { panic!("{plan:?}") };
    let Start::Driven { speed, offset, .. } = one.start else { panic!("{one:?}") };
    assert_eq!((speed, offset), (Some(Range { least: 50.0, most: 54.167 }), Some(Range::only(1.0))));
    let least = Goal { times: 1, time: None, lowest_speed: None, last_speed: None, braking: None, then: Then::Next };
    assert_eq!(one.goal, Some(Goal { times: 3, braking: Some(40.0), last_speed: Some(50.0), then: Then::Faster(1.0), ..least }));
    assert!(two.goal == Some(least) && three.goal.is_none());
}

#[test]
fn a_wrong_wish_is_refused_with_its_reason() {
    for (wrong, reason) in [
        (r#"{}"#, "`start` is missing"),
        (r#"{"start":{"place":1},"end_place":9}"#, "`title` is missing"),
        (r#"{"title":"A","start":{"place":1}}"#, "`end_place` is missing"),
        (r#"{"title":"A","start":{"place":"far"},"end_place":9}"#, "`start.place` has to be a number"),
        (r#"{"title":"A","start":{"plaec":1},"end_place":9}"#, "There is no `start.plaec`. It may have: place"),
        (r#"{"title":"A","start":{"place":1,"to_place":1},"end_place":9}"#, "needs `start.lap`"),
        (r#"{"title":"A","start":{"lap":"one","from_place":1}}"#, "either `start.to_place` or"),
        (r#"{"title":"A","start":{"lap":"two","from_place":1,"to_place":2}}"#, "no lap"),
        (r#"{"title":"A","start":{"lap":"one","from_place":9,"to_place":2}}"#, "later than"),
        (r#"{"title":"A","start":{"lap":"one","speed":9,"from_place":1,"to_place":2}}"#, "leave `start.speed` out"),
        (r#"{"title":"A","start":{"place":1,"speed_to":9},"end_place":9}"#, "`speed_to` is the other end of a range, and needs `speed`"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"goal":{"then":"faster"}}"#, "needs `goal.faster_by`"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"goal":{"then":"next","faster_by":5}}"#, "only for `goal.then` = faster"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"goal":{"then":"again"}}"#, "stay, faster or next"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"more":[{"title":"B","start":{"place":1}}]}"#, "`more[0].end_place` is missing"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"more":[{"title":"B","start":{"plce":1}}]}"#, "There is no `more[0].start.plce`"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"more":[{"title":"B","message":"Hi"}]}"#, "There is no `more[0].message`"),
        (r#"{"title":"A #1","start":{"place":1},"end_place":9}"#, "signs that a file can't hold"),
        (r#"{"title":"A","start":{"place":1},"end_place":9,"setup":{"values":{"mass":1}}}"#, "There is no `setup.values.mass`"),
    ] {
        let refused = ordered(wrong).unwrap_err();
        assert!(refused.contains(reason), "{wrong}: {refused}");
    }
    let long = format!(r#"{{"title":"{}","start":{{"place":1}},"end_place":9}}"#, "a".repeat(61));
    assert!(ordered(&long).unwrap_err().contains("more than 60"));
    // The lap of the last one is never looked for: each would be read from the disk.
    let set = |more: usize| format!(r#"{{"title":"A","start":{{"place":1}},"end_place":9,"more":[{}]}}"#, vec![r#"{"title":"B","start":{"lap":"gone","from_place":1,"to_place":9}}"#; more].join(","));
    assert!(ordered(&set(20)).unwrap_err().contains("up to 20 exercises") && ordered(&set(19)).unwrap_err().contains("no lap"));
}

struct Player {
    folder: String,
    desk: Desk,
}

impl Player {
    fn new(name: &str) -> Player {
        let folder = std::env::temp_dir().join(format!("trailbrake-agent-{}-{name}", std::process::id())).to_str().unwrap().to_string();
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(format!("{folder}/practice")).unwrap();
        let content = format!("{folder}/content");
        fs::create_dir_all(format!("{content}/tracks")).unwrap();
        fs::create_dir_all(format!("{content}/cars")).unwrap();
        fs::write(format!("{content}/tracks/ring.track"), include_str!("shipped/test-oval.track")).unwrap();
        fs::write(format!("{content}/cars/roadster.car"), include_str!("shipped/roadster.car")).unwrap();
        let desk = Desk::new(Disk::new(Some(folder.clone())), Content::read(&content), || TIME, 4711);
        Player { folder, desk }
    }

    fn ask(&mut self, tool: &str, arguments: &str) -> Result<String, String> {
        self.desk.call(tool, &json(arguments))
    }

    fn plays(&self, age: u64, is_agent_on: bool) {
        let now = Now { time: TIME - age, program: String::from("Trailbrake"), track: String::from("ring"), car: String::from("roadster"), weather: Weather::Dry, is_mph: false, is_agent_on, running: None };
        fs::write(format!("{}/practice/game.txt", self.folder), now.text()).unwrap();
    }

    /// Answers the next plan as the game would.
    fn answers(&self, name: &str, report: Report) {
        let (plan, result) = (format!("{}/practice/{name}.exercise", self.folder), format!("{}/practice/{name}.result", self.folder));
        thread::spawn(move || {
            for _ in 0..2000 {
                if fs::exists(&plan).unwrap() {
                    // Under another name first, as the store does it.
                    fs::write(format!("{result}.new"), report.text()).unwrap();
                    return fs::rename(format!("{result}.new"), result).unwrap();
                }
                thread::sleep(Duration::from_millis(2));
            }
        });
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

const FIRST: &str = "2026-12-28-141502z-4711";
const WISH: &str = r#"{"title":"Later","start":{"place":100},"end_place":300}"#;

#[test]
fn nothing_is_shown_without_the_players_leave() {
    assert_eq!(format!("{}-4711", stamp(TIME)), FIRST);
    assert_eq!((stamp(951_782_400), stamp(0)), (String::from("2000-02-29-000000z"), String::from("1970-01-01-000000z")));
    let mut player = Player::new("off");
    let closed = [("laps", "{}"), ("look_at_lap", r#"{"lap":"a"}"#), ("results", "{}"), ("set_exercise", WISH), ("say", r#"{"text":"Hi"}"#), ("show_page", r#"{"title":"A","blocks":[{"kind":"text","text":"B"}]}"#)];
    let is_refused = |player: &mut Player| closed.iter().all(|(tool, arguments)| player.ask(tool, arguments).unwrap_err().contains("AI agent"));
    assert!(is_refused(&mut player));
    // What the game says counts before what the settings say.
    fs::write(format!("{}/settings.txt", player.folder), "[driving]\nai_agent = on\n").unwrap();
    player.plays(5, false);
    assert!(is_refused(&mut player));
    assert!(player.ask("overview", "{}").unwrap().contains("can't see laps"));
    // That was a game that is closed by now.
    player.plays(100, false);
    assert!(player.ask("laps", r#"{"track":"ring","car":"roadster"}"#).unwrap().contains("no kept laps"));
    assert!(player.ask("set_exercise", WISH).unwrap_err().contains("isn't running"));
    assert!(fs::read_dir(format!("{}/practice", player.folder)).unwrap().count() == 1);
}

#[test]
fn laps_in_different_weather_are_not_compared() {
    let mut player = Player::new("weather");
    player.plays(5, true);
    let folder = format!("{}/laps/ring/roadster", player.folder);
    fs::create_dir_all(&folder).unwrap();
    for (name, head) in [("old", "[lap]\n"), ("dry", "[lap]\nweather = dry\n"), ("wet", "[lap]\nweather = rain\n")] {
        fs::write(format!("{folder}/{name}.lap"), trace::file::write(head, &path(0.0, 990.0, 0.0)).unwrap()).unwrap();
    }
    let mut compared = |lap: &str, other: &str| player.ask("look_at_lap", &format!(r#"{{"lap":"{lap}","other":"{other}"}}"#));
    assert!(compared("old", "dry").unwrap().contains("The other takes"));
    assert!(compared("wet", "dry").unwrap_err().contains("different weather") && compared("old", "wet").is_err());
}

#[test]
fn the_games_answer_comes_back() {
    let mut player = Player::new("on");
    player.plays(5, true);
    assert!(player.ask("overview", "{}").unwrap().contains("on the track ring in the car roadster"));
    let waiting = Report::new(State::Waiting, Some(String::from("The player has a button for it.")));
    player.answers(FIRST, waiting);
    let set = player.ask("set_exercise", WISH).unwrap();
    assert!(set.contains(FIRST) && set.contains("has a button"), "{set}");
    // In the same second, and after the first one by name.
    let second = format!("{FIRST}-2");
    player.answers(&second, Report::new(State::Refused, Some(String::from("Too fast."))));
    assert!(player.ask("set_exercise", WISH).unwrap_err().contains("Too fast."));
    player.answers(&format!("{FIRST}-3"), Report::new(State::Shown, None));
    assert_eq!(player.ask("say", r#"{"text":"Well done."}"#).unwrap(), "The player sees it.");
    // The last one with an exercise, and not the words.
    assert!(player.ask("results", "{}").unwrap().starts_with(&format!("{second} is refused. Too fast.")));
    let first = First { number: 1, time: Some(9.5), speed: 50.0, offset: 1.0, gear: 4 };
    let part = Part { firsts: vec![first], ..Part::new() };
    let running = Report { state: State::Running, reason: None, review: None, parts: vec![part] };
    fs::write(format!("{}/practice/{FIRST}.result", player.folder), running.text()).unwrap();
    let results = player.ask("results", &format!(r#"{{"exercise":"{FIRST}"}}"#)).unwrap();
    assert!(results.contains("is running") && results.contains("180.0 km/h") && results.contains("took 9.500 s"), "{results}");
    assert!(player.ask("results", &format!(r#"{{"exercise":"{FIRST}","attempt":3}}"#)).unwrap_err().contains("no path of attempt 3"));
    // An older game wrote other results.
    fs::write(format!("{}/practice/{FIRST}.result", player.folder), running.text().replace("version = 2", "version = 1")).unwrap();
    assert!(player.ask("results", &format!(r#"{{"exercise":"{FIRST}"}}"#)).unwrap().contains("from another version"));
    let outside = player.ask("results", r#"{"exercise":"../../settings"}"#).unwrap_err();
    assert!(outside.contains("no exercise"), "{outside}");
}

/// 0 is the first drive from the start that the attempt had, and not just any.
#[test]
fn an_attempt_goes_against_the_first_drive_of_its_own_start() {
    let mut player = Player::new("starts");
    player.plays(5, true);
    let first = |number: u32| First { number, time: Some(5.0), speed: 50.0, offset: 1.0, gear: 4 };
    let attempt = |number: u32, first: u32, meets_goal: bool| Attempt {
        number,
        first,
        verdict: Verdict::Done,
        meets_goal,
        time: 5.0,
        braking: None,
        lowest_speed: 40.0,
        last_speed: 50.0,
    };
    let one = Part { reached: Some(2), firsts: vec![first(1), first(2)], attempts: vec![attempt(1, 2, false), attempt(2, 1, true)], starts: 2, wished: 10, reason: None };
    let refused = Part { reason: Some(String::from("Too fast.")), ..Part::new() };
    let last = Part { firsts: vec![first(3)], attempts: vec![attempt(3, 3, false)], ..Part::new() };
    let set = r#"{"title":"One","start":{"place":100},"end_place":300,"goal":{"then":"next"},"more":[{"title":"Two","start":{"place":100},"end_place":300},
        {"title":"Three","start":{"place":100},"end_place":300}]}"#;
    player.answers(FIRST, Report { state: State::Running, reason: None, review: None, parts: vec![one, refused, last] });
    assert!(player.ask("set_exercise", set).unwrap().contains("it runs"));
    let told = player.ask("results", "{}").unwrap();
    for words in ["Exercise 1 of 3, One:", "reached by attempt 2", "Of 10 starts in that range, 2 can be driven", "1, 2, done, 5.000, none, 144.0, 180.0, no", "2, 1, done", "It can't be driven. Too fast.", "3, 3, done, 5.000, none, 144.0, 180.0\n"] {
        assert!(told.contains(words), "{words} isn't in {told}");
    }
    // Each first drive begins somewhere else, and so do the attempts.
    for (name, from) in [("s1", 100.0), ("s2", 110.0), ("s3", 120.0), ("1", 111.0), ("2", 101.0), ("3", 121.0)] {
        fs::write(format!("{}/practice/{FIRST}-{name}.attempt", player.folder), trace::file::write("", &path(from, 200.0, 0.0)).unwrap()).unwrap();
    }
    for (attempt, from, first) in [(1, "111", "110"), (2, "101", "100"), (3, "121", "120"), (0, "120", "120")] {
        let alone = player.ask("results", &format!(r#"{{"attempt":{attempt}}}"#)).unwrap();
        assert!(alone.contains(&format!("It goes from {from} m")), "{alone}");
        let against = player.ask("results", &format!(r#"{{"attempt":0,"exercise":"{FIRST}","other":{attempt},"from":130}}"#)).unwrap();
        assert!(against.contains(&format!("It goes from {first} m")), "{against}");
        assert!(attempt == 0 || against.contains(&format!(", against attempt {attempt}. ")), "{against}");
    }
}

#[test]
fn a_review_is_told_once_and_can_be_waited_for() {
    let mut player = Player::new("review");
    player.plays(5, true);
    let set = r#"{"title":"One","start":{"place":100},"end_place":300,"goal":{"last_speed":160}}"#;
    let running = |review: Option<Review>| Report { state: State::Running, reason: None, review, parts: Vec::new() };
    player.answers(FIRST, running(None));
    let told = player.ask("set_exercise", set).unwrap();
    assert!(told.contains("The goal of One has no `time`") && told.contains("follow along"), "{told}");
    let wait = r#"{"review":true,"wait":0.3}"#;
    assert!(player.ask("results", wait).unwrap().contains("no new review yet"));
    let result = format!("{}/practice/{FIRST}.result", player.folder);
    fs::write(&result, running(Some(Review { count: 1, attempt: 3 })).text()).unwrap();
    assert!(player.ask("results", wait).unwrap().contains("a review of attempt 3 now"));
    assert!(!player.ask("results", "{}").unwrap().contains("review"));
    // The second one comes while it waits, and an attempt before that doesn't end the waiting.
    let (path, texts) = (result.clone(), [Report { reason: Some(String::from("An attempt.")), ..running(Some(Review { count: 1, attempt: 3 })) }, running(Some(Review { count: 2, attempt: 7 }))]);
    let game = thread::spawn(move || {
        for report in texts {
            thread::sleep(Duration::from_millis(300));
            fs::write(format!("{path}.new"), report.text()).unwrap();
            fs::rename(format!("{path}.new"), &path).unwrap();
        }
    });
    let told = player.ask("results", r#"{"review":true,"wait":20}"#).unwrap();
    game.join().unwrap();
    assert!(told.contains("a review of attempt 7 now"), "{told}");
    // The game refused the next one, so the player still drives this one.
    let refused = format!("{FIRST}-2");
    player.answers(&refused, Report::new(State::Refused, Some(String::from("Too fast."))));
    assert!(player.ask("set_exercise", set).is_err());
    let now = Now { time: TIME, program: String::from("Trailbrake"), track: String::from("ring"), car: String::from("roadster"), weather: Weather::Dry, is_mph: false, is_agent_on: true, running: Some((String::from(FIRST), 1)) };
    fs::write(format!("{}/practice/game.txt", player.folder), now.text()).unwrap();
    assert!(player.ask("results", wait).unwrap().starts_with(&format!("{FIRST} is running")));
    player.plays(5, true);
    fs::remove_file(format!("{}/practice/{refused}.exercise", player.folder)).unwrap();
    // Nothing more comes of one that is over, also if its last review was missed.
    fs::write(&result, Report { state: State::Over, ..running(Some(Review { count: 3, attempt: 9 })) }.text()).unwrap();
    let told = player.ask("results", r#"{"review":true,"wait":20}"#).unwrap();
    assert!(told.contains("is over") && !told.contains("attempt 9"), "{told}");
}
