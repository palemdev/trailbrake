use super::*;
use super::page::{shown, Block, Tone};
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
    assert!(exercise.tyres.is_none() && exercise.has_abs.is_none() && exercise.goal.is_none());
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

/// One of each block.
const PAGE: &str = "
[practice]
version = 1
track = falkenbruch
car = gt3

[page]
title = Kanzel: brake later

[block 1]
kind = numbers
value_1 = 28 m
label_1 = too early
tone_1 = bad
value_2 = 0.31 s
label_2 = lost
detail_2 = of 0.33 s
tone_2 = quiet

[block 2]
kind = chart
title = Speed
length = 400
drive_1 = Attempt 12, 9.84 s
tone_1 = you
drive_2 = The computer, 9.53 s
tone_2 = other
lane_1 = Speed, km/h
reach_1_1 = 0, 400
curve_1_1 = 196.5, 88, 180
reach_1_2 = 10, 390
curve_1_2 = 197, 97
corner_1 = Kanzel
from_to_1 = -20, 170
mark_1 = Brake here
place_1 = 88

[block 3]
kind = bars
label_1 = Kanzel
value_1 = -0.31
text_1 = -0.31 s
tone_1 = good

[block 4]
kind = table
columns = 2
rows = 2
column_2 = Time
cell_1_1 = 9
cell_1_2 = 9.91 s
cell_2_1 = 10

[block 5]
kind = text
text_1 = One hard push.
text_2 = Then let go.
";

#[test]
fn a_page_is_read_and_written() {
    let plan = Plan::read(PAGE).unwrap();
    let page = plan.page.as_ref().unwrap();
    assert!(plan.exercises.is_empty() && plan.message.is_none() && page.title == "Kanzel: brake later");
    let [Block::Numbers(numbers), Block::Chart(chart), Block::Bars { rows: bars, .. }, Block::Table { columns, rows, .. }, Block::Text { title, text }] = &page.blocks[..] else { panic!() };
    assert!(numbers[0].detail.is_empty() && numbers[1].detail == "of 0.33 s" && numbers[1].tone == Tone::Quiet);
    assert!(chart.lanes.len() == 1 && chart.lanes[0].curves[1].values == [197.0, 97.0] && chart.lanes[0].curves[1].from == 10.0);
    assert!(chart.spans[0].from == -20.0 && chart.marks[0].place == 88.0 && chart.drives[1].tone == Tone::Other);
    assert!(bars[0].value == -0.31 && columns == &["", "Time"] && rows[1] == ["10", ""] && title.is_empty() && text == "One hard push.\nThen let go.");
    assert!(Plan::read(&plan.text()).unwrap() == plan);
}

#[test]
fn a_wrong_page_is_refused_with_its_block() {
    let (long, longer) = ("x".repeat(61), "y".repeat(601));
    let many: String = (1..=301).map(|i| format!("{i}, ")).collect();
    let changes = [
        ("title = Kanzel: brake later", "", "[page] lacks `title`"),
        ("title = Kanzel: brake later", &format!("title = {long}"), "in [page], `title` has 61 characters, and 60 have room"),
        ("text_1 = One hard push.", &format!("text_1 = {longer}"), "in [block 5], `text_1` has 601 characters"),
        ("text_1 = One hard push.", &format!("text_1 = {}", "y".repeat(590)), "`text_2` makes 603 characters together"),
        ("text_1 = One hard push.\ntext_2 = Then let go.", "", "there is no `text_1`"),
        ("text_2 = Then let go.", "text_3 = Then let go.", "text_3"),
        ("text_1 = One hard push.", "text_1 = One \u{1f600} push.", "which the game's letters lack"),
        ("kind = text", "kind = film", "kind"),
        ("[block 5]", "[block 6]", "block 6"),
        ("tone_2 = quiet", "tone_2 = pink", "tone_2"),
        ("value_2 = 0.31 s", "value_3 = 0.31 s", "value_3"),
        ("length = 400", "length = 0", "in [block 2], `length` has to be from 1"),
        ("curve_1_2 = 197, 97", "curve_1_2 = 197", "needs 2 to 300 numbers, found 1"),
        ("curve_1_2 = 197, 97", &format!("curve_1_2 = {many}1"), "needs 2 to 300 numbers, found 302"),
        ("curve_1_2 = 197, 97", "curve_1_2 = 197, inf", "curve_1_2"),
        ("curve_1_2 = 197, 97", "curve_1_3 = 197, 97", "1_"),
        ("reach_1_2 = 10, 390", "reach_1_2 = 390, 10", "needs where it begins and where it ends"),
        ("lane_1 = Speed, km/h", "", "there is no `lane_1`"),
        ("rows = 2", "rows = 13", "in [block 4], `rows`"),
        ("columns = 2", "columns = 7", "in [block 4], `columns`"),
        ("columns = 2", "columns = 1", "column_2"),
        ("cell_1_1 = 9", &format!("cell_1_1 = {long}{long}"), "characters together"),
        ("track = falkenbruch\ncar = gt3", "track = a\ncar = b\nmessage = Hello", "comes alone"),
    ];
    for (old, new, reason) in changes {
        assert!(PAGE.contains(old), "{old}");
        let error = Plan::read(&PAGE.replacen(old, new, 1)).expect_err(new);
        assert!(error.message.contains(reason), "{new}: {error}");
    }
    assert!(Plan::read("[practice]\nversion = 1\ntrack = a\ncar = b\n[page]\ntitle = a\n").unwrap_err().message.contains("no [block 1]"));
}

#[test]
fn signs_that_the_letters_lack_become_others() {
    assert_eq!(shown("Kanzel → Heimkehr … 12° – “late”").unwrap(), "Kanzel -> Heimkehr ... 12 deg - \"late\"");
    assert_eq!(shown("Köhlerkehre").unwrap(), "Köhlerkehre");
    assert_eq!(shown("a\u{1f600}"), Err('\u{1f600}'));
    // Also in a page of a program that leaves that to the game. What takes more signs has to fit as well.
    let titled = |title: &str| Plan::read(&PAGE.replacen("title = Kanzel: brake later", &format!("title = {title}"), 1)).map(|plan| plan.page.unwrap().title);
    assert_eq!(titled("„Kehre“ → 30° …").unwrap(), "\"Kehre\" -> 30 deg ...");
    assert!(titled(&"…".repeat(21)).unwrap_err().message.contains("has 63 characters, and 60 have room"));
}

#[test]
fn the_last_pages_stay() {
    let page = Plan::read(PAGE).unwrap().page.unwrap();
    let mut shelf = Shelf::default();
    for i in 1..=MOST_PAGES + 2 {
        let gone: Vec<String> = shelf.put(&format!("plan-{i}"), page.clone(), 1).into_iter().map(|kept| kept.plan).collect();
        assert!(if i > MOST_PAGES { gone == [format!("plan-{}", i - MOST_PAGES)] } else { gone.is_empty() });
    }
    let numbers: Vec<u32> = shelf.pages().map(|kept| kept.number).collect();
    assert!(numbers.len() == MOST_PAGES && numbers[0] == MOST_PAGES as u32 + 2 && shelf.page(2).is_none() && shelf.page(3).is_some());
    assert!(shelf.read(5).is_some_and(|kept| kept.plan == "plan-5") && shelf.read(5).is_none() && shelf.read(1).is_none());
}

/// Every text up to each byte, and with each byte changed.
#[test]
fn damaged_files_never_panic() {
    let (plan, page, report, now) = (Plan::read(WHOLE).unwrap().text(), Plan::read(PAGE).unwrap().text(), report().text(), now().text());
    for text in [&plan, &page, &report, &now] {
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

/// Ten starts from all over the range, and never two alike. What has no range stays as it is.
#[test]
fn a_range_gives_ten_starts() {
    let of = |start: &str| Plan::read(&LEAST.replacen("place = 100", start, 1)).unwrap().exercises[0].wishes();
    assert!(of("place = 100") == [(None, None)] && of("place = 100\nspeed = 30") == [(None, Some(30.0))]);
    let both = of("place = 100\nspeed = 30, 40\noffset = -2, 2");
    assert!(both.len() == MOST_STARTS && both[0] == (Some(0.0), Some(35.0)));
    let mut speeds: Vec<f64> = both.iter().map(|wish| wish.1.unwrap()).collect();
    speeds.sort_by(f64::total_cmp);
    assert!(speeds[0] >= 30.0 && speeds[0] < 32.0 && speeds[9] <= 40.0 && speeds[9] > 38.0, "{speeds:?}");
    assert!(speeds.windows(2).all(|two| two[1] - two[0] > 0.3 && two[1] - two[0] < 2.0), "{speeds:?}");
    assert!(both.iter().all(|wish| wish.0.unwrap().abs() <= 2.0));
    let one = of("place = 100\nspeed = 30, 40\noffset = 1");
    assert!(one.iter().all(|wish| wish.0 == Some(1.0)) && one[1].1 != one[2].1);
}

fn report() -> Report {
    let attempt = |number: u32, verdict| Attempt {
        number,
        first: 1 + number / 3,
        verdict,
        meets_goal: number == 1,
        time: 9.875,
        braking: if number == 1 { None } else { Some(41.5) },
        lowest_speed: 21.25,
        last_speed: 33.5,
    };
    let attempts = vec![attempt(1, Verdict::Done), attempt(2, Verdict::OffTrack), attempt(3, Verdict::Fault)];
    let first = First { number: 1, time: Some(9.5), speed: 51.0, offset: -1.25, gear: 4 };
    let firsts = vec![first, First { number: 2, time: None, ..first }];
    let part = Part { reason: None, starts: 2, wished: 10, reached: Some(1), firsts, attempts };
    let refused = Part { reason: Some(String::from("The car gets there at 40 m/s.")), ..Part::new() };
    Report { state: State::Running, reason: Some(String::from("It runs.")), review: Some(Review { count: 2, attempt: 7 }), parts: vec![part, refused, Part::new()] }
}

#[test]
fn a_report_is_read_as_it_was_written() {
    assert!(Report::read(&report().text()).unwrap() == report());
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
    let first = long.parts[0].firsts[0];
    long.parts[0].firsts = (1..=500).map(|number| First { number, ..first }).collect();
    long.parts = vec![long.parts[0].clone(); MOST_EXERCISES];
    let text = long.text();
    let read = Report::read(&text).unwrap();
    assert!(read.parts[19].attempts.len() == MOST_ATTEMPTS && read.parts[19].attempts[0].number == 301);
    assert!(read.parts[19].firsts.len() == MOST_FIRSTS && read.parts[19].firsts[0].number == 471);
    assert!(text.len() < REPORT.most_bytes);
}

fn now() -> Now {
    Now {
        time: 1_798_460_000,
        program: String::from("Trailbrake 1.2"),
        track: String::from("falkenbruch"),
        car: String::from("roadster"),
        weather: Weather::Damp, is_mph: true,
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

/// Of a plan with a goal for the first of three exercises.
fn course(goal: &str) -> Course {
    let other = |n: usize| format!("[exercise {n}]\ntitle = a\n[start {n}]\nplace = 1\n[end {n}]\nplace = 90\n");
    let goal = if goal.is_empty() { String::new() } else { format!("[goal 1]\n{goal}\n") };
    let mut course = Course::new(Plan::read(&format!("{LEAST}{goal}{}{}", other(2), other(3))).unwrap());
    assert!(course.begin(Step::FIRST, start(30.0)) == 1);
    course
}

fn start(speed: f64) -> First {
    First { number: 0, time: Some(5.0), speed, offset: 0.0, gear: 3 }
}

fn attempt(number: u32, time: f64) -> Attempt {
    Attempt { number, first: 0, verdict: Verdict::Done, meets_goal: false, time, braking: Some(40.0), lowest_speed: 20.0, last_speed: 30.0 }
}

#[test]
fn a_goal_says_what_an_attempt_lacks() {
    let whole = Goal { times: 1, time: Some(9.0), lowest_speed: Some(20.0), last_speed: Some(30.0), braking: Some(40.0), then: Then::Stay };
    let good = attempt(1, 9.0);
    assert!(whole.miss(&good).is_none() && whole.miss(&Attempt { braking: None, ..good }).is_none());
    for (bad, miss) in [
        (Attempt { verdict: Verdict::OffTrack, ..good }, Miss::Undone),
        (Attempt { braking: Some(39.0), time: 10.0, ..good }, Miss::Braking),
        (Attempt { braking: Some(0.0), ..good }, Miss::Braking),
        (Attempt { lowest_speed: 19.0, ..good }, Miss::LowestSpeed),
        (Attempt { last_speed: 29.0, ..good }, Miss::LastSpeed),
        (Attempt { time: 9.001, ..good }, Miss::Time),
    ] {
        assert!(whole.miss(&bad) == Some(miss), "{miss:?}");
    }
    // Without any of them, a clean attempt is enough.
    let clean = Goal { time: None, lowest_speed: None, last_speed: None, braking: None, ..whole };
    assert!(clean.miss(&attempt(1, 99.0)).is_none() && clean.miss(&Attempt { verdict: Verdict::Restarted, ..good }) == Some(Miss::Undone));
}

#[test]
fn a_goal_needs_its_attempts_in_a_row() {
    let mut course = course("time = 9\ntimes = 2\nthen = next");
    let mut heard = Vec::new();
    for (number, time) in [(1, 8.0), (2, 9.5), (3, 8.0), (4, 8.0), (5, 8.0), (6, 9.5)] {
        let standing = course.hear(attempt(number, time)).unwrap();
        heard.push((standing.in_a_row, standing.is_reached_now));
    }
    // It is reached once, however it goes on.
    assert!(heard == [(1, false), (0, false), (1, false), (2, true), (3, false), (0, false)] && course.is_reached());
    let part = &course.report().parts[0];
    assert!(part.reached == Some(4) && part.attempts.iter().map(|one| one.meets_goal).eq([true, false, true, true, true, false]));
    assert!(part.attempts.iter().all(|one| one.first == 1));
    let next = course.after_goal().unwrap();
    assert!(next == Step { at: 1, faster: 0.0 } && course.begin(next, start(40.0)) == 2);
    // The next one has no goal, so only the player's button leads on.
    assert!(course.hear(attempt(7, 1.0)).is_none() && course.after_goal().is_none() && course.to_prepare() == Some(Step { at: 2, faster: 0.0 }));
    assert!(course.report().parts[1].attempts[0].first == 2 && course.report().parts[1].attempts[0].number == 7);
}

#[test]
fn faster_and_faster_until_it_cant_be() {
    let mut course = course("then = faster\nby = 2");
    for faster in [2.0, 4.0] {
        assert!(course.hear(attempt(1, 5.0)).unwrap().is_reached_now);
        let next = course.after_goal().unwrap();
        assert!(next == Step { at: 0, faster });
        course.begin(next, start(30.0 + faster));
        assert!(!course.is_reached());
    }
    course.refuse(Step { at: 0, faster: 6.0 }, String::from("no"));
    // It stays as it is, and the player can still go on to the next one.
    assert!(course.after_goal().is_none() && course.to_prepare() == Some(Step { at: 1, faster: 0.0 }));
    assert!(course.report().parts[0].reason.as_deref() == Some("no") && course.report().parts[0].firsts.len() == 3);
    // The player asks for less, and then more is possible again.
    course.begin(Step { at: 0, faster: 3.0 }, start(33.0));
    assert!(course.report().parts[0].reason.is_none() && course.after_goal() == Some(Step { at: 0, faster: 5.0 }));
}

#[test]
fn a_set_leaves_out_what_cant_be_driven() {
    let mut course = course("then = next");
    course.refuse(Step { at: 1, faster: 0.0 }, String::from("no"));
    assert!(course.after_goal() == Some(Step { at: 2, faster: 0.0 }));
    course.begin(Step { at: 2, faster: 0.0 }, start(50.0));
    assert!(course.next().is_none() && course.report().parts.len() == 3);
}

/// With a range the same starts come again and again, and each is told once.
#[test]
fn a_start_keeps_its_number() {
    let mut course = course("");
    assert!(course.begin(Step::FIRST, start(31.0)) == 2 && course.begin(Step::FIRST, start(30.0)) == 1);
    course.hear(attempt(3, 5.0));
    assert!(course.begin(Step::FIRST, start(32.0)) == 3 && course.begin(Step::FIRST, start(31.0)) == 2);
    assert!(course.report().parts[0].firsts.len() == 3 && course.report().parts[0].attempts[0].first == 1);
}

/// Of the Falkenbruchring, whose last corner ends before the line, and one that goes over it.
#[test]
fn a_piece_has_the_corners_that_it_is_about() {
    let corner = |name: &str, from: f64, to: f64| Corner { name: String::from(name), numbers: String::new(), from, to, is_right: true, angle: 90.0, radius: Vec::new() };
    let corners = [corner("First", 100.0, 200.0), corner("Second", 220.0, 300.0), corner("Over", 950.0, 50.0), corner("", 400.0, 450.0)];
    let names = |start: f64, length: f64| corners_within(&corners, start, length, 1000.0).into_iter().map(|one| (one.name, one.from, one.to)).collect::<Vec<(String, f64, f64)>>();
    let one = |name: &str, from: f64, to: f64| (String::from(name), from, to);
    assert!(names(80.0, 230.0) == [one("First", 20.0, 120.0), one("Second", 140.0, 220.0)]);
    // More than half of the second one is in it, and then less.
    assert!(names(80.0, 185.0).len() == 2);
    assert!(names(80.0, 170.0) == [one("First", 20.0, 120.0)]);
    // A short piece in a long corner, and one over the line.
    assert!(names(150.0, 20.0) == [one("First", -50.0, 50.0)]);
    assert!(names(900.0, 310.0) == [one("Over", 50.0, 150.0), one("First", 200.0, 300.0)] && names(990.0, 60.0) == [one("Over", -40.0, 60.0)]);
    assert!(names(320.0, 200.0).is_empty() && corners_within(&corners, 0.0, 100.0, 0.0).is_empty());
}

#[test]
fn reviews_are_counted_and_older_results_have_none() {
    let mut course = Course::new(Plan::read(LEAST).unwrap());
    assert!(course.report().review.is_none());
    course.review(4);
    course.review(9);
    assert!(course.report().review == Some(Review { count: 2, attempt: 9 }));
    let old = Report::new(State::Running, None);
    assert!(!old.text().contains("review") && Report::read(&old.text()).unwrap() == old);
}
