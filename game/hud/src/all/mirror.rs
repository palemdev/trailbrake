//! The place and the frame of the rear-view mirror. Its usual place is at the top in the middle. What it shows is part of the picture of the
//! world, below the display.

use super::gauges::{frame, DARK, MARGIN};
use super::laps;
use canvas::{Area, Canvas, Grid};

/// With its frame, in units of the design. In a narrow window it is smaller, with the same shape.
pub(super) const WIDTH: f64 = 520.0;
pub(super) const SHAPE: f64 = 4.0;
const FRAME: f64 = 3.0;
/// Nobody sees much in a smaller one.
const NARROWEST: f64 = 320.0;
/// Between the mirror and what is beside or below it.
pub(super) const GAP: f64 = 8.0;

/// Its width with the frame, between the panel on the left and as much on the right. `width` is the window's.
fn width_in(width: f64) -> Option<f64> {
    let free = width - 2.0 * (MARGIN + laps::WIDTH + GAP);
    if free >= NARROWEST { Some(free.min(WIDTH)) } else { None }
}

/// Where it ends, down from the top of the window, or `None` if there is no room for it. All in units of the design.
pub(super) fn bottom(width: f64) -> Option<f64> {
    width_in(width).map(|width| MARGIN + width / SHAPE)
}

/// The frame's outer edge and its inner one at its usual place, on whole pixels.
pub(super) fn place(window: Area, scale: f64) -> Option<(Area, Area)> {
    if !(scale > 0.0) {
        return None;
    }
    let width = width_in(window.w / scale)?;
    let half = (0.5 * scale * width).round();
    let outer = Area {
        x: (0.5 * window.w).round() - half,
        y: (scale * MARGIN).round(),
        w: 2.0 * half,
        h: (scale * width / SHAPE).round(),
    };
    with_inner(outer, scale)
}

/// The same where the driver has put it.
pub(super) fn place_at(grid: Grid) -> Option<(Area, Area)> {
    with_inner(grid.area(0.0, 0.0, WIDTH, WIDTH / SHAPE), grid.scale)
}

fn with_inner(outer: Area, scale: f64) -> Option<(Area, Area)> {
    let edge = (scale * FRAME).round().max(1.0);
    let inner = Area { x: outer.x + edge, y: outer.y + edge, w: outer.w - 2.0 * edge, h: outer.h - 2.0 * edge };
    if inner.w >= 1.0 && inner.h >= 1.0 { Some((outer, inner)) } else { None }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, outer: Area, inner: Area) {
    frame(canvas, outer, inner.x - outer.x, DARK);
}
