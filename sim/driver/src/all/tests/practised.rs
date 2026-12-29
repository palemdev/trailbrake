//! The file of the practised line.

use super::*;

/// Of the car in m.
const WIDTH: f64 = 1.74;

const ORIGIN: Origin = Origin { track: 0x12, car: 0xfedc_ba98_7654_3210 };

/// A line that is nowhere the same.
fn line(course: &Course) -> PractisedLine {
    let count = course.stations.len();
    PractisedLine {
        offsets: (0..count).map(|i| 5.0 * elementary::sin(i as f64 / 7.0)).collect(),
        grips: (0..count).map(|i| 0.9 + 0.2 * elementary::cos(i as f64 / 3.0)).collect(),
    }
}

fn error_of(text: &str, course: &Course) -> (usize, String) {
    let error = PractisedLine::read(text, &ORIGIN, course, WIDTH).unwrap_err();
    (error.line, error.message)
}

/// The text with another first row, and the line that it is in.
fn with_first_row(text: &str, row: &str) -> (usize, String) {
    let at = text.lines().position(|line| line.starts_with("columns")).unwrap() + 1;
    let mut changed = String::new();
    for (i, line) in text.lines().enumerate() {
        changed.push_str(if i == at { row } else { line });
        changed.push('\n');
    }
    (at + 1, changed)
}

#[test]
fn a_line_reads_back_to_the_last_bit() {
    let course = square();
    let line = line(&course);
    assert!(PractisedLine::read(&line.text(&ORIGIN), &ORIGIN, &course, WIDTH).unwrap() == line);
}

#[test]
fn a_line_gives_back_its_plan() {
    let (course, limits) = (square(), limits());
    let mut plan = Plan::new(&course, &limits, &Style { rounds: 1, ..Style::FAST });
    for i in 0..plan.marks.len() {
        plan.marks[i].grip = 0.9 + 0.001 * (i % 50) as f64;
    }
    plan.pace(&limits);
    let again = PractisedLine::of(&plan).plan(&course, &limits, 1.0);
    assert!(again.marks == plan.marks && again.time == plan.time);
    assert!(PractisedLine::of(&plan).plan(&course, &limits, 0.8).time > plan.time);
}

#[test]
fn a_line_of_another_track_or_car_is_refused() {
    let course = square();
    let text = line(&course).text(&ORIGIN);
    for (name, origin) in [("track", Origin { track: 0x13, ..ORIGIN }), ("car", Origin { car: 0, ..ORIGIN })] {
        let error = PractisedLine::read(&text, &origin, &course, WIDTH).unwrap_err();
        assert!(error.line > 0 && error.message.contains(name) && error.message.contains("practise again"));
    }
}

#[test]
fn a_bad_line_is_refused() {
    let course = square();
    let text = line(&course).text(&ORIGIN);
    // The asphalt ends 6 m from the centreline, and the car's side is 0.87 m from its middle.
    for (row, part) in [
        ("5.2, 1", "asphalt"),
        ("-5.2, 1", "asphalt"),
        ("0, 0.69", "grip"),
        ("0, 1.13", "grip"),
        ("0, -1", "grip"),
        ("NaN, 1", "number"),
        ("0, inf", "number"),
        ("0", "2 numbers"),
        ("0, 1, 2", "2 numbers"),
    ] {
        let (at, changed) = with_first_row(&text, row);
        let (line, message) = error_of(&changed, &course);
        assert!(line == at && message.contains(part), "{row}: {line} {message}");
    }
    let (_, whole) = with_first_row(&text, "5.1, 1.12");
    assert!(PractisedLine::read(&whole, &ORIGIN, &course, WIDTH).is_ok());
    let (_, fewer) = with_first_row(&text, "");
    assert!(error_of(&fewer, &course).1.contains("needs 320 rows, found 319"));
    assert!(error_of(&format!("{text}0, 1\n"), &course).1.contains("found 321"));
    assert!(PractisedLine::read("", &ORIGIN, &course, WIDTH).is_err());
}

/// A wider car leaves the asphalt sooner.
#[test]
fn a_line_has_to_leave_room_for_the_car() {
    let course = square();
    let (_, text) = with_first_row(&line(&course).text(&ORIGIN), "5.1, 1");
    assert!(PractisedLine::read(&text, &ORIGIN, &course, 1.74).is_ok());
    assert!(PractisedLine::read(&text, &ORIGIN, &course, 2.03).unwrap_err().message.contains("asphalt"));
}

#[test]
fn only_what_matters_to_the_line_changes_its_origin() {
    let track = "[track]\nname = A\nstart = -40\n[centreline]\nwidth = 3\n[trees]\nseed = 1\n[water]\ndepth = 1\n";
    let car = "[chassis]\ndrag = 0.4\n[setup]\nwing = 1\n[lively]\nwing = 2\n[power_steering]\nfeel = 0.4\n[rain_tyre]\nfilm = 1\n";
    let own = Origin::of(track, car);
    assert!(own == Origin::of(&track.replace("= A", "= B").replace("-40", "-250").replace("seed = 1", "seed = 2"), car));
    assert!(own == Origin::of(track, &car.replace("wing = 1", "wing = 3").replace("wing = 2", "wing = 4")));
    // Lines are for a dry road.
    assert!(own == Origin::of(&track.replace("depth = 1", "depth = 2"), &car.replace("film = 1", "film = 2")));
    assert!(own.track != Origin::of(&track.replace("width = 3", "width = 4"), car).track);
    assert!(own.car != Origin::of(track, &car.replace("0.4", "0.5")).car);
}

/// Marsaglia's xorshift, so that a failure repeats.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound.max(1) as u64) as usize
    }
}

#[test]
fn survives_mutations() {
    const ODD: [char; 16] = ['=', '[', ']', '#', ',', ':', '.', '-', 'e', '0', '9', ' ', '\n', '\0', 'é', '😀'];
    let course = square();
    let valid: Vec<char> = line(&course).text(&ORIGIN).chars().collect();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..3000 {
        let mut text = valid.clone();
        for _ in 0..1 + random.below(3) {
            if text.is_empty() {
                break;
            }
            let at = random.below(text.len());
            let end = (at + random.below(60)).min(text.len());
            let odd = ODD[random.below(ODD.len())];
            match random.below(20) {
                0 => text.truncate(at),
                1..=6 => text[at] = odd,
                7..=12 => text.insert(at, odd),
                13..=16 => text = [&text[..at], &text[end..]].concat(),
                _ => text = [&text[..end], &text[at..]].concat(),
            }
        }
        let text: String = text.iter().collect();
        match PractisedLine::read(&text, &ORIGIN, &course, WIDTH) {
            // Whatever it takes can be driven.
            Ok(line) => {
                accepted += 1;
                assert!(line.offsets.len() == 320 && line.grips.len() == 320);
                assert!(line.offsets.iter().all(|offset| offset.abs() <= 5.13));
                assert!(line.grips.iter().all(|grip| (0.7..=1.12).contains(grip)));
            }
            Err(error) => {
                refused += 1;
                assert!(error.line <= text.lines().count() && !error.message.is_empty());
            }
        }
    }
    assert!(accepted > 100 && refused > 1000, "{accepted} accepted and {refused} refused");
}
