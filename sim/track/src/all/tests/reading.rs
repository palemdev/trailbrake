use super::shape::without;
use super::*;

/// The error for the oval after replacing a text that stands in it once.
fn refused(from: &str, to: &str) -> TextError {
    assert!(OVAL.matches(from).count() == 1);
    parse_track(&OVAL.replace(from, to)).unwrap_err()
}

/// In the oval, from 1.
fn line_of(text: &str) -> usize {
    for (i, line) in OVAL.lines().enumerate() {
        if line.starts_with(text) {
            return i + 1;
        }
    }
    0
}

#[test]
fn optional_sections_may_be_missing() {
    let mut text = String::from(OVAL);
    for section in ["trees", "stands", "walls", "ground", "kerbs"] {
        text = without(&text, section);
        parse_track(&text).unwrap();
    }
    for section in ["track", "centreline", "profile"] {
        assert!(parse_track(&without(OVAL, section)).unwrap_err().message.contains(section));
    }
    assert!(parse_track("").is_err());
}

#[test]
fn a_range_may_wrap_or_be_the_whole_lap() {
    let track = parse_track(&OVAL.replace("240, 300, 1, 1.0, 0.06", "950, 20, 1, 1.0, 0.06")).unwrap();
    let kind = |track: &Track, distance: f64, offset: f64| track.ground_at(TrackPoint { distance, offset }).surface.kind;
    for (distance, is_kerb) in [(949.0, false), (951.0, true), (0.0, true), (19.0, true), (21.0, false)] {
        assert!((kind(&track, distance, 6.5) == SurfaceKind::Kerb) == is_kerb);
    }
    // The same at both ends, or from the start to the end, which other programs find a little elsewhere.
    for row in ["300, 300, 1, 2, 3", "0, 954.9, 1, 2, 3", "0, 953.5, 1, 2, 3"] {
        let text = without(OVAL, "kerbs").replace("620, 810, -1, 3, 12", &row.replace("1, 2, 3", "1, 3, 2"));
        let track = parse_track(&text).unwrap();
        for i in 0..96 {
            assert!(kind(&track, i as f64 * 10.0, 7.0) == SurfaceKind::Gravel);
        }
    }
    // Two rows meet at the start line, though the lap is 954.23 m long.
    let rows = "900, 954.2, 1, 3, 2\n0, 60, 1, 3, 2";
    let track = parse_track(&without(OVAL, "kerbs").replace("620, 810, -1, 3, 12", rows)).unwrap();
    for i in 0..40 {
        assert!(kind(&track, 954.18 + 0.002 * i as f64, 7.0) == SurfaceKind::Gravel);
    }
}

#[test]
fn a_table_that_would_take_too_long_is_refused() {
    let row = "620, 810, -1, 3, 12";
    let first = line_of(row);
    let error = refused(row, &[row; 2001].join("\n"));
    // Two rows of the table are above it.
    assert!(error.line == first + 1998 && error.message.contains("2000 rows"));
}

#[test]
fn bad_rows_are_refused_with_their_line() {
    let kerb = line_of("240, 300, 1, 1.0");
    for (to, words) in [
        ("240, 300, 2, 1.0, 0.06, 0, 0", "a side is"),
        ("240, 1300, 1, 1.0, 0.06, 0, 0", "from 0 to the length, 954.2"),
        ("-1, 300, 1, 1.0, 0.06, 0, 0", "from 0 to the length"),
        ("240, 300, 1, 9, 0.06, 0, 0", "a kerb's width"),
        ("240, 300, 1, 1.0, 0.3, 0, 0", "a kerb's height"),
        ("240, 300, 1, 0.25, 0.06, 0, 0", "divided by its width"),
        ("240, 241, 1, 1.0, 0.06, 0, 0", "a kerb's length"),
        ("240, 300, 1, 1.0, 0.06", "has 7 numbers"),
        ("240, nan, 1, 1.0, 0.06, 0, 0", "finite"),
        ("240, 300, 1, 1.0, 0.06, 0.008, 0", "has 0 for both"),
        ("240, 300, 1, 1.0, 0.06, 0, 0.45", "has 0 for both"),
        ("240, 300, 1, 1.0, 0.06, -0.008, 0.45", "a kerb's ribs in m"),
        ("240, 300, 1, 1.0, 0.06, 0.016, 0.6", "from 0 to 0.015"),
        // The valleys would be below the asphalt.
        ("240, 300, 1, 1.0, 0.003, 0.008, 0.45", "from 0 to 0.006"),
        ("240, 300, 1, 1.0, 0.06, 0.008, 0.39", "from 0.4 to 2"),
        ("240, 300, 1, 1.0, 0.06, 0.008, 1e300", "from 0.4 to 2"),
        ("240, 300, 1, 1.0, 0.06, 0.015, 0.44", "divided by their pitch"),
        // 5.79 m are 13 ribs of 0.445 m, and not of 0.4501 m as asked for.
        ("100, 105.79, 1, 1.0, 0.06, 0.015, 0.4501", "divided by their pitch"),
        // The inside of the bend is 2.61 m long here: 7 ribs of 0.37 m, though 0.4 m are allowed.
        ("280, 283, 1, 1.0, 0.06, 0.008, 0.401", "a whole number of them"),
    ] {
        let error = refused("240, 300, 1, 1.0, 0.06, 0, 0", to);
        assert!(error.line == kerb && error.message.contains(words));
    }
    let strip = line_of("620, 810, -1, 3");
    assert!(refused("620, 810, -1, 3, 12", "620, 810, -1, 1, 12").line == strip);
    let error = refused("sector_starts = 320, 640", "sector_starts = 640, 320");
    assert!(error.line == line_of("sector_starts") && error.message.contains("increase"));
    assert!(refused("start = -12", "start = -1200").line == line_of("start"));
    assert!(refused("name = Test oval", "name =").line > 0);
}

#[test]
fn rows_have_to_follow_each_other() {
    // It begins inside the one before it on its side.
    let error = refused("730, 780, 1, 1.0, 0.05", "290, 340, 1, 1.0, 0.05");
    assert!(error.line == line_of("730, 780") && error.message.contains(&format!("line {}", line_of("240, 300"))));
    // Out of order, and round to the first one again.
    assert!(refused("730, 780, 1, 1.0, 0.05", "730, 250, 1, 1.0, 0.05").line == line_of("730, 780"));
    assert!(refused("600, 880, -1, 30, 1.1", "590, 880, -1, 30, 1.1").message.contains("this wall on the right"));
    assert!(refused("660, 6, 6, 0\n", "380, 6, 6, 0\n").line == line_of("660, 6, 6"));
    assert!(refused("660, 6, 6, 0\n", "382, 9, 6, 0\n").message.contains("too fast"));
}

#[test]
fn walls_have_to_stand_beside_the_track() {
    let error = refused("880, 140, -1, 12, 1.1", "880, 140, -1, 5, 1.1");
    assert!(error.line == line_of("880, 140") && error.message.contains("is on the track"));
    // The bend's middle is 50 m to the left.
    let error = refused("400, 620, 1, 12, 0.9", "200, 620, 1, 55, 0.9");
    assert!(error.line == line_of("400, 620") && error.message.contains("too far out"));
}

#[test]
fn a_centreline_has_to_leave_room() {
    // The straights are 11 m apart, and 0.85 of the 5.5 m to the middle is less than the 5 m of asphalt and 0.5 m.
    let error = parse_track(&hairpins(11.0, "")).unwrap_err();
    assert!(error.message.contains("too sharp") || error.message.contains("too close"));
    // A bend whose radius is 50 m, with 45 m of asphalt inside.
    let wide = refused("230, 6, 6, -0.10", "205, 40, 6, -0.02").message;
    assert!(wide.contains("too fast"));
    let kerbs = hairpins(17.0, "[kerbs]\ncolumns = from, to, side, width, height, ribs, pitch\n305, 320, 1, 3, 0.05, 0, 0\n");
    let error = parse_track(&kerbs).unwrap_err();
    assert!(error.message.contains("the bend at") && error.message.contains("8.0 m to the left"));
    // Its points begin in line 7, and the 31st of them is the bend's first.
    assert!(error.line >= 36 && error.line <= 46);

    // The first straight's end moves to the second one, so that they are 9 m apart where they come from other bends.
    let near = hairpins(40.0, "").replace("\n140, 0, 0", "\n140, 31, 0").replace("\n130, 0, 0", "\n130, 22, 0");
    let near = near.replace("\n150, 0, 0", "\n150, 22, 0").replace("\n120, 0, 0", "\n120, 8, 0").replace("\n160, 0, 0", "\n160, 8, 0");
    let error = parse_track(&near).unwrap_err();
    assert!(error.message.contains("comes too close to itself") && error.line >= 18 && error.line <= 24);
}

#[test]
fn a_centreline_may_not_cross_itself() {
    // An eight, whose loops have a radius of about 100 m.
    let mut text = String::from("[track]\nname = Eight\nsector_starts = 200\nstart = 0\n[centreline]\ncolumns = x, y, z\n");
    for i in 0..60 {
        let angle = std::f64::consts::TAU * i as f64 / 60.0;
        text.push_str(&format!("{}, {}, 0\n", 200.0 * angle.sin(), 100.0 * (2.0 * angle).sin()));
    }
    text.push_str("[profile]\ncolumns = distance, left, right, banking\n0, 5, 6, 0\n");
    let error = parse_track(&text).unwrap_err();
    // It crosses at its first and its 31st point, in lines 7 and 37.
    assert!(error.message.contains("crosses itself") && (error.line == 7 || error.line == 37 || error.line == 66));
}

#[test]
fn bad_points_are_refused() {
    let first = line_of("0.000, 0.000");
    let error = refused("\n20.088, 0.000, 0.000", "\n20.088, 0.000, 9.000");
    assert!(error.line == first + 1 && error.message.contains("too steep"));
    assert!(refused("\n20.088, 0.000, 0.000", "\n10.050, 0.000, 0.000").line == first + 1);
    assert!(refused("\n20.088, 0.000, 0.000", "\n1e9, 0.000, 0.000").line == first + 2);
    // The first point again at the end.
    let mut text = without(OVAL, "centreline");
    text.push_str("[centreline]\ncolumns = x, y, z\n0, 0, 0\n100, 0, 0\n100, 100, 0\n0, 100, 0\n0, 0, 0\n");
    assert!(parse_track(&text).unwrap_err().message.contains("isn't to be repeated"));
}

/// No text panics: the oval with letters changed, left out and doubled.
#[test]
fn any_text_gives_an_answer() {
    let mut dice = Dice(8);
    let letters = ['0', '9', '-', ',', '.', 'e', '\n', '[', ']', '=', ' ', '#', 'x', '\u{fc}'];
    for _ in 0..400 {
        let mut text = String::new();
        let place = dice.between(0.0, OVAL.len() as f64) as usize;
        let what = dice.between(0.0, 3.0) as usize;
        let mut at = 0;
        for letter in OVAL.chars() {
            if at == place {
                match what {
                    0 => {}
                    1 => text.push(letters[dice.between(0.0, 14.0) as usize]),
                    _ => {
                        text.push(letter);
                        text.push(letters[dice.between(0.0, 14.0) as usize]);
                    }
                }
            } else {
                text.push(letter);
            }
            at += 1;
        }
        if let Err(error) = parse_track(&text) {
            assert!(!error.message.is_empty() && error.line <= 160);
        }
    }
}
