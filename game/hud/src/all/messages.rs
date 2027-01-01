//! What stops the driver: a stalled engine.

use super::gauges::{AMBER, CORNER, INK, PANEL};
use super::race;
use canvas::{cleaned, Align, Canvas, Grid};

const SMALL: f64 = 11.0;

/// As large as the rest of the display, but in a small window larger, as long as it fits below `top`.
fn scale_for(canvas: &Canvas<'_>, scale: f64, top: f64, width: f64, height: f64) -> f64 {
    let window = canvas.window();
    scale.max(0.75).min(window.w / width).min((window.h - top).max(0.0) / height)
}

/// The starter turns the engine while the throttle is pressed, and `throttle` says where that is. `top` is where a notice, the
/// radar or the mirror ends, or 0. The place of the gap to the ghost stays free, also while there is none.
pub(super) fn stalled(canvas: &mut Canvas<'_>, scale: f64, top: f64, throttle: &str) {
    let (width, height) = (480.0, 104.0);
    let window = canvas.window();
    let highest = (0.14 * window.h).max((scale * race::BOTTOM).ceil());
    let scale = scale_for(canvas, scale, top, width + 32.0, 3.0 * height);
    let grid = Grid { x: 0.5 * (window.w - scale * width), y: highest.max(top + 16.0 * scale), scale };
    canvas.panel(grid.area(0.0, 0.0, width, height), scale * CORNER, PANEL);
    let middle = grid.across(0.5 * width);
    canvas.text(middle, grid.down(48.0), Align::Centre, scale * 20.0, "Engine stalled", AMBER);
    let advice = cleaned(&format!("Hold the throttle to start it: {throttle}")).unwrap_or_default();
    // Some keys have long names.
    let room = scale * (width - 32.0);
    let size = scale * SMALL * math::divide_or(room, canvas.measure(&advice, scale * SMALL), 1.0).min(1.0);
    canvas.text(middle, grid.down(80.0), Align::Centre, size, &advice, INK);
}
