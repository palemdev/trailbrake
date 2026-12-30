//! One bar for each thing.

use canvas::{Align, Canvas, Grid, INK, QUIET, TRACK};

use super::words::{headed, heading, SOFT, TEXT};
use super::Bars;

const ROW: f64 = 31.0;
const THICK: f64 = 16.0;
/// The most that the labels take of the width.
const LABELS: f64 = 0.36;
const GAP: f64 = 16.0;

pub(super) fn height(bars: &Bars) -> f64 {
    headed(&bars.title) + ROW * bars.rows.len() as f64
}

pub(super) fn draw(canvas: &mut Canvas<'_>, grid: &Grid, bars: &Bars, width: f64) {
    let top = heading(canvas, grid, &bars.title, width);
    let scale = grid.scale;
    let widest = |canvas: &Canvas<'_>, texts: &mut dyn Iterator<Item = &String>| texts.map(|text| canvas.measure(text, scale * TEXT) / scale).fold(0.0, f64::max);
    let labels = widest(canvas, &mut bars.rows.iter().map(|bar| &bar.label)).min(LABELS * width);
    let texts = widest(canvas, &mut bars.rows.iter().map(|bar| &bar.text)).min(LABELS * width);
    let number = |value: f64| if value.is_finite() { value } else { 0.0 };
    let least = bars.rows.iter().map(|bar| number(bar.value)).fold(0.0, f64::min);
    let most = bars.rows.iter().map(|bar| number(bar.value)).fold(0.0, f64::max);
    let left = labels + GAP;
    // The values are right of all bars, below each other, where they are easy to compare.
    let room = (width - left - GAP - texts).max(1.0);
    let extent = if most - least > 0.0 { most - least } else { 1.0 };
    let at = |value: f64| left + room * ((value - least) / extent).max(0.0).min(1.0);
    for (i, bar) in bars.rows.iter().enumerate() {
        let y = top + ROW * i as f64;
        let middle = grid.down(y + 0.5 * ROW);
        let capital = canvas.fitting(&bar.label, scale * TEXT, scale * labels);
        canvas.text_across(grid.across(0.0), middle, Align::Left, capital, &bar.label, SOFT);
        canvas.fill(grid.area(left, y + 0.5 * (ROW - THICK), room, THICK), TRACK);
        let (from, to) = (at(number(bar.value).min(0.0)), at(number(bar.value).max(0.0)));
        canvas.fill(grid.area(from, y + 0.5 * (ROW - THICK), to - from, THICK), bar.tone.colour());
        let capital = canvas.fitting(&bar.text, scale * TEXT, scale * texts);
        canvas.text_across(grid.across(width), middle, Align::Right, capital, &bar.text, INK);
    }
    if least < 0.0 {
        let line = grid.line(1.5);
        let place = grid.area(at(0.0), top, 0.0, ROW * bars.rows.len() as f64);
        canvas.fill(canvas::Area { w: line, ..place }, QUIET);
    }
}
