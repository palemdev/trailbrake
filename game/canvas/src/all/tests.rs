use super::{cleaned, Align, face, flat, letters, shape_of, shapes, wrapped, Canvas, Letters, Quarter, Sheet, Widths, BAR, DISC, RADAR_CAR, WIDTH};
use tb_types::{Quad, Shape, WHITE};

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
    for sign in &sheet.signs {
        cells.extend(sign.parts);
    }
    for icons in &sheet.icons {
        cells.extend(icons.cells);
    }
    assert!(cells.len() == 18 * 100 + 9 * 13 + 14 + 12 + 6 * 32 + 2 * (3 + 33) + 4 * 2 + 4 * 4);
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
    assert!(cleaned("Gr\u{e9}n \u{8d64}\u{7}") == Some(String::from("Gr?n ??")));
    assert!(cleaned("Möwenkai ÄÖÜäöü") == Some(String::from("Möwenkai ÄÖÜäöü")));
    assert!(cleaned("\u{201c}a\u{201d} \u{2013} it\u{2019}s") == Some(String::from("\"a\" - it's")));
    assert!(cleaned("").is_none() && cleaned(" \n \t").is_none());
    let mut endless = String::new();
    for _ in 0..100_000 {
        endless.push('x');
    }
    assert!(cleaned(&endless).unwrap().len() == 600);
}

/// Each has a drawing of its own, and is as wide as the plain letter where it is one with dots.
#[test]
fn umlauts_are_written() {
    let sheet = Sheet::new();
    let canvas = Canvas::new(&sheet, WHITE, 1000.0, 1000.0);
    let mut codes: Vec<u8> = "?ÄÖÜäöü".chars().map(face::code_of).collect();
    assert!(codes[1..] == [127, 128, 129, 130, 131, face::LAST]);
    codes.dedup();
    assert!(codes.len() == 7);
    assert!(canvas.measure("Möwenkai", 13.0) == canvas.measure("Mowenkai", 13.0));
    assert!(drawn(&sheet, |canvas| canvas.text(10.0, 100.0, Align::Left, 13.0, "Möwenkai", [1.0; 4])).len() == 8);
    assert!(wrapped(&canvas, "Möwe Möwe", 13.0, canvas.measure("Möwe", 13.0) + 0.1, 3) == ["Möwe", "Möwe"]);
}

/// In every size, clear pixels part the dots from each other, and at least a half clear row parts them from the letter.
#[test]
fn the_dots_stay_apart() {
    let (sheet, image) = (Sheet::new(), letters());
    for size in sheet.sizes.iter().filter(|size| size.is_full) {
        for letter in "ÄÖÜäöü".chars() {
            let cell = size.cell(face::code_of(letter)).unwrap();
            let alpha = |x: u32, y: u32| image.rgba[((cell.y + y) as usize * WIDTH as usize + (cell.x + x) as usize) * 4 + 3];
            let row: Vec<bool> = (0..cell.width).map(|x| alpha(x, 0) > 127).collect();
            let begins = (0..row.len()).filter(|&x| row[x] && (x == 0 || !row[x - 1])).count();
            assert!(begins == 2, "{letter} {} {begins}", size.measures.capital);
            let is_clear = |y: u32| (0..cell.width).all(|x| alpha(x, y) <= 128);
            assert!((1..cell.height / 2).any(is_clear), "{letter} {}", size.measures.capital);
        }
    }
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
            let quads = drawn(&sheet, |canvas| canvas.car(500.0, 500.0, length, turn, [1.0; 4]));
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
        assert!(drawn(&sheet, |canvas| canvas.car(500.0, 500.0, 45.0, turn, [1.0; 4])).len() == 1);
    }
}

/// Which points of a grid are in a shape. The grid has `size` columns and rows, and `point` says where one is.
fn filled(shape: &Shape, size: (usize, usize), point: impl Fn(usize, usize) -> (f64, f64)) -> Vec<bool> {
    let mut filled = vec![false; size.0 * size.1];
    for triangle in shape.indices.chunks(3) {
        let corner = |i: usize| {
            let [x, y, z] = shape.vertices[triangle[i] as usize].position;
            assert!(z == 0.0);
            (x as f64, y as f64)
        };
        let (a, b, c) = (corner(0), corner(1), corner(2));
        for row in 0..size.1 {
            let (_, y) = point(0, row);
            if y < a.1.min(b.1).min(c.1) || y > a.1.max(b.1).max(c.1) {
                continue;
            }
            for column in 0..size.0 {
                let p = point(column, row);
                let side = |from: (f64, f64), to: (f64, f64)| (to.0 - from.0) * (p.1 - from.1) - (to.1 - from.1) * (p.0 - from.0);
                if side(a, b) >= 0.0 && side(b, c) >= 0.0 && side(c, a) >= 0.0 {
                    filled[row * size.0 + column] = true;
                }
            }
        }
    }
    filled
}

/// Made for the same pixels, a shape covers what the image shows of its letter, and nothing else.
#[test]
fn each_flat_letter_is_that_of_the_screen() {
    let (sheet, image) = (Sheet::new(), letters());
    let size = &sheet.sizes[9];
    let capital = size.measures.capital;
    assert!(size.is_full && capital == 56.0);
    for code in face::FIRST..=face::LAST {
        let cell = size.cell(code).unwrap();
        let point = |column: usize, row: usize| ((column as f64 + 0.5) / capital, (capital - row as f64 - 0.5) / capital);
        let filled = filled(&flat::letter(code, size.measures), (cell.width as usize, cell.height as usize), point);
        for (i, is_filled) in filled.iter().enumerate() {
            let (x, y) = (cell.x as usize + i % cell.width as usize, cell.y as usize + i / cell.width as usize);
            let alpha = image.rgba[(y * WIDTH as usize + x) * 4 + 3];
            assert!(if *is_filled { alpha > 0 } else { alpha < 255 }, "{} {i} {alpha}", code as char);
        }
    }
}

#[test]
fn each_flat_shape_has_its_number_and_its_width() {
    let (shapes, widths) = (shapes(), Widths::new());
    assert!(shapes.len() == 2 + 100 && shape_of(' ').is_none() && shape_of('é') == shape_of('?'));
    let extent = |shape: usize| {
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for vertex in &shapes[shape].vertices {
            (left, right) = (left.min(vertex.position[0]), right.max(vertex.position[0]));
        }
        (left as f64, right as f64)
    };
    for shape in [BAR, DISC] {
        let (left, right) = extent(shape);
        assert!(left.abs() < 1e-6 && (right - 1.0).abs() < 1e-6);
    }
    for letter in ('!'..='~').chain("ÄÖÜäöü".chars()) {
        let shape = shape_of(letter).unwrap();
        let (places, end) = widths.places(&String::from(letter));
        assert!(places == [(shape, 0.0)]);
        let (left, right) = extent(shape);
        assert!(left > -1e-6 && right < end + 1e-6 && right > 0.6 * end, "{letter} {left} {right} {end}");
    }
    let (places, end) = widths.places("1 1");
    assert!(places.len() == 2 && places[0].1 == 0.0 && (end - places[1].1 - 0.6).abs() < 1e-9);
    assert!(widths.fitting("111", 2.0, 100.0) == 2.0);
    let small = widths.fitting("111", 2.0, 1.0);
    assert!((widths.places("111").1 * small - 1.0).abs() < 1e-9 && widths.fitting("111", 2.0, -1.0) == 0.0);
}

/// The line of the loading screen: it ends where its share says, and the whole of it is as long as the map's.
#[test]
fn a_part_of_the_map_ends_where_it_should() {
    let sheet = Sheet::new();
    let square = [(0.0, 0.0), (0.0, 100.0), (100.0, 100.0), (100.0, 0.0)].map(|(x, y)| math::vec3(x, y, 0.0));
    let map = crate::Map::with_line(&square, 2.0).unwrap();
    let draw = |share: f64| {
        let mut canvas = Canvas::new(&sheet, WHITE, 1000.0, 1000.0);
        let end = map.draw_share(&mut canvas, 100.0, 100.0, 2.0, share, crate::INK);
        (canvas.into_quads().len(), end)
    };
    let is_near = |(x, y): (f64, f64), left: f64, top: f64| (x - left).abs() < 6.0 && (y - top).abs() < 6.0;
    // From the lower left corner upwards, as the outline goes.
    let far = 100.0 + 2.0 * crate::MAP_SIZE;
    assert!(draw(0.0).0 == 0 && is_near(draw(0.0).1, 100.0, far) && draw(f64::NAN).0 == 0);
    assert!(is_near(draw(0.25).1, 100.0, 100.0) && is_near(draw(0.5).1, far, 100.0));
    assert!(draw(0.5).0 == map.line.len() / 2);
    assert!(draw(1.0).0 == map.line.len() && is_near(draw(1.0).1, 100.0, far) && draw(7.0) == draw(1.0));
}

/// A piece that goes over the start is at both ends of the line.
#[test]
fn a_piece_of_the_map_goes_over_the_start() {
    let is_near = |a: f64, b: f64, room: f64| (a - b).abs() <= room;
    let sheet = crate::Sheet::new();
    let square = [(0.0, 0.0), (0.0, 100.0), (100.0, 100.0), (100.0, 0.0)].map(|(x, y)| math::vec3(x, y, 0.0));
    let map = crate::Map::with_line(&square, 2.0).unwrap();
    let draw = |from: f64, length: f64| {
        let mut canvas = crate::Canvas::new(&sheet, tb_types::WHITE, 1000.0, 1000.0);
        map.draw_piece(&mut canvas, 100.0, 100.0, 1.0, (from, length), crate::INK);
        canvas.into_quads()
    };
    let (over, count) = (draw(0.95, 0.1), map.line.len() as f64);
    assert!(is_near(over.len() as f64, 0.1 * count, 1.5) && is_near(draw(0.0, 1.0).len() as f64, count, 0.5));
    let is_at = |x: f64, y: f64| over.iter().any(|quad| (quad.x as f64 - 100.0 - x).abs() < 6.0 && (quad.y as f64 - 100.0 - y).abs() < 6.0);
    // Up on the left at first, and along the bottom at the end.
    assert!(is_at(0.0, 180.0) && is_at(10.0, 190.0) && !is_at(0.0, 100.0));
}
