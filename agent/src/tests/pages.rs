//! What the agent wants to show, and the page that comes of it.

use coach::page::{Block, Chart, Page, Tone};

use super::*;

const PAGE: &str = "2026-12-28-141502z-4711";
/// As the game writes it.
const DRY: &str = "[attempt]\nweather = dry\n";

/// The attempts are slower from 200 m to 300 m, so they lose time there: 100 m at 50 m/s take 2 s, at 40 m/s 2.5 s, and at 45 m/s 2.22 s.
fn with_attempts(name: &str) -> Player {
    let player = Player::new(name);
    player.plays(5, true);
    let first = |number: u32| First { number, time: Some(9.5), speed: 50.0, offset: 1.0, gear: 4 };
    let attempt = |number: u32, first: u32, verdict: Verdict| Attempt { number, first, verdict, meets_goal: false, time: 9.84, braking: None, lowest_speed: 40.0, last_speed: 50.0 };
    let part = Part { firsts: vec![first(1), first(2)], attempts: vec![attempt(1, 1, Verdict::Done), attempt(2, 2, Verdict::OffTrack)], ..Part::new() };
    let write = |name: &str, bytes: Vec<u8>| fs::write(format!("{}/practice/{name}", player.folder), bytes).unwrap();
    write("a.exercise", ordered(WISH).unwrap().text().into_bytes());
    write("a.result", Report { state: State::Running, reason: None, review: None, parts: vec![part] }.text().into_bytes());
    for (name, from, loss) in [("s1", 100.0, 0.0), ("s2", 110.0, 0.0), ("1", 100.0, 10.0), ("2", 110.0, 5.0)] {
        let path = path_on(ROUND, from, 300.0, |place| if (200.0..300.0).contains(&place) { 50.0 - loss } else { 50.0 });
        write(&format!("a-{name}.attempt"), trace::file::write(DRY, &path).unwrap());
    }
    player
}

/// A lap of a track that is so long, at 50 m/s less `loss`.
fn lap_of(round: f64, loss: f64) -> Path {
    let mut recorder = Recorder::new();
    let ticks = (round / (50.0 - loss) * 1000.0) as u64;
    for time in (0..ticks).step_by(20).chain([ticks]) {
        let mut sample = Sample { time, ..Sample::NOTHING };
        sample.snapshot.tick = time;
        sample.snapshot.body.velocity = vec3(50.0 - loss, 0.0, 0.0);
        sample.snapshot.place = Some(TrackPoint { distance: (time as f64 * 0.001 * (50.0 - loss)).min(round - 0.01), offset: 0.0 });
        recorder.push(&sample, time == 0);
    }
    recorder.path().unwrap()
}

fn block(block: &str) -> String {
    format!(r#"{{"title":"One thought","blocks":[{block}]}}"#)
}

/// The page that the game gets.
fn made(player: &mut Player, wish: &str) -> Page {
    told(player, wish).1
}

/// Also what the agent hears.
fn told(player: &mut Player, wish: &str) -> (String, Page) {
    player.answers(PAGE, Report::new(State::Shown, None));
    let said = player.ask("show_page", wish).unwrap_or_else(|error| panic!("{wish}: {error}"));
    assert!(said.contains(PAGE) && said.contains("sees it now"), "{said}");
    let plan = format!("{}/practice/{PAGE}", player.folder);
    let page = Plan::read(&fs::read_to_string(format!("{plan}.exercise")).unwrap()).unwrap().page.unwrap();
    // The next one gets the same name again.
    fs::remove_file(format!("{plan}.exercise")).unwrap();
    fs::remove_file(format!("{plan}.result")).unwrap();
    player.desk = Desk::new(Disk::new(Some(player.folder.clone())), Content::read(&format!("{}/content", player.folder)), || TIME, 4711);
    (said, page)
}

fn chart(player: &mut Player, wish: &str) -> Chart {
    match made(player, &block(wish)).blocks.pop() {
        Some(Block::Chart(chart)) => chart,
        other => panic!("{other:?}"),
    }
}

#[test]
fn curves_come_from_the_drives() {
    let mut player = with_attempts("curves");
    let chart = chart(&mut player, r#"{"kind":"chart","title":"Speed","channels":["speed","gap","throttle"],"drives":[{"attempt":1},{"attempt":0}],"from":150,"to":350,"marks":[{"place":200,"text":"Brake here"}]}"#);
    let names: Vec<(&str, Tone)> = chart.drives.iter().map(|drive| (drive.name.as_str(), drive.tone)).collect();
    assert_eq!(names, [("Attempt 1, 9.840 s", Tone::You), ("The computer, 9.500 s", Tone::Other)]);
    assert_eq!((chart.length, chart.marks[0].place), (200.0, 50.0));
    let titles: Vec<&str> = chart.lanes.iter().map(|lane| lane.title.as_str()).collect();
    assert_eq!(titles, ["Speed, km/h", "Time lost to the computer, s", "Throttle, %"]);
    let speeds = &chart.lanes[0].curves;
    assert!(speeds.len() == 2 && speeds.iter().all(|curve| curve.values.len() == 201 && (curve.from, curve.to) == (0.0, 200.0)));
    assert!((speeds[0].values[100] - 144.0).abs() < 0.2 && speeds[1].values.iter().all(|speed| (*speed - 180.0).abs() < 0.2), "{speeds:?}");
    // Nothing up to 200 m, and all of it at 300 m.
    let gaps = &chart.lanes[1].curves;
    let at = |after: usize, gap: f64| (gaps[0].values[after] - gap).abs() < 0.02;
    assert!(gaps.len() == 1 && gaps[0].drive == 0 && at(45, 0.0) && at(100, 0.25) && at(155, 0.5) && at(200, 0.5), "{gaps:?}");
    assert!(chart.lanes[2].curves[0].values.iter().all(|throttle| *throttle == 100.0));
}

/// A chart may ask for more of the track than one of its drives has, and the agent hears it.
#[test]
fn a_piece_that_a_drive_lacks_is_left_out() {
    let mut player = with_attempts("pieces");
    // 0 is the first drive from the start of attempt 2, at 110 m. It has nothing of the first 10 m.
    let (said, page) = told(&mut player, &block(r#"{"kind":"chart","channels":["speed","gap"],"drives":[{"attempt":2},{"attempt":1},{"attempt":0}],"from":100,"to":410}"#));
    assert!(said.contains("`blocks[0]` shows the track from 100 m to 410 m: Attempt 2 in a only from 110 m to 4") && said.contains(", Attempt 1 in a only from 100 m to "), "{said}");
    let Block::Chart(one) = &page.blocks[0] else { panic!("{page:?}") };
    let reach: Vec<(f64, f64)> = one.lanes[0].curves.iter().map(|curve| (curve.from, curve.to)).collect();
    assert!(reach.iter().zip([(10.0, 310.0), (0.0, 300.0), (10.0, 310.0)]).all(|(is, was)| (is.0 - was.0).abs() < 1.5 && (is.1 - was.1).abs() < 1.5), "{reach:?}");
    assert!(one.drives[0].name == "Attempt 2, off the track" && one.drives.iter().map(|drive| drive.tone).eq([Tone::You, Tone::Quiet, Tone::Other]));
    let gaps = &one.lanes[1].curves;
    assert!(gaps.len() == 2 && gaps[1].drive == 1 && (gaps[1].from - 10.0).abs() < 0.1 && (gaps[1].values.last().unwrap() - 0.5).abs() < 0.02 && (gaps[0].values.last().unwrap() - 0.222).abs() < 0.02, "{gaps:?}");
    // Without places, it is all of the first one.
    let all = chart(&mut player, r#"{"kind":"chart","channels":["offset"],"drives":[{"attempt":1}]}"#);
    assert!((all.length - 300.0).abs() < 1.5 && all.lanes[0].curves[0].values.iter().all(|offset| *offset == 2.0));
    // Most of these charts would be empty.
    for (places, reason) in [
        (r#""from":600,"to":700"#, "Attempt 1 has nothing from 600 m to 700 m. It goes from 100 m to "),
        (r#""from":450"#, "`blocks[0].from` is 450 m, and none of these drives is there. Attempt 1 goes from 100 m to "),
        (r#""to":50"#, "`blocks[0].to` is 50 m, and none of these drives gets there from 100 m."),
        (r#""from":300,"to":200"#, "`blocks[0].to` is 200 m, and none of these drives gets there from 300 m."),
    ] {
        let refused = player.ask("show_page", &block(&format!(r#"{{"kind":"chart","channels":["speed"],"drives":[{{"attempt":1}}],{places}}}"#))).unwrap_err();
        assert!(refused.contains(reason), "{places}: {refused}");
    }
}

/// During a review the agent may have set the next one already, or the game has refused it.
#[test]
fn attempts_are_those_of_the_exercise_that_was_driven_last() {
    let mut player = with_attempts("running");
    let write = |name: &str, text: String| fs::write(format!("{}/practice/{name}", player.folder), text).unwrap();
    let one = block(r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":1}]}"#);
    for (name, state) in [("b", State::Waiting), ("c", State::Refused)] {
        write(&format!("{name}.exercise"), ordered(WISH).unwrap().text());
        write(&format!("{name}.result"), Report::new(state, None).text());
    }
    write("d.exercise", ordered(WISH).unwrap().text());
    assert!(told(&mut player, &one).0.contains("Attempt 1 in a."));
    // An older one runs again.
    for file in ["exercise", "result"] {
        fs::copy(format!("{}/practice/a.{file}", player.folder), format!("{}/practice/e.{file}", player.folder)).unwrap();
    }
    assert!(player.ask("show_page", &one).unwrap_err().contains("no path of attempt 1"));
    let now = Now { time: TIME, program: String::from("Trailbrake"), track: String::from("ring"), car: String::from("roadster"), weather: Weather::Dry, is_mph: false, is_agent_on: true, running: Some((String::from("a"), 1)) };
    fs::write(format!("{}/practice/game.txt", player.folder), now.text()).unwrap();
    assert!(told(&mut player, &one).0.contains("Attempt 1 in a."));
    // Named once or not at all, both are of the same, and so 0 has the start of the attempt beside it.
    for drives in [r#"{"attempt":1,"exercise":"a"},{"attempt":0}"#, r#"{"attempt":1},{"attempt":0,"exercise":"a"}"#, r#"{"attempt":1},{"attempt":0}"#] {
        let both = chart(&mut player, &format!(r#"{{"kind":"chart","channels":["speed"],"drives":[{drives}]}}"#));
        assert!(both.lanes[0].curves[1].from.abs() < 0.1, "{drives}");
    }
}

/// White is always the player.
#[test]
fn the_computer_never_looks_like_the_player() {
    let mut player = with_attempts("tones");
    for (drives, tones) in [
        (r#"{"attempt":0},{"attempt":1}"#, &[Tone::Other, Tone::You][..]),
        (r#"{"attempt":0}"#, &[Tone::Other]),
        (r#"{"attempt":1},{"attempt":0},{"attempt":2}"#, &[Tone::You, Tone::Other, Tone::Quiet]),
        (r#"{"attempt":1},{"attempt":2}"#, &[Tone::You, Tone::Other]),
        (r#"{"attempt":0,"tone":"you"},{"attempt":1}"#, &[Tone::You, Tone::Quiet]),
    ] {
        let chart = chart(&mut player, &format!(r#"{{"kind":"chart","channels":["speed"],"drives":[{drives}]}}"#));
        assert!(chart.drives.iter().map(|drive| drive.tone).eq(tones.iter().copied()), "{drives}: {:?}", chart.drives);
    }
}

/// The start line cuts a lap in two, but not a chart.
#[test]
fn a_lap_goes_on_over_the_start_line() {
    let mut player = with_attempts("line");
    let folder = format!("{}/laps/ring/roadster", player.folder);
    fs::create_dir_all(&folder).unwrap();
    let round = Content::read(&format!("{}/content", player.folder)).track("ring").unwrap().track.info().length;
    for (name, weather, loss) in [("slow", "dry", 10.0), ("quick", "dry", 0.0), ("wet", "rain", 0.0)] {
        fs::write(format!("{folder}/{name}.lap"), trace::file::write(&format!("[lap]\nweather = {weather}\n"), &lap_of(round, loss)).unwrap()).unwrap();
    }
    let attempt = |head: &str| trace::file::write(head, &path_on(round, round - 200.0, 300.0, |_| 40.0)).unwrap();
    let file = format!("{}/practice/a-1.attempt", player.folder);
    fs::write(&file, attempt(DRY)).unwrap();
    let drives = |channels: &str, one: &str, other: &str, places: &str| format!(r#"{{"kind":"chart","channels":{channels},"drives":[{one},{other}]{places}}}"#);
    let (quick, slow, wet) = (r#"{"lap":"quick"}"#, r#"{"lap":"slow"}"#, r#"{"lap":"wet"}"#);
    let is_whole = |chart: &Chart, length: f64| chart.lanes.iter().flat_map(|lane| &lane.curves).all(|curve| curve.from < 0.1 && (curve.to - length).abs() < 0.9);
    // Both ways, 200 m of it are before the line. All of it is at 40 m/s and at 50 m/s.
    let loses_evenly = |lane: &coach::page::Lane, length: f64| {
        let values = &lane.curves[0].values;
        let step = length * (1.0 / 40.0 - 1.0 / 50.0) / (values.len() - 1) as f64;
        values.iter().enumerate().all(|(at, value)| (value - step * at as f64).abs() < 0.03)
    };
    let one = chart(&mut player, &drives(r#"["speed","gap"]"#, r#"{"attempt":1}"#, quick, ""));
    assert!(is_whole(&one, one.length) && (one.length - 300.0).abs() < 1.0 && loses_evenly(&one.lanes[1], one.length), "{one:?}");
    let laps = chart(&mut player, &drives(r#"["speed","gap"]"#, slow, quick, &format!(r#","from":{},"to":200"#, round - 200.0)));
    assert!(is_whole(&laps, 400.0) && loses_evenly(&laps.lanes[1], 400.0), "{laps:?}");
    // Nobody loses time to the weather, also if it isn't known.
    let gap = |player: &mut Player, other: &str| player.ask("show_page", &block(&drives(r#"["gap"]"#, r#"{"attempt":1}"#, other, ""))).unwrap_err();
    assert!(gap(&mut player, wet).contains("in different weather"));
    fs::write(&file, attempt("")).unwrap();
    assert!(gap(&mut player, quick).contains("Nobody knows the weather of Attempt 1"));
    // Two that nobody knows may differ as well.
    fs::write(format!("{}/practice/a-2.attempt", player.folder), attempt("")).unwrap();
    assert!(gap(&mut player, r#"{"attempt":2}"#).contains("Nobody knows the weather"));
}

#[test]
fn laps_are_shown_from_line_to_line_and_in_the_players_unit() {
    let mut player = Player::new("page-laps");
    let now = Now { time: TIME, program: String::from("Trailbrake"), track: String::from("ring"), car: String::from("roadster"), weather: Weather::Dry, is_mph: true, is_agent_on: true, running: None };
    fs::write(format!("{}/practice/game.txt", player.folder), now.text()).unwrap();
    assert!(player.ask("overview", "{}").unwrap().contains("They read speeds in mph"));
    let folder = format!("{}/laps/ring/roadster", player.folder);
    fs::create_dir_all(&folder).unwrap();
    let round = Content::read(&format!("{}/content", player.folder)).track("ring").unwrap().track.info().length;
    for (name, head, loss) in [("slow", "[lap]\n", 10.0), ("quick", "[lap]\nweather = dry\n", 0.0), ("wet", "[lap]\nweather = rain\n", 0.0)] {
        fs::write(format!("{folder}/{name}.lap"), trace::file::write(head, &lap_of(round, loss)).unwrap()).unwrap();
    }
    let lap = |channels: &str, other: &str| block(&format!(r#"{{"kind":"chart","channels":{channels},"drives":[{{"lap":"slow"}},{{"lap":"{other}","tone":"good"}}]}}"#));
    let page = made(&mut player, &lap(r#"["speed","gap"]"#, "quick"));
    let Block::Chart(chart) = &page.blocks[0] else { panic!("{page:?}") };
    assert!((chart.length - round).abs() < 0.1 && chart.lanes[0].title == "Speed, mph" && chart.drives[1].tone == Tone::Good, "{chart:?}");
    let (speeds, lost) = (&chart.lanes[0].curves[1].values, &chart.lanes[1].curves[0].values);
    assert!(speeds.len() == 300 && speeds.iter().all(|speed| (*speed - 111.8).abs() < 0.2), "{speeds:?}");
    // At 40 m/s all the way, in place of 50.
    assert!((lost[299] - round * (1.0 / 40.0 - 1.0 / 50.0)).abs() < 0.1 && lost.windows(2).all(|pair| pair[0] <= pair[1]), "{lost:?}");
    // Rain and dry may stand beside each other, but nobody loses time to the weather.
    made(&mut player, &lap(r#"["speed"]"#, "wet"));
    assert!(player.ask("show_page", &lap(r#"["gap"]"#, "wet")).unwrap_err().contains("different weather"));
}

#[test]
fn all_other_blocks_become_what_the_agent_wrote() {
    let mut player = Player::new("blocks");
    player.plays(5, true);
    let page = made(&mut player, r#"{"title":"Brake later — here’s why","blocks":[
        {"kind":"numbers","items":[{"value":28,"label":"m too early"},{"value":"0.31 s","label":"lost","detail":"by the exit","tone":"bad"}]},
        {"kind":"bars","title":"Lost","items":[{"label":"Kanzel","value":0.25},{"label":"Kehre","value":-0.1,"text":"-0.10 s","tone":"good"}]},
        {"kind":"table","columns":["",2],"rows":[["Kanzel",81.5],["","-"]]},
        {"kind":"text","text":"1. One  hard push.\n\n 2. Let go. \n"}]}"#);
    assert_eq!(page.title, "Brake later - here's why");
    let [Block::Numbers(numbers), Block::Bars { rows, .. }, Block::Table { columns, rows: cells, .. }, Block::Text { text, title }] = &page.blocks[..] else { panic!("{page:?}") };
    assert!(numbers[0].value == "28" && numbers[0].tone == Tone::You && numbers[1].tone == Tone::Bad && numbers[1].detail == "by the exit");
    assert!(rows[0].text == "0.25" && rows[1].value == -0.1 && rows[1].text == "-0.10 s");
    assert!(columns[0].is_empty() && columns[1] == "2" && cells[0][1] == "81.5" && cells[1][0].is_empty() && text == "1. One hard push.\n2. Let go." && title.is_empty());
}

#[test]
fn a_wrong_page_is_refused_with_its_reason() {
    let mut player = with_attempts("wrong-pages");
    for (wrong, reason) in [
        (r#"{"kind":"picture"}"#, "`blocks[0].kind` has to be text, numbers"),
        (r#"{"text":"A"}"#, "`blocks[0].kind` has to be"),
        (r#"{"kind":"text"}"#, "`blocks[0].text` is missing"),
        (r#"{"kind":"text","text":" \n "}"#, "`blocks[0].text` is empty"),
        (r#"{"kind":"text","text":"1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13"}"#, "has 13 lines, and 12 have room"),
        (r#"{"kind":"text","text":"Good 🙂"}"#, "`blocks[0].text` has the sign 🙂"),
        (r##"{"kind":"text","text":"# One"}"##, "signs that a file can't hold"),
        (r#"{"kind":"text","text":"A","items":[]}"#, "There is no `blocks[0].items`"),
        (r#"{"kind":"numbers","items":[]}"#, "has to have 1 to 4 entries, and not 0"),
        (r#"{"kind":"numbers","items":[{"value":"far too long a number","label":"A"}]}"#, "`blocks[0].items[0].value` has 21 characters, and 14 have room"),
        (r#"{"kind":"numbers","items":[{"value":1,"label":"A","tone":"red"}]}"#, "`blocks[0].items[0].tone` has to be one of you, other"),
        (r#"{"kind":"bars","items":[{"label":"A","value":"long"}]}"#, "`blocks[0].items[0].value` has to be a number"),
        (r#"{"kind":"table","columns":["A","B"],"rows":[["1"]]}"#, "`blocks[0].rows[0]` has to be a list with 2 cells"),
        (r#"{"kind":"table","columns":["A long heading of the first column that","Another long heading of the other one"],"rows":[["","It has more words than there is room for"]]}"#, "characters together, and 76 have room"),
        (r#"{"kind":"chart","channels":["sped"],"drives":[{"attempt":1}]}"#, "There is no channel \"sped\". There are gap, speed"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"tone":"you"}]}"#, "`blocks[0].drives[0]` needs either `lap`"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"lap":"../a"}]}"#, "can't be read"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":9}]}"#, "no path of attempt 9"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":1,"exercise":"../settings"}]}"#, "There is no exercise"),
        (r#"{"kind":"chart","channels":["gap"],"drives":[{"attempt":1}]}"#, "needs two drives or more"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":1,"tone":"you"},{"attempt":2,"tone":"you"}]}"#, "nobody could tell them apart"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":1}],"from":200,"to":205}"#, "needs a piece of 10 m or more"),
        (r#"{"kind":"chart","channels":["speed"],"drives":[{"attempt":1}],"from":200,"to":300,"marks":[{"place":350,"text":"A"}]}"#, "`blocks[0].marks[0].place` is 350 m, and this chart goes from 200 m to 300 m"),
    ] {
        let refused = player.ask("show_page", &block(wrong)).unwrap_err();
        assert!(refused.contains(reason), "{wrong}: {refused}");
    }
    assert!(player.ask("show_page", r#"{"title":"A","blocks":[]}"#).unwrap_err().contains("1 to 12 entries"));
    // More curves than fit into a file.
    let one = r#"{"kind":"chart","channels":["speed","offset","gap"],"drives":[{"attempt":1},{"attempt":2},{"attempt":0},{"attempt":1}]}"#;
    let refused = player.ask("show_page", &block(&[one; 12].join(","))).unwrap_err();
    assert!(refused.contains("too much for the game"), "{refused}");
    // None of them got to the game.
    assert!(!fs::exists(format!("{}/practice/{PAGE}.exercise", player.folder)).unwrap());
    // The game says no, or that nobody has looked yet.
    player.answers(PAGE, Report::new(State::Refused, Some(String::from("The player is in a race."))));
    let text = block(r#"{"kind":"text","text":"A"}"#);
    assert!(player.ask("show_page", &text).unwrap_err().contains("in a race"));
    player.answers(&format!("{PAGE}-2"), Report::new(State::Waiting, Some(String::from("It takes one sheet."))));
    let said = player.ask("show_page", &text).unwrap();
    assert!(said.contains("It takes one sheet. `results` with"), "{said}");
}
