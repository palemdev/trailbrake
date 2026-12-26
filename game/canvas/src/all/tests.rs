use super::{cleaned, face, letters, wrapped, Canvas, Letters, Quarter, Sheet, RADAR_CAR, WIDTH};
use tb_types::{Quad, WHITE};

const LONG: &str = "content/cars/roadster.car, line 143: the front spring has to be between 1000 and 1000000 N/m, and it \
    is 12. The car stays as it was, so go on driving, or mend the file and read it once more. There is more to say about \
    it than there is room for, and so this text ends in three dots at last, wherever that may be in this window.";

#[test]
fn every_drawing_is_in_the_image_and_apart_from_the_others() {
    let image = letters();
    let sheet = Sheet::new();
    assert!(image.width == WIDTH && image.height == sheet.height);
    assert!(image.width <= 8192 && image.height <= 8192);
    assert!(image.rgba.len() == image.width as usize * image.height as usize * 4);
    let alpha = |x: u32, y: u32| image.rgba[(y as usize * WIDTH as usize + x as usize) * 4 + 3];
    let mut cells = Vec::new();
    for size in &sheet.sizes {
        for code in face::FIRST..=face::LAST {
            if let Some(cell) = size.cell(code) {
                cells.push(cell);
            }
            assert!(!size.is_full || size.cell(code).is_some());
        }
    }
    for round in &sheet.discs {
        cells.push(round.cell);
    }
    for dashes in &sheet.dashes {
        for &cell in &dashes.cells {
            cells.push(cell);
        }
    }
    for round in &sheet.dials {
        cells.push(round.cell);
    }
    for radar in &sheet.radars {
        cells.extend([radar.quarter, radar.side, radar.behind]);
        cells.extend(radar.cars.iter().copied());
    }
    assert!(cells.len() == 18 * 94 + 9 * 13 + 14 + 12 + 6 * 32 + 2 * (3 + 33));
    for cell in &cells {
        // A clear frame around each, and something fully covered in it.
        for x in cell.x - 1..cell.x + cell.width + 1 {
            assert!(alpha(x, cell.y - 1) == 0 && alpha(x, cell.y + cell.height) == 0);
        }
        for y in cell.y - 1..cell.y + cell.height + 1 {
            assert!(alpha(cell.x - 1, y) == 0 && alpha(cell.x + cell.width, y) == 0);
        }
        let mut strongest = 0;
        for y in cell.y..cell.y + cell.height {
            for x in cell.x..cell.x + cell.width {
                strongest = strongest.max(alpha(x, y));
            }
        }
        assert!(strongest > 200);
    }
}

#[test]
fn digits_are_equally_wide() {
    let sheet = Sheet::new();
    for size in &sheet.sizes {
        let zero = size.cell(b'0').unwrap().width;
        for code in b'1'..=b'9' {
            assert!(size.cell(code).unwrap().width == zero);
        }
    }
    let canvas = Canvas::new(&sheet, WHITE, 100.0, 100.0);
    assert!(canvas.measure("111", 13.0) == canvas.measure("888", 13.0));
    // Letters differ: an i is narrower than an m.
    assert!(canvas.measure("i", 13.0) < canvas.measure("m", 13.0));
}

#[test]
fn text_becomes_what_can_be_written() {
    assert!(cleaned("Recovered") == Some(String::from("Recovered")));
    assert!(cleaned("  a\tb\r\nc \n") == Some(String::from("a b\nc")));
    // One question mark for each letter, however many bytes it has.
    assert!(cleaned("Gr\u{fc}n \u{8d64}\u{7}") == Some(String::from("Gr?n ??")));
    assert!(cleaned("\u{201c}a\u{201d} \u{2013} it\u{2019}s") == Some(String::from("\"a\" - it's")));
    assert!(cleaned("").is_none() && cleaned(" \n \t").is_none());
    let mut endless = String::new();
    for _ in 0..100_000 {
        endless.push('x');
    }
    assert!(cleaned(&endless).unwrap().len() == 600);
}

#[test]
fn long_text_is_wrapped_and_then_cut() {
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, WHITE, 1000.0, 1000.0);
    // Digits are all equally wide.
    let digit = canvas.measure("0", 13.0);
    let ten = 10.0 * digit + 0.1;
    let wrap = |text: &str, most: usize| wrapped(&canvas, text, 13.0, ten, most);
    assert!(wrap("1234567890", 3) == ["1234567890"]);
    assert!(wrap("12345 67890 12", 3) == ["12345", "67890 12"]);
    assert!(wrap("123456789012345", 3) == ["1234567890", "12345"]);
    assert!(wrap("1\n\n2", 3) == ["1", "2"]);
    let cut = wrap("1234567890 1234567890 1234567890", 2);
    assert!(cut.len() == 2 && cut[0] == "1234567890" && cut[1].ends_with("..."));
    for line in &wrap(LONG, 3) {
        assert!(canvas.measure(line, 13.0) <= ten);
    }
    // No room at all is no reason to go on forever.
    assert!(wrapped(&canvas, LONG, 13.0, 0.0, 3).len() == 3);
}

#[test]
fn text_that_is_made_to_fit_does() {
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, WHITE, 1920.0, 1080.0);
    for capital in [9.0, 12.0, 26.0, 60.0] {
        for width in [40.0, 150.0, 400.0, 5000.0] {
            for text in ["A label that is far too long for its place", "iiiiiiiiiiiiiiiiiiiiiiiiii", "W"] {
                let fitting = canvas.fitting(text, capital, width);
                assert!(fitting <= capital && canvas.measure(text, fitting) <= width + 0.5);
            }
        }
    }
}

/// How much of the pixel whose middle is here is covered by the last of the quads that reaches it, as the graphics card
/// works it out: between the four nearest pixels of the image, and backwards where a quad is mirrored.
fn covered(image: &Letters, quads: &[Quad], x: f64, y: f64) -> f64 {
    let alpha = |x: f64, y: f64| image.rgba[(y as usize * WIDTH as usize + x as usize) * 4 + 3] as f64 / 255.0;
    let mut found = 0.0;
    for quad in quads {
        let (across, down) = ((x - quad.x as f64) / quad.w as f64, (y - quad.y as f64) / quad.h as f64);
        if across >= 0.0 && across < 1.0 && down >= 0.0 && down < 1.0 {
            let (u0, u1, v0, v1) = (quad.u0 as f64, quad.u1 as f64, quad.v0 as f64, quad.v1 as f64);
            let u = (u0 + across * (u1 - u0)) * WIDTH as f64 - 0.5;
            let v = (v0 + down * (v1 - v0)) * image.height as f64 - 0.5;
            let (left, top) = (u.floor(), v.floor());
            let (a, b) = (u - left, v - top);
            let above = (1.0 - a) * alpha(left, top) + a * alpha(left + 1.0, top);
            let below = (1.0 - a) * alpha(left, top + 1.0) + a * alpha(left + 1.0, top + 1.0);
            found = (1.0 - b) * above + b * below;
        }
    }
    found
}

fn drawn(sheet: &Sheet, draw: impl Fn(&mut Canvas<'_>)) -> Vec<Quad> {
    let mut canvas = Canvas::new(sheet, WHITE, 1000.0, 1000.0);
    draw(&mut canvas);
    canvas.into_quads()
}

#[test]
fn the_radar_is_round_and_has_no_seams() {
    let (sheet, image) = (Sheet::new(), letters());
    for radius in [40.0, 103.0, 150.0, 200.0, 300.0, 400.0] {
        let quads = drawn(&sheet, |canvas| canvas.radar(500.0, 500.0, radius, [1.0; 4]));
        assert!(quads.len() == 4);
        for i in 0..200 {
            let angle = 0.0314159 * i as f64;
            let (sin, cos) = (angle.sin(), angle.cos());
            let at = |share: f64| covered(&image, &quads, 500.0 + share * radius * cos, 500.0 + share * radius * sin);
            // Even inside and outside of the ring, also where the quarters meet.
            assert!((at(0.02) - 1.0).abs() < 0.01 && (at(0.5) - 1.0).abs() < 0.01, "{radius} {i}");
            assert!((at(0.65) - 0.65).abs() < 0.01 && (at(0.95) - 0.65).abs() < 0.01, "{radius} {i} {}", at(0.95));
            // The edge is soft over one pixel of the image, which may be stretched.
            assert!(at(1.0 + 3.0 / radius) == 0.0);
        }
    }
}

#[test]
fn each_warning_is_a_quarter_of_the_rim() {
    let (sheet, image) = (Sheet::new(), letters());
    // Where it is, clockwise from the right.
    for (quarter, middle) in [(Quarter::Right, 0.0), (Quarter::Behind, 90.0), (Quarter::Left, 180.0)] {
        for radius in [103.0, 150.0, 260.0, 300.0] {
            let quads = drawn(&sheet, |canvas| canvas.warning(500.0, 500.0, radius, quarter, [1.0; 4]));
            assert!(quads.len() == 1);
            for i in 0..72 {
                let angle = (5.0 * i as f64 + 2.5).to_radians();
                let (sin, cos) = (angle.sin(), angle.cos());
                let at = |share: f64| covered(&image, &quads, 500.0 + share * radius * cos, 500.0 + share * radius * sin);
                let away = ((5.0 * i as f64 + 2.5 - middle + 180.0).rem_euclid(360.0) - 180.0).abs();
                let is_there = away < 45.0;
                let (field, rim) = if is_there { (0.2, 1.0) } else { (0.0, 0.0) };
                assert!((at(0.75) - field).abs() < 0.02, "{quarter:?} {radius} {away} {}", at(0.75));
                assert!((at(0.965) - rim).abs() < 0.02, "{quarter:?} {radius} {away} {}", at(0.965));
                assert!(at(0.5) == 0.0 && at(1.0 + 3.0 / radius) == 0.0);
            }
        }
    }
}

#[test]
fn a_car_on_the_radar_points_where_it_is_turned_to() {
    let (sheet, image) = (Sheet::new(), letters());
    for radius in [103.0, 150.0, 300.0] {
        let (length, width) = (RADAR_CAR.0 * radius, RADAR_CAR.1 * radius);
        for degrees in (-720..720).step_by(7) {
            let turn = (degrees as f64).to_radians();
            let quads = drawn(&sheet, |canvas| canvas.car(500.0, 500.0, radius, turn, [1.0; 4]));
            assert!(quads.len() == 1);
            // Up is ahead, and an angle to the left is positive.
            let (sin, cos) = (turn.sin(), turn.cos());
            let at = |ahead: f64, left: f64| {
                covered(&image, &quads, 500.0 - ahead * sin - left * cos, 500.0 - ahead * cos + left * sin)
            };
            for (ahead, left) in [(0.0, 0.0), (0.42, 0.0), (-0.42, 0.0), (0.0, 0.38), (0.0, -0.38)] {
                assert!(at(ahead * length, left * width) > 0.95, "{radius} {degrees} {ahead} {left}");
            }
            for (ahead, left) in [(0.6, 0.0), (-0.6, 0.0), (0.0, 0.7), (0.0, -0.7), (0.54, 0.54), (-0.54, 0.54)] {
                assert!(at(ahead * length, left * width) < 0.05, "{radius} {degrees} {ahead} {left}");
            }
        }
    }
}

#[test]
fn a_radar_of_no_size_or_number_is_not_drawn() {
    let sheet = Sheet::new();
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let quads = drawn(&sheet, |canvas| {
            canvas.radar(500.0, 500.0, radius, [1.0; 4]);
            canvas.warning(500.0, 500.0, radius, Quarter::Left, [1.0; 4]);
            canvas.car(500.0, 500.0, radius, 0.0, [1.0; 4]);
        });
        assert!(quads.is_empty());
    }
    // A direction that isn't a number is straight on, and one that is enormous is some direction.
    for turn in [f64::NAN, f64::INFINITY, 1e300, -1e300] {
        assert!(drawn(&sheet, |canvas| canvas.car(500.0, 500.0, 150.0, turn, [1.0; 4])).len() == 1);
    }
}
