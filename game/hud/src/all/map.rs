//! The track as seen from above, with the cars on it. Its usual place is at the top right.

use super::race_view::Dot;
use super::gauges::{AMBER, CORNER, DARK, INK, MARGIN, PANEL, QUIET, RATE_HEIGHT};
use super::practice::Practice;
use canvas::{Align, Canvas, Grid, Map, MAP_SIZE};
use math::Vec3;

const PAD: f64 = 18.0;
/// Down from the top of the window, below the frame rate.
pub(super) const TOP: f64 = MARGIN + RATE_HEIGHT + 8.0;
/// The widest that the panel gets, and where it ends at the lowest.
pub(super) const WIDTH: f64 = MAP_SIZE + 2.0 * PAD;
pub(super) const BOTTOM: f64 = TOP + MAP_SIZE + 2.0 * PAD;

/// Below the panel, one with the names of the corners that are practised.
const BETWEEN: f64 = 8.0;
const ROW: f64 = 24.0;
const NAME: f64 = 14.0;
/// More names than this have no room.
const MOST_NAMES: usize = 4;

fn names_height(practice: &Practice) -> f64 {
    match practice.corners.len().min(MOST_NAMES) {
        0 => 0.0,
        count => ROW * count as f64 + 14.0,
    }
}

/// Where the names end at the lowest, in units of the design.
pub(super) fn names_bottom(practice: &Practice) -> f64 {
    if practice.corners.is_empty() { 0.0 } else { BOTTOM + BETWEEN + names_height(practice) }
}

/// The piece that is practised: its part of the line in another colour, and the names of its corners.
fn draw_piece(map: &Map, canvas: &mut Canvas<'_>, practice: &Practice, panel: Grid) {
    let scale = panel.scale;
    if let Some(piece) = practice.piece {
        map.draw_piece(canvas, panel.x + scale * PAD, panel.y + scale * PAD, scale, piece, AMBER);
    }
    let height = names_height(practice);
    if height <= 0.0 {
        return;
    }
    let below = extent(map).1 + BETWEEN;
    // The driver may have put the map at the bottom.
    let is_above = panel.y + scale * (below + height) > canvas.window().h;
    let top = if is_above { -BETWEEN - height } else { below };
    // The map's usual place is at the right edge, and a narrow one leaves too little room for names.
    let left = if panel.x + scale * WIDTH > canvas.window().w { extent(map).0 - WIDTH } else { 0.0 };
    canvas.panel(panel.area(left, top, WIDTH, height), scale * CORNER, PANEL);
    for (i, name) in practice.corners.iter().take(MOST_NAMES).enumerate() {
        let is_cut = i + 1 == MOST_NAMES && practice.corners.len() > MOST_NAMES;
        let text = if is_cut { format!("and {} more", practice.corners.len() - i) } else { name.clone() };
        let capital = canvas.fitting(&text, scale * NAME, scale * (WIDTH - 2.0 * PAD));
        canvas.text(panel.across(left + PAD), panel.down(top + 7.0 + ROW * i as f64 + 18.0), Align::Left, capital, &text, AMBER);
    }
}

/// Its panel's width and height.
pub(super) fn extent(map: &Map) -> (f64, f64) {
    (map.width + 2.0 * PAD, map.height + 2.0 * PAD)
}

pub(super) fn draw(map: &Map, canvas: &mut Canvas<'_>, car: Vec3, others: &[Dot], practice: Option<&Practice>, panel: Grid) {
    let (width, height) = extent(map);
    let scale = panel.scale;
    canvas.panel(panel.area(0.0, 0.0, width, height), scale * CORNER, PANEL);
    let (left, top) = (panel.x + scale * PAD, panel.y + scale * PAD);
    map.draw(canvas, left, top, scale, QUIET, INK);
    if let Some(practice) = practice {
        draw_piece(map, canvas, practice, panel);
    }
    for other in others {
        if let Some((x, y)) = map.place(other.place, 0.5 * PAD) {
            let (x, y) = (left + scale * x, top + scale * y);
            let [red, green, blue] = other.colour.map(|part| if part >= 0.0 { part.min(1.0) } else { 0.0 });
            canvas.disc(x, y, (scale * 5.5).max(2.0), INK);
            canvas.disc(x, y, (scale * 4.0).max(1.5), [red, green, blue, 1.0]);
        }
    }
    if let Some((x, y)) = map.place(car, 0.5 * PAD) {
        let (x, y) = (left + scale * x, top + scale * y);
        canvas.disc(x, y, (scale * 8.0).max(2.5), DARK);
        canvas.disc(x, y, (scale * 6.0).max(2.0), INK);
    }
}
