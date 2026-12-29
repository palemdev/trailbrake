//! A few lines at the top for the driver, such as what is wrong in the car's file.

use canvas::{wrapped, Align, Area, Canvas, Grid};
use super::gauges::{AMBER, CORNER, INK, MARGIN, PAD, PANEL};
use super::{laps, map};

/// Height of a capital, and from one line to the next.
const TEXT: f64 = 15.0;
const LINE: f64 = 26.0;
pub(super) const LINES: usize = 3;
/// Without other cars. The longest text of an agent needs so many in the narrowest place.
pub(super) const MOST_LINES: usize = 10;
/// Below what is above it.
const GAP: f64 = 8.0;
/// The widest and the narrowest place for text.
const WIDEST: f64 = 760.0;
const NARROWEST: f64 = 440.0;
/// Between the panel's left edge and the text, with the mark in it.
const INDENT: f64 = 28.0;

/// Between the laps and the map, or below them in a narrow window.
fn beside() -> f64 {
    laps::WIDTH.max(map::WIDTH) + 2.0 * MARGIN
}

fn room_at_top(width: f64) -> f64 {
    width - 2.0 * beside() - INDENT - PAD
}

/// Of a window with room for it at the top, in units of the design.
pub(super) fn least_width() -> f64 {
    2.0 * beside() + INDENT + PAD + NARROWEST
}

/// Whether there is room for it at the top of a window of this width, in units of the design.
pub(super) fn is_at_top(width: f64) -> bool {
    // Widths that should be equal may differ a little.
    width >= least_width() - 1e-6
}

/// How wide the text can be, and where it begins from the top, in a window of this width. `above` and `at_the_sides` are as
/// for `draw`.
pub(super) fn room(width: f64, above: f64, at_the_sides: f64) -> (f64, f64) {
    if is_at_top(width) {
        (room_at_top(width), above.max(0.0) + if above > 0.0 { GAP } else { MARGIN })
    } else {
        (width - 2.0 * MARGIN - INDENT - PAD, laps::BOTTOM.max(map::BOTTOM).max(at_the_sides) + MARGIN)
    }
}

/// `above` is how far down the top of the window is taken in the middle, and `at_the_sides` there, in units of the design. Gives the place in the window below the
/// notice, in pixels from the top.
pub(super) fn draw(canvas: &mut Canvas<'_>, text: &str, most_lines: usize, above: f64, at_the_sides: f64, scale: f64) -> f64 {
    let window = canvas.window();
    if !(scale > 0.0) {
        return 0.0;
    }
    let (room, top) = room(window.w / scale, above, at_the_sides);
    let capital = scale * TEXT;
    let lines = wrapped(canvas, text, capital, scale * room.min(WIDEST), most_lines);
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
