use super::{cleaned, face, letters, wrapped, Canvas, Sheet, WIDTH};
use tb_types::WHITE;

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
    assert!(cells.len() == 18 * 94 + 9 * 13 + 14 + 12 + 6 * 32);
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
