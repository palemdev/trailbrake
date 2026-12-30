use canvas::{area, Area, Canvas, Sheet};
use tb_types::{Quad, WHITE};

use super::layout::{sized, PAD};
use super::ticks::{step_for, Ticks};
use super::words::{below, wide};
use super::{draw, has_room, sheets, Bar, Bars, Block, Board, Chart, Curve, Lane, Mark, Name, Number, Span, Table, Tone};

const SIZES: [(f64, f64); 8] =
    [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0), (3440.0, 1440.0), (1280.0, 800.0), (1920.0, 1200.0), (1024.0, 768.0)];

fn text(text: &str) -> String {
    String::from(text)
}

/// As much of everything as an agent may send, and numbers that nobody should.
fn chart(lanes: usize) -> Chart {
    let values = |lane: usize, drive: usize| -> Vec<f64> { (0..300).map(|i| if i % 7 == 3 { f64::NAN } else { ((i * (drive + 2)) as f64 * 0.7).sin() * 10f64.powi(lane as i32 * 3) }).collect() };
    let curves = |lane: usize| (0..4).map(|drive| Curve { name: drive, from: 100.0 * drive as f64, to: 900.0, values: values(lane, drive) }).collect();
    Chart {
        title: "W".repeat(60),
        length: 900.0,
        names: (0..4).map(|drive| Name { text: "W".repeat(40), tone: Tone::ALL[drive] }).collect(),
        lanes: (0..lanes).map(|lane| Lane { title: "W".repeat(30), curves: curves(lane) }).collect(),
        spans: (0..12).map(|i| Span { text: "W".repeat(12), from: 80.0 * i as f64 - 50.0, to: 80.0 * i as f64 }).collect(),
        marks: [0.0, 10.0, 450.0, 900.0].iter().map(|place| Mark { text: "W".repeat(24), place: *place }).collect(),
    }
}

fn blocks() -> Vec<Block> {
    let number = Number { value: "W".repeat(12), label: "W".repeat(40), detail: "W".repeat(40), tone: Tone::Bad };
    let bar = |value: f64| Bar { label: "W".repeat(24), value, text: "W".repeat(12), tone: Tone::Good };
    vec![
        Block::Text { title: "W".repeat(60), text: "W".repeat(600) },
        Block::Text { title: String::new(), text: vec!["W".repeat(49); 12].join("\n") },
        Block::Numbers(vec![number; 4]),
        Block::Chart(chart(3)),
        Block::Chart(chart(1)),
        Block::Bars(Bars { title: "W".repeat(60), rows: [-3.0, 0.0, 5.0, f64::NAN, f64::INFINITY, 1e300].iter().cycle().take(12).map(|value| bar(*value)).collect() }),
        Block::Table(Table { title: "W".repeat(60), columns: vec!["W".repeat(16); 6], rows: vec![vec!["W".repeat(16); 6]; 12] }),
        Block::Text { title: text("Short"), text: text("Brake here.") },
    ]
}

fn board(blocks: Vec<Block>) -> Board {
    Board { title: "W".repeat(60), author: text("By your coach."), blocks }
}

fn is_within(quad: &Quad, place: &Area) -> bool {
    let (left, top) = (quad.x as f64, quad.y as f64);
    // A curve's round ends and its thickness reach over the edge of its field, but not out of the board.
    left >= place.x - 1.0 && top >= place.y - 1.0 && left + quad.w as f64 <= place.x + place.w + 1.0 && top + quad.h as f64 <= place.y + place.h + 1.0
}

/// Where the blocks of all sheets are, in pixels. Those of one sheet don't share any place.
fn quads(sheet: &Sheet, board: &Board, size: (f64, f64), place: Area, number: usize) -> Vec<Quad> {
    let mut canvas = Canvas::new(sheet, WHITE, size.0, size.1);
    let is_drawn = draw(&mut canvas, board, place, number);
    let quads = canvas.into_quads();
    // Whoever made the page hears that the player sees it.
    assert!(is_drawn != quads.is_empty());
    quads
}

/// Beside the menu, on its right.
fn beside(size: (f64, f64), page: f64) -> Area {
    let left = (page + 96.0) * size.1 / 1080.0;
    area(left, 0.03 * size.1, size.0 - left - 0.03 * size.1, 0.94 * size.1)
}

#[test]
fn no_block_leaves_its_place() {
    let sheet = Sheet::new();
    for size in SIZES {
        let place = beside(size, 620.0);
        for block in blocks() {
            let alone = board(vec![block]);
            let quads = quads(&sheet, &alone, size, place, 0);
            assert!(quads.len() > 20 && quads.len() < 40_000, "{} quads", quads.len());
            // The first ones are the board itself, which is only as high as what is on it.
            let panel = quads[..7].iter().fold((f64::MAX, f64::MAX, 0.0_f64, 0.0_f64), |(left, top, right, bottom), quad| {
                let (x, y) = (quad.x as f64, quad.y as f64);
                (left.min(x), top.min(y), right.max(x + quad.w as f64), bottom.max(y + quad.h as f64))
            });
            let panel = area(panel.0, panel.1, panel.2 - panel.0, panel.3 - panel.1);
            assert!(panel.h <= place.h + 1.0 && panel.w <= place.w + 1.0, "{size:?}: {panel:?} in {place:?}");
            let out = quads.iter().find(|quad| !is_within(quad, &panel));
            assert!(out.is_none(), "{size:?}: {out:?} is out of {panel:?} with {:?}", alone.blocks);
        }
    }
}

/// Also beside the widest page of the menu, where the board is made for.
#[test]
fn the_sheets_are_the_same_in_every_window() {
    let sheet = Sheet::new();
    let board = board(blocks());
    let count = sheets(&Canvas::new(&sheet, WHITE, 640.0, 480.0), &board);
    assert!(count > 1 && count < board.blocks.len());
    for (size, page) in SIZES.into_iter().zip([860.0, 860.0, 860.0, 860.0, 860.0, 860.0, 860.0, 620.0]) {
        let place = beside(size, page);
        assert!(sheets(&Canvas::new(&sheet, WHITE, size.0, size.1), &board) == count);
        for number in 0..count {
            let quads = quads(&sheet, &board, size, place, number);
            assert!(!quads.is_empty() && quads.iter().all(|quad| is_within(quad, &place)), "{size:?}, sheet {number}");
        }
        assert!(quads(&sheet, &board, size, place, count).is_empty());
    }
}

/// Such as `before the...`, of which nobody would hear.
#[test]
fn no_word_below_a_large_number_is_cut() {
    let sheet = Sheet::new();
    let label = "too early on the brake before the corner";
    for (size, page) in SIZES.into_iter().zip([860.0, 860.0, 860.0, 860.0, 860.0, 860.0, 860.0, 620.0]) {
        let canvas = Canvas::new(&sheet, WHITE, size.0, size.1);
        for count in 1..=4 {
            let number = Number { value: text("+28 m"), label: text(label), detail: text(label), tone: Tone::You };
            let (scale, width, _) = sized(&canvas, &[Block::Numbers(vec![number.clone(); count])], beside(size, page));
            let (first, second) = below(&canvas, &number, wide(count, width - 2.0 * PAD), scale);
            assert!(first.join(" ") == label && second.join(" ") == label, "{size:?}, {count}: {first:?}, {second:?}");
        }
    }
}

/// The page is full, and the window is only just large enough for an empty one.
#[test]
fn a_full_page_may_need_more_room() {
    let sheet = Sheet::new();
    let size = (880.0, 600.0);
    let place = beside(size, 860.0);
    assert!(has_room(&Canvas::new(&sheet, WHITE, size.0, size.1), place));
    let full = board(vec![Block::Text { title: String::new(), text: "Brake later and leave faster. ".repeat(19) }; 5]);
    let count = sheets(&Canvas::new(&sheet, WHITE, size.0, size.1), &full);
    let drawn: Vec<bool> = (0..count).map(|number| !quads(&sheet, &full, size, place, number).is_empty()).collect();
    assert!(!drawn[0], "{drawn:?}");
}

#[test]
fn a_place_that_is_too_small_gets_nothing() {
    let sheet = Sheet::new();
    let board = board(blocks());
    for place in [area(0.0, 0.0, 200.0, 1000.0), area(0.0, 0.0, 1000.0, 100.0), area(0.0, 0.0, -5.0, f64::NAN)] {
        let canvas = Canvas::new(&sheet, WHITE, 1920.0, 1080.0);
        assert!(!has_room(&canvas, place) && quads(&sheet, &board, (1920.0, 1080.0), place, 0).is_empty());
    }
}

#[test]
fn an_empty_board_and_empty_blocks_are_no_trouble() {
    let sheet = Sheet::new();
    let empty = Chart { title: String::new(), length: 0.0, names: Vec::new(), lanes: Vec::new(), spans: Vec::new(), marks: Vec::new() };
    let lane = Lane { title: String::new(), curves: vec![Curve { name: 7, from: f64::NAN, to: 1.0, values: Vec::new() }, Curve { name: 0, from: 0.0, to: 0.0, values: vec![1.0] }] };
    let odd = Chart { length: f64::NAN, names: vec![Name { text: String::new(), tone: Tone::You }], lanes: vec![lane], marks: vec![Mark { text: String::new(), place: f64::NAN }], ..empty.clone() };
    let blocks = vec![
        Block::Text { title: String::new(), text: String::new() },
        Block::Numbers(Vec::new()),
        Block::Chart(empty),
        Block::Chart(odd),
        Block::Bars(Bars { title: String::new(), rows: Vec::new() }),
        Block::Table(Table { title: String::new(), columns: Vec::new(), rows: vec![vec![text("one too many")]] }),
    ];
    for blocks in [Vec::new(), blocks] {
        quads(&sheet, &board(blocks), (1920.0, 1080.0), area(900.0, 0.0, 900.0, 1000.0), 0);
    }
}

#[test]
fn the_lines_behind_a_curve_are_at_even_numbers() {
    let of = |least: f64, most: f64| {
        let ticks = Ticks::around(least, most, 4);
        (0..ticks.count).map(|number| ticks.text(number)).collect::<Vec<String>>().join(" ")
    };
    assert_eq!(of(88.0, 197.0), "50 100 150 200");
    assert_eq!(of(0.0, 100.0), "0 50 100");
    assert_eq!(of(-0.02, 0.33), "-0.1 0.0 0.1 0.2 0.3 0.4");
    assert_eq!(of(3.0, 5.0), "3.0 3.5 4.0 4.5 5.0");
    // One value alone, such as a gear that stays, and what no curve should have.
    assert_eq!(of(4.0, 4.0), "2 3 4 5 6");
    assert_eq!(of(0.0, 0.0), "0.0 0.5 1.0");
    for (least, most) in [(f64::NAN, 1.0), (f64::INFINITY, f64::NEG_INFINITY), (-1e300, 1e300), (0.0, 0.0), (1e-300, 2e-300)] {
        let ticks = Ticks::around(least, most, 4);
        assert!(ticks.count >= 2 && ticks.count < 20 && ticks.share(0.5 * most).is_finite(), "{ticks:?}");
    }
    assert!(step_for(0.03) == 0.05 && step_for(20.0) == 20.0 && step_for(67.0) == 100.0 && step_for(f64::NAN) > 0.0);
}

/// Whoever reads "Off the brake" sees no line go through it.
#[test]
fn no_line_of_a_mark_crosses_the_words_of_another() {
    let sheet = Sheet::new();
    let mut canvas = Canvas::new(&sheet, WHITE, 1920.0, 1080.0);
    let mark = |text: &str, place: f64| Mark { text: String::from(text), place };
    let marks = vec![mark("Brake here", 88.0), mark("Off the brake", 133.0), mark("Full throttle", 166.0)];
    let chart = Chart { length: 400.0, marks, ..chart(1) };
    super::curves::draw(&mut canvas, &canvas::Grid { x: 0.0, y: 0.0, scale: 1.0 }, &chart, 850.0, 600.0);
    let quads = canvas.into_quads();
    let ink = |quad: &&Quad| quad.colour == [canvas::INK[0], canvas::INK[1], canvas::INK[2], 0.55];
    let lines: Vec<&Quad> = quads.iter().filter(ink).collect();
    assert_eq!(lines.len(), 3);
    // The further to the right, the lower its words.
    assert!(lines[0].y < lines[1].y && lines[1].y < lines[2].y);
}
