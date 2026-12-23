//! A few lines at the top for the driver, such as what is wrong in the car's file.

use super::canvas::{Align, Area, Canvas, Grid};
use super::gauges::{AMBER, CORNER, INK, MARGIN, PAD, PANEL};
use super::{laps, map};

/// Height of a capital, and from one line to the next.
const TEXT: f64 = 15.0;
const LINE: f64 = 26.0;
const LINES: usize = 3;
/// More characters than this don't fit into the lines anyway.
const LONGEST: usize = 600;
/// The widest and the narrowest place for text.
const WIDEST: f64 = 760.0;
const NARROWEST: f64 = 440.0;
/// Between the panel's left edge and the text, with the mark in it.
const INDENT: f64 = 28.0;

/// `text` in characters that the typeface has, or `None` if nothing is to be seen. Each that it lacks becomes a question
/// mark, but the marks that come from good typography become plain ones. Line breaks stay.
pub(super) fn cleaned(text: &str) -> Option<String> {
    let mut clean = String::new();
    let mut count = 0;
    let mut is_blank = true;
    for letter in text.trim().chars() {
        if count == LONGEST {
            break;
        }
        count += 1;
        let plain = match letter {
            '\n' | '!'..='~' => letter,
            // The end of a line on Windows, whose second half follows.
            '\r' => continue,
            ' ' | '\t' | '\u{a0}' => ' ',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2010}'..='\u{2014}' | '\u{2212}' => '-',
            _ => '?',
        };
        is_blank = is_blank && (plain == ' ' || plain == '\n');
        clean.push(plain);
    }
    if is_blank { None } else { Some(clean) }
}

fn string_of(letters: &[u8]) -> String {
    let mut text = String::new();
    for &letter in letters {
        text.push(letter as char);
    }
    text
}

/// Breaks what `cleaned` gives into at most `most` lines of up to `width` pixels, between words where it can. What is
/// left over is cut, and three dots say so.
pub(super) fn wrapped(canvas: &Canvas<'_>, text: &str, capital: f64, width: f64, most: usize) -> Vec<String> {
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    // Of `line`, in pixels.
    let mut wide = 0.0;
    for &letter in text.as_bytes() {
        if lines.len() > most {
            break;
        }
        if letter == b'\n' {
            if !line.is_empty() {
                lines.push(line);
                line = Vec::new();
                wide = 0.0;
            }
            continue;
        }
        // The space between two words is lost where a line breaks.
        if letter == b' ' && line.is_empty() {
            continue;
        }
        line.push(letter);
        wide += canvas.width_of_letter(letter, capital);
        if line.len() > 1 && wide > width {
            let rest = split(&mut line);
            lines.push(line);
            line = rest;
            wide = canvas.measure(&string_of(&line), capital);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }

    let is_cut = lines.len() > most;
    lines.truncate(most);
    let count = lines.len();
    let mut texts = Vec::new();
    for i in 0..count {
        let mut text = string_of(&lines[i]);
        if is_cut && i + 1 == count {
            text.push_str("...");
            while lines[i].len() > 1 && canvas.measure(&text, capital) > width {
                let _ = lines[i].pop();
                text = string_of(&lines[i]);
                text.push_str("...");
            }
        }
        texts.push(text);
    }
    texts
}

/// Takes the last word off a line that got one letter too long, or only that letter if it is all one word.
fn split(line: &mut Vec<u8>) -> Vec<u8> {
    let mut at = line.len() - 1;
    while at > 0 && line[at] != b' ' {
        at -= 1;
    }
    let mut rest = Vec::new();
    let begin = if at > 0 { at + 1 } else { line.len() - 1 };
    for i in begin..line.len() {
        rest.push(line[i]);
    }
    line.truncate(if at > 0 { at } else { begin });
    rest
}

/// Gives the place in the window below it, in pixels from the top.
pub(super) fn draw(canvas: &mut Canvas<'_>, text: &str, scale: f64) -> f64 {
    let window = canvas.window();
    if !(scale > 0.0) {
        return 0.0;
    }
    // Between the laps and the map if there is room, and else below them.
    let beside = laps::WIDTH.max(map::WIDTH) + 2.0 * MARGIN;
    let between = window.w / scale - 2.0 * beside - INDENT - PAD;
    let (room, top) = if between >= NARROWEST {
        (between, MARGIN)
    } else {
        (window.w / scale - 2.0 * MARGIN - INDENT - PAD, laps::BOTTOM.max(map::BOTTOM) + MARGIN)
    };
    let capital = scale * TEXT;
    let lines = wrapped(canvas, text, capital, scale * room.min(WIDEST), LINES);
    let mut widest: f64 = 0.0;
    for line in &lines {
        widest = widest.max(canvas.measure(line, capital));
    }
    let (width, height) = (widest / scale + INDENT + PAD, LINE * lines.len() as f64 + 20.0);
    let grid = Grid { x: 0.5 * (window.w - scale * width), y: scale * top, scale };
    let place = grid.area(0.0, 0.0, width, height);
    canvas.panel(place, scale * CORNER, PANEL);
    let mark = grid.area(12.0, 13.0, 4.0, height - 26.0);
    canvas.fill(Area { w: grid.line(4.0), ..mark }, AMBER);
    for i in 0..lines.len() {
        let middle = grid.y + scale * (10.0 + LINE * (i as f64 + 0.5));
        canvas.text_across(grid.across(INDENT), middle, Align::Left, capital, &lines[i], INK);
    }
    place.y + place.h
}
