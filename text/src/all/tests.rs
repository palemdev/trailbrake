use super::{digest, read, Reader, Row, TextError};

const VALID: &str = "\
# A circuit.
[track]
title = Old Harbour   # Words.
surface = gravel
laps = 3
start = 12.5, -3, 0
gears = 3.30, 2.25
grip = -1 : 0.5, 0 : 1, 2e1 : .5

[centreline]
columns = x, y, width
0, 0, 12
10.5, -0.5, 12.5   # The first corner.

20, 1e1, 13
";

#[derive(Clone, Debug, PartialEq)]
struct Example {
    title: String,
    surface: usize,
    laps: f64,
    start_y: f64,
    gears: Vec<f64>,
    grip: f64,
    rows: Vec<Row<3>>,
}

fn take(reader: &mut Reader<'_>) -> Example {
    let rows = reader.rows("centreline", ["x", "y", "width"]);
    for row in &rows {
        if row.values[2] < 1.0 {
            reader.refuse(row.line, String::from("the track is narrower than 1 m"));
        }
    }
    Example {
        title: reader.words("track", "title"),
        surface: reader.choice("track", "surface", &["asphalt", "gravel"]),
        laps: reader.number("track", "laps"),
        start_y: reader.vector("track", "start").y,
        gears: reader.list("track", "gears"),
        grip: reader.table("track", "grip").at(10.0),
        rows,
    }
}

/// `VALID` with the line that starts with `start` replaced, and its number.
fn with(start: &str, content: &str) -> (String, usize) {
    let (mut text, mut at, mut found) = (String::new(), 0, 0);
    for line in VALID.lines() {
        at += 1;
        if found == 0 && line.starts_with(start) {
            found = at;
            text.push_str(content);
        } else {
            text.push_str(line);
        }
        text.push('\n');
    }
    assert!(found > 0);
    (text, found)
}

fn error_of(text: &str) -> TextError {
    read(text, take).unwrap_err()
}

/// With the message in full.
fn fails(start: &str, content: &str, message: &str) -> bool {
    let (text, line) = with(start, content);
    error_of(&text) == TextError { line, message: String::from(message) }
}

fn lacks(start: &str, message: &str) -> bool {
    error_of(&with(start, "").0) == TextError { line: 0, message: String::from(message) }
}

#[test]
fn reads_each_kind_of_value() {
    let example = read(VALID, take).unwrap();
    assert!(example.title == "Old Harbour" && example.surface == 1 && example.laps == 3.0 && example.start_y == -3.0);
    assert!(example.gears == [3.3, 2.25] && example.grip == 0.75);
    assert!(example.rows.len() == 3);
    assert!(example.rows[1] == Row { line: 13, values: [10.5, -0.5, 12.5] });
    assert!(example.rows[2] == Row { line: 15, values: [20.0, 10.0, 13.0] });
}

#[test]
fn layout_does_not_matter() {
    let example = read(VALID, take).unwrap();
    for text in [
        VALID.replace("\n", "\r\n"),
        VALID.replace(" = ", "="),
        VALID.replace(", ", " ,\t"),
        VALID.replace("[", "  [ ").replace("]", "\t]"),
        VALID.replace("\n[", "[").replace("[", "\n["),
    ] {
        let mut other = read(&text, take).unwrap();
        for i in 0..other.rows.len() {
            other.rows[i].line = example.rows[i].line;
        }
        assert!(other == example);
    }
    // The order within a section doesn't matter either.
    let (text, _) = with("laps", "");
    assert!(read(&text.replace("[track]", "[track]\nlaps = 3"), take).is_ok());
}

#[test]
fn an_empty_table_is_fine() {
    let text = "[centreline]\ncolumns = x, y, width\n";
    assert!(read(text, |reader| reader.rows("centreline", ["x", "y", "width"])) == Ok(Vec::new()));
}

#[test]
fn numbers_are_finite() {
    for value in ["abc", "1.2.3", "1 2", "inf", "-inf", "nan", "1e999", "0x10", "½", "1_000", "1,2"] {
        assert!(fails("laps", &format!("laps = {value}"), &format!("`laps` needs a finite number, found `{value}`")));
    }
    assert!(fails("laps", "laps =", "`laps` lacks a number"));
    assert!(fails("start", "start = 1, , 2", "`start` lacks a number"));
    assert!(fails("start", "start = 1, 2", "`start` needs 3 numbers, found 2"));
}

#[test]
fn mistakes_have_their_line() {
    assert!(fails("laps", "laps 3", "expected `name = value` or `[section]`, found `laps 3`"));
    assert!(fails("laps", "lapse = 3", "unknown field `lapse` in [track]"));
    assert!(fails("laps", "= 3", "unknown field `` in [track]"));
    assert!(fails("laps", "title = 3", "`title` in [track] repeats line 3"));
    assert!(fails("laps", "[pit", "`[pit` lacks its closing bracket"));
    assert!(fails("[centreline]", "[center]", "unknown section [center]"));
    assert!(fails("[centreline]", "[track]", "[track] repeats line 2"));
    assert!(fails("# A", "laps = 3", "`laps` comes before the first section"));
    assert!(fails("title", "title = # None", "`title` lacks its words"));
    assert!(fails("surface", "surface = ice", "`surface` has to be one of asphalt, gravel, found `ice`"));
    assert!(fails("grip", "grip = 1", "`grip` needs pairs `x : y`, found `1`"));
    assert!(fails("grip", "grip = 0 : 1, 0 : 2", "the first numbers of `grip` have to increase"));
    assert!(fails("grip", "grip = 0 : 0 : 0", "`grip` needs a finite number, found `0 : 0`"));
}

#[test]
fn rows_fit_their_columns() {
    let expected = "the columns of [centreline] have to be x, y, width, found ";
    for columns in ["x, width, y", "x, y", "x, y, width, bank"] {
        assert!(fails("columns", &format!("columns = {columns}"), &format!("{expected}`{columns}`")));
    }
    assert!(fails("10.5", "10.5, -0.5", "a row of [centreline] has 3 numbers, found 2"));
    assert!(fails("10.5", "10.5, -0.5, 12, 0", "a row of [centreline] has 3 numbers, found 4"));
    assert!(fails("10.5", "10.5, , 12", "`y` lacks a number"));
    assert!(fails("10.5", "10.5, a, 12", "`y` needs a finite number, found `a`"));
    assert!(fails("10.5", "10.5, 1, 0.5", "the track is narrower than 1 m"));
}

#[test]
fn missing_fields_come_last() {
    assert!(lacks("laps", "[track] lacks `laps`"));
    assert!(error_of("") == TextError { line: 0, message: String::from("[centreline] lacks `columns`") });
    // Of two mistakes, the first in the file counts, in whatever order they are asked for.
    let (text, line) = with("laps", "laps = a");
    assert!(error_of(&text.replace("12.5", "b")).line == line);
    let error = error_of("[track]\nlapse = 3\n");
    assert!(error.line == 2 && error.message == "unknown field `lapse` in [track]");
    assert!(format!("{error}") == "line 2: unknown field `lapse` in [track]");
    assert!(format!("{}", error_of("")) == "[centreline] lacks `columns`");
}

#[test]
fn a_section_may_be_left_out() {
    let sum = |reader: &mut Reader<'_>| {
        if reader.has_section("pit") { reader.number("pit", "limit") } else { -1.0 }
    };
    assert!(read("", sum) == Ok(-1.0) && read("[pit]\nlimit = 60", sum) == Ok(60.0));
    assert!(read("[pit]", sum).is_err());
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

/// Whether the text was accepted. The result has to make sense either way.
fn check(text: &str) -> bool {
    match read(text, take) {
        Ok(example) => {
            assert!(!example.title.is_empty() && example.laps.is_finite() && !example.gears.is_empty());
            true
        }
        Err(error) => {
            assert!(error.line <= text.lines().count() && !error.message.is_empty());
            false
        }
    }
}

#[test]
fn survives_any_bytes() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..3000 {
        let mut bytes = Vec::new();
        for _ in 0..random.below(300) {
            bytes.push(random.below(256) as u8);
        }
        assert!(!check(&String::from_utf8_lossy(&bytes)));
    }
}

/// Pieces of files, which come much further than random bytes.
#[test]
fn survives_any_pieces() {
    const PIECES: [&str; 24] = [
        "[track]", "[centreline]", "[", "]", "\n", "\n", "\n", "=", "=", ",", ":", "#", "title", "laps", "start",
        "columns", "x, y, width", "grip", "1", "-2.5", "1e999", " ", "é", "\0",
    ];
    let mut random = Random(0xD1B5_4A32_D192_ED03);
    for _ in 0..20_000 {
        let mut text = String::new();
        for _ in 0..random.below(60) {
            text.push_str(PIECES[random.below(PIECES.len())]);
        }
        check(&text);
    }
}

#[test]
fn survives_mutations() {
    const ODD: &[u8] = b"=[]#,:.-+e09 \n\r\t\0a_\xff\xc3";
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    let mut accepted = 0;
    for _ in 0..20_000 {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(VALID.as_bytes());
        for _ in 0..1 + random.below(3) {
            if bytes.is_empty() {
                break;
            }
            let at = random.below(bytes.len());
            match random.below(4) {
                0 => bytes[at] = ODD[random.below(ODD.len())],
                1 => bytes.insert(at, ODD[random.below(ODD.len())]),
                2 => {
                    bytes.remove(at);
                }
                _ => {
                    let other = random.below(bytes.len());
                    bytes.swap(at, other);
                }
            }
        }
        if check(&String::from_utf8_lossy(&bytes)) {
            accepted += 1;
        }
    }
    // Changes in comments, spaces and digits leave a readable file, and most others don't.
    assert!(accepted > 1000 && accepted < 15_000);
}

/// As long as a track with a point for every metre and more.
#[test]
fn reads_long_tables() {
    let mut text = String::from("[centreline]\ncolumns = x, y, width\n");
    for i in 0..20_000 {
        text.push_str(&format!("{i}, {}, 12\n", 0.5 * i as f64));
    }
    let rows = read(&text, |reader| reader.rows("centreline", ["x", "y", "width"])).unwrap();
    assert!(rows.len() == 20_000 && rows[19_999] == Row { line: 20_002, values: [19_999.0, 9999.5, 12.0] });
}

#[test]
fn a_digest_is_of_what_a_file_says() {
    let track = "[track]\nname = Old Harbour\nstart = -40\n[line]\ncolumns = x, y\n0, 1\n2, 3\n[trees]\ncolumns = x\n5\n";
    let without = [("track", "name"), ("track", "start"), ("trees", "")];
    let wanted = digest(track, &without);
    let is_same = |from: &str, to: &str| {
        assert!(track.contains(from));
        digest(&track.replace(from, to), &without) == wanted
    };
    assert!(is_same("0, 1", "  0,1   # The first one = here."));
    assert!(is_same("\n", "\r\n\n"));
    assert!(is_same("[line]", "# [other]\n[ line ]"));
    assert!(is_same("Old Harbour", "New Harbour") && is_same("-40", "-250") && is_same("\n5\n", "\n5\n6\n"));
    assert!(is_same("start = -40\n", ""));
    assert!(!is_same("0, 1", "0, 2") && !is_same("0, 1\n2, 3", "2, 3\n0, 1"));
    assert!(!is_same("0, 1\n2, 3", "0, 1") && !is_same("[line]", "[lane]"));
    assert!(!is_same("0, 1\n2, 3", "0, 1 2, 3"));
    // The same field of another section counts.
    assert!(!is_same("columns = x, y", "columns = x, y\nstart = 5"));
    assert!(digest(track, &[]) != wanted && digest("", &[]) == digest("# Nothing\n", &[]));
    assert!(digest("[=\n]=[\n=", &[("", "")]) != 0);
}
