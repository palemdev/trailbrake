//! A flag, where the notices are: a band in its colour, and always a word.

use canvas::{Align, Area, Canvas, Colour, Grid};
use super::gauges::{AMBER, BLUE, CORNER, DARK, INK, PAD, PANEL, RED};
use super::notice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    /// The race is over for the driver.
    Black,
    WrongWay,
    Yellow,
    /// Half of the incident points that are too many.
    Points,
    Blue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
    pub kind: BannerKind,
    /// One short line.
    pub text: String,
}

/// Height of a capital, of the band and of all of it.
const TEXT: f64 = 20.0;
const BAND: f64 = 12.0;
const HEIGHT: f64 = 62.0;
/// It stays that wide, so that it doesn't jump when a number in it changes.
const WIDTH: f64 = 400.0;

fn colour(kind: BannerKind) -> Colour {
    match kind {
        BannerKind::WrongWay => RED,
        BannerKind::Yellow => AMBER,
        BannerKind::Blue => BLUE,
        BannerKind::Points => INK,
        BannerKind::Black => DARK,
    }
}

/// As `notice::draw`.
pub(super) fn draw(canvas: &mut Canvas<'_>, banner: &Banner, above: f64, at_the_sides: f64, scale: f64) -> f64 {
    let window = canvas.window();
    if !(scale > 0.0) {
        return 0.0;
    }
    let (room, top) = notice::room(window.w / scale, above, at_the_sides);
    let text = canvas.measure(&banner.text, TEXT);
    let width = WIDTH.max(text + 2.0 * PAD).min(room);
    let capital = scale * TEXT * math::divide_or(width - 2.0 * PAD, text, 1.0).min(1.0);
    let grid = Grid { x: 0.5 * (window.w - scale * width), y: scale * top, scale };
    let place = grid.area(0.0, 0.0, width, HEIGHT);
    canvas.panel(place, scale * CORNER, PANEL);
    if banner.kind == BannerKind::Black {
        // Or it wouldn't stand out from the panel.
        canvas.fill(grid.area(6.0, 6.0, width - 12.0, BAND + 4.0), INK);
    }
    canvas.fill(Area { h: grid.line(BAND), ..grid.area(8.0, 8.0, width - 16.0, BAND) }, colour(banner.kind));
    canvas.text_across(grid.across(0.5 * width), grid.down(41.0), Align::Centre, capital, &banner.text, INK);
    place.y + place.h
}
