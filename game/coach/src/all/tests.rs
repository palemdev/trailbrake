use super::*;
use car_file::{Setup, Value};
use tb_types::Weather;

/// With all that a plan may have.
const WHOLE: &str = "
[practice]
version = 1
track = falkenbruch
car = roadster
message = Three things to try, Köhlerkehre first.

[exercise 1]
title = Köhlerkehre, 5 km/h faster
note = Brake at the same place as before and turn in later.   # for the player
tyres = cold
abs = off
traction_control = on
automatic_shifting = off

[start 1]
place = 2010
offset = 3.5
speed = 50, 53
gear = 4

[end 1]
place = 2260

[setup 1]
name = Stiff
front_axle.anti_roll = 20000

[goal 1]
time = 9.8
times = 3
lowest_speed = 20
last_speed = 30
braking = 40
then = faster
by = 1.4

[exercise 2]
title = The end of the best lap

[start 2]
lap = falkenbruch/roadster/083412-1
from = 70
to = 78.5

[goal 2]
then = next
";

const LEAST: &str = "
[practice]
version = 1
track = falkenbruch
car = roadster
[exercise 1]
title = Short
[start 1]
place = 100
[end 1]
place = 300
";

#[test]
fn a_whole_plan_is_read_and_written() {
    let plan = Plan::read(WHOLE).unwrap();
    let [first, second] = &plan.exercises[..] else { panic!() };
    let Start::Driven { place, offset, speed, gear, end } = &first.start else { panic!() };
    assert!((*place, *gear, *end) == (2010.0, Some(4), 2260.0) && *offset == Some(Range::only(3.5)));
    assert!(*speed == Some(Range { least: 50.0, most: 53.0 }));
    assert!(first.title.starts_with("Köhler") && first.note.as_ref().is_some_and(|note| note.ends_with("later.")));
    assert!((first.has_abs, first.has_traction_control, first.is_automatic) == (Some(false), Some(true), Some(false)));
    assert!(first.tyres == Some(Tyres::Cold));
    let mut setup = Setup::new("Stiff");
    setup.values[Value::FrontBar as usize] = Some(20_000.0);
    assert!(first.setup == Some(setup));
    assert!(first.goal.is_some_and(|goal| goal.times == 3 && goal.then == Then::Faster(1.4) && goal.braking == Some(40.0)));
    assert!(second.start == Start::Piece { lap: String::from("falkenbruch/roadster/083412-1"), from: 70.0, to: 78.5 });
    assert!(second.goal.is_some_and(|goal| goal.times == 1 && goal.then == Then::Next) && second.setup.is_none());
    assert!(Plan::read(&plan.text()).unwrap() == plan);
}

#[test]
fn what_is_left_out_is_the_players_or_the_drivers() {
    let plan = Plan::read(LEAST).unwrap();
    let exercise = &plan.exercises[0];
    assert!(exercise.start == Start::Driven { place: 100.0, offset: None, speed: None, gear: None, end: 300.0 });
    assert!(exercise.tyres.is_none() && exercise.has_abs.is_none() && exercise.goal.is_none() && plan.not_yet().is_none());
    assert!(Plan::read(&plan.text()).unwrap() == plan);
    let only_words = "[practice]\nversion = 1\ntrack = a\ncar = b\nmessage = Well done.\n";
    assert!(Plan::read(only_words).unwrap().exercises.is_empty());
}

#[test]
fn a_wrong_plan_is_refused_with_its_reason() {
    let long = "x".repeat(61);
    let changes = [
        ("version = 1", "version = 2", "the version has to be 1"),
        ("title = Short", "", "[exercise 1] lacks `title`"),
        ("title = Short", &format!("title = {long}"), "`title` has more than 60 characters"),
        ("title = Short", "title = a\u{7}b", "`title` has signs that can't be shown"),
        ("title = Short", "title = Short\nabs = maybe", "abs"),
        ("title = Short", "title = Short\nspeed = 3", "speed"),
        ("place = 100", "place = -1", "`place` has to be from 0 to 100000, found -1"),
        ("place = 100", "place = far", "place"),
        ("place = 100", "place = 100\nspeed = 9, 8", "`speed` has to be one number, or the least and the most of a range"),
        ("place = 100", "place = 100\ngear = 2.5", "`gear` has to be a whole number"),
        ("place = 100", "place = 100\nstate = 1", "state"),
        ("place = 100", "lap = a\nfrom = 5\nto = 4", "`to` has to be later than `from`"),
        ("place = 100", "lap = a\nfrom = 4\nto = 9\n[setup 1]\nname = b", "leave [setup 1] out"),
        ("title = Short\n[start 1]\nplace = 100", "title = a\nabs = on\n[start 1]\nlap = a\nfrom = 4\nto = 9", "leave `abs` out"),
        ("[end 1]\nplace = 300", "", "[end 1] lacks `place`"),
        ("[exercise 1]", "[exercise 2]", "exercise 2"),
        ("[end 1]", "[goal 1]\nthen = faster\n[end 1]", "[goal 1] lacks `by`"),
        ("title = Short", &format!("title = Short\nnote = {}", long.repeat(4)), "`note` has more than 240 characters"),
        ("[end 1]", "[setup 1]\nengine.power = 9000\n[end 1]", "engine.power"),
    ];
    for (old, new, reason) in changes {
        assert!(LEAST.contains(old), "{old}");
        let error = Plan::read(&LEAST.replacen(old, new, 1)).expect_err(new);
        assert!(error.message.contains(reason), "{new}: {error}");
    }
    let empty = Plan::read("[practice]\nversion = 1\ntrack = a\ncar = b\n").unwrap_err();
    assert!(empty.message.contains("neither"));
    let many: String = (2..=21).map(|n| format!("[exercise {n}]\ntitle = a\n[start {n}]\nplace = 1\n[end {n}]\nplace = 90\n")).collect();
    assert!(Plan::read(&format!("{LEAST}{many}")).is_err());
}

/// Every text up to each byte, and with each byte changed.
#[test]
fn damaged_files_never_panic() {
    let (plan, report, now) = (Plan::read(WHOLE).unwrap().text(), report().text(), now().text());
    for text in [&plan, &report, &now] {
        for at in 0..text.len() {
            for sign in [b'9', b'-', b'=', b'\n', b'['] {
                let mut bytes = text.clone().into_bytes();
                bytes[at] = sign;
                let changed = String::from_utf8_lossy(&bytes).into_owned();
                let _ = (Plan::read(&changed), Report::read(&changed), Now::read(&changed));
            }
            let cut = String::from_utf8_lossy(&text.as_bytes()[..at]).into_owned();
            let _ = (Plan::read(&cut), Report::read(&cut), Now::read(&cut));
        }
    }
}

#[test]
fn what_cant_be_done_yet_is_said() {
    let with = |old: &str, new: &str| Plan::read(&LEAST.replacen(old, new, 1)).unwrap().not_yet();
    assert!(Plan::read(WHOLE).unwrap().not_yet().is_some_and(|reason| reason.contains("sets")));
    assert!(with("[end 1]", "[goal 1]\ntimes = 2\n[end 1]").is_some_and(|reason| reason.contains("goals")));
    assert!(with("place = 100", "place = 100\nspeed = 30, 40").is_some_and(|reason| reason.contains("range")));
    assert!(with("place = 100", "place = 100\nspeed = 30").is_none());
}

fn report() -> Report {
    let attempt = |number: u32, verdict| Attempt {
        number,
        verdict,
        time: 9.875,
        braking: if number == 1 { None } else { Some(41.5) },
        lowest_speed: 21.25,
        last_speed: 33.5,
    };
    let attempts = vec![attempt(1, Verdict::Done), attempt(2, Verdict::OffTrack), attempt(3, Verdict::Fault)];
    let part = Part { first_time: Some(9.5), speed: 51.0, offset: -1.25, gear: 4, attempts };
    Report { state: State::Running, reason: Some(String::from("It runs.")), parts: vec![part] }
}

#[test]
fn a_report_is_read_as_it_was_written() {
    assert!(Report::read(&report().text()).unwrap() == report());
    let mut open = report();
    open.parts[0].first_time = None;
    assert!(Report::read(&open.text()).unwrap() == open);
    for state in State::ALL {
        let short = Report::new(state, None);
        assert!(Report::read(&short.text()).unwrap() == short);
    }
    for (at, verdict) in Verdict::ALL.iter().enumerate() {
        assert!(*verdict as usize == at);
    }
    // Only the last ones, and all of them fit.
    let mut long = report();
    let one = long.parts[0].attempts[1];
    long.parts[0].attempts = (1..=500).map(|number| Attempt { number, ..one }).collect();
    long.parts = vec![long.parts[0].clone(); MOST_EXERCISES];
    let text = long.text();
    let read = Report::read(&text).unwrap();
    assert!(read.parts[19].attempts.len() == MOST_ATTEMPTS && read.parts[19].attempts[0].number == 301);
    assert!(text.len() < REPORT.most_bytes);
}

fn now() -> Now {
    Now {
        time: 1_798_460_000,
        program: String::from("Trailbrake 1.2"),
        track: String::from("falkenbruch"),
        car: String::from("roadster"),
        weather: Weather::Damp,
        is_agent_on: true,
        running: Some((String::from("2026-12-28-141502z-4711"), 1)),
    }
}

#[test]
fn what_the_game_does_is_read_as_it_was_written() {
    assert!(Now::read(&now().text()) == now());
    let idle = Now { running: None, is_agent_on: false, ..now() };
    assert!(Now::read(&idle.text()) == idle);
    // As a game writes it that has no weather yet.
    let older: Vec<String> = now().text().lines().filter(|line| !line.starts_with("weather")).map(String::from).collect();
    assert!(Now::read(&older.join("\n")) == Now { weather: Weather::Dry, ..now() });
    assert!(!Now::read("nonsense").is_agent_on && Now::read("").time == 0);
}
