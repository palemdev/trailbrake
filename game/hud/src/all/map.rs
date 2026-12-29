//! The track as seen from above, with the cars on it. Its usual place is at the top right.

use super::race_view::Dot;
use super::gauges::{CORNER, DARK, INK, MARGIN, PANEL, QUIET, RATE_HEIGHT};
use canvas::{Canvas, Grid, Map, MAP_SIZE};
use math::Vec3;

const PAD: f64 = 18.0;
/// Down from the top of the window, below the frame rate.
pub(super) const TOP: f64 = MARGIN + RATE_HEIGHT + 8.0;
/// The widest that the panel gets, and where it ends at the lowest.
pub(super) const WIDTH: f64 = MAP_SIZE + 2.0 * PAD;
pub(super) const BOTTOM: f64 = TOP + MAP_SIZE + 2.0 * PAD;

/// Its panel's width and height.
pub(super) fn extent(map: &Map) -> (f64, f64) {
    (map.width + 2.0 * PAD, map.height + 2.0 * PAD)
}

pub(super) fn draw(map: &Map, canvas: &mut Canvas<'_>, car: Vec3, others: &[Dot], panel: Grid) {
    let (width, height) = extent(map);
    let scale = panel.scale;
    canvas.panel(panel.area(0.0, 0.0, width, height), scale * CORNER, PANEL);
    let (left, top) = (panel.x + scale * PAD, panel.y + scale * PAD);
    map.draw(canvas, left, top, scale, QUIET, INK);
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
