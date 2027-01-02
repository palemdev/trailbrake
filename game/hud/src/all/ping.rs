//! How long a packet takes to the server and back. Its usual place is above the map, beside the frame rate.

use super::gauges::{INK, LABEL, PANEL, QUIET, RATE_HEIGHT};
use canvas::{fixed, Align, Canvas, Grid};

/// Of its panel. It leaves the widest frame rate its room above the map.
pub(super) const WIDTH: f64 = 116.0;
pub(super) const HEIGHT: f64 = RATE_HEIGHT;
const PAD: f64 = 8.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, ping: u32, grid: Grid) {
    let scale = grid.scale;
    canvas.panel(grid.area(0.0, 0.0, WIDTH, HEIGHT), scale * 6.0, PANEL);
    let (capital, middle) = (scale * LABEL, grid.y + 0.5 * scale * HEIGHT);
    let (left, right) = (grid.across(PAD), grid.across(WIDTH - PAD));
    canvas.text_across(left, middle, Align::Left, capital, "Ping", QUIET);
    canvas.text_across(right, middle, Align::Right, capital, " ms", QUIET);
    let unit = canvas.measure(" ms", capital);
    canvas.text_across(right - unit, middle, Align::Right, capital, &fixed(ping as f64, 0, 9999.0), INK);
}
