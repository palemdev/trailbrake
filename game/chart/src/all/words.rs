//! Headings, paragraphs and large numbers.

use canvas::{wrapped, Align, Canvas, Colour, Grid, INK, QUIET};

use super::Number;

/// Of a paragraph, a table and the like.
pub(super) const SOFT: Colour = [0.62, 0.66, 0.70, 1.0];
/// Heights of capitals.
pub(super) const HEADING: f64 = 15.0;
pub(super) const TEXT: f64 = 13.5;
pub(super) const SMALL: f64 = 11.5;
const VALUE: f64 = 32.0;
/// What a heading takes.
pub(super) const HEADED: f64 = 34.0;
const LINE: f64 = 25.0;
/// More than the longest paragraph has, also where the board is narrow.
const MOST_LINES: usize = 28;

const VALUE_LINE: f64 = 44.0;
const LABEL_LINE: f64 = 21.0;
const DETAIL_LINE: f64 = 18.0;
/// More than the longest label below a large number has, also where the board is narrow.
const LABEL_LINES: usize = 8;
/// Between two large numbers.
const BETWEEN: f64 = 24.0;

pub(super) fn headed(title: &str) -> f64 {
    if title.is_empty() { 0.0 } else { HEADED }
}

/// Gives where what follows begins.
pub(super) fn heading(canvas: &mut Canvas<'_>, grid: &Grid, title: &str, width: f64) -> f64 {
    if !title.is_empty() {
        let capital = canvas.fitting(title, grid.scale * HEADING, grid.scale * width);
        canvas.text(grid.across(0.0), grid.down(HEADING + 3.0), Align::Left, capital, title, INK);
    }
    headed(title)
}

fn lines(canvas: &Canvas<'_>, text: &str, width: f64, scale: f64) -> Vec<String> {
    if text.is_empty() { Vec::new() } else { wrapped(canvas, text, scale * TEXT, scale * width, MOST_LINES) }
}

pub(super) fn height(canvas: &Canvas<'_>, title: &str, text: &str, width: f64, scale: f64) -> f64 {
    headed(title) + LINE * lines(canvas, text, width, scale).len() as f64
}

pub(super) fn draw(canvas: &mut Canvas<'_>, grid: &Grid, title: &str, text: &str, width: f64) {
    let top = heading(canvas, grid, title, width);
    for (i, line) in lines(canvas, text, width, grid.scale).iter().enumerate() {
        canvas.text(grid.across(0.0), grid.down(top + LINE * i as f64 + 17.0), Align::Left, grid.scale * TEXT, line, SOFT);
    }
}

/// What each of so many large numbers has.
pub(super) fn wide(count: usize, width: f64) -> f64 {
    (width - BETWEEN * count.saturating_sub(1) as f64) / count.max(1) as f64
}

/// The label and the detail of a number.
pub(super) fn below(canvas: &Canvas<'_>, number: &Number, wide: f64, scale: f64) -> (Vec<String>, Vec<String>) {
    let lines = |text: &str, capital: f64| if text.is_empty() { Vec::new() } else { wrapped(canvas, text, scale * capital, scale * wide, LABEL_LINES) };
    (lines(&number.label, TEXT), lines(&number.detail, SMALL))
}

pub(super) fn height_of_numbers(canvas: &Canvas<'_>, numbers: &[Number], width: f64, scale: f64) -> f64 {
    let wide = wide(numbers.len(), width);
    let high = |number: &Number| {
        let (label, detail) = below(canvas, number, wide, scale);
        LABEL_LINE * label.len() as f64 + DETAIL_LINE * detail.len() as f64
    };
    VALUE_LINE + numbers.iter().map(high).fold(0.0, f64::max)
}

pub(super) fn draw_numbers(canvas: &mut Canvas<'_>, grid: &Grid, numbers: &[Number], width: f64) {
    let wide = wide(numbers.len(), width);
    let scale = grid.scale;
    // All are as large as the longest one can be.
    let capital = numbers.iter().fold(scale * VALUE, |capital, number| canvas.fitting(&number.value, capital, scale * wide));
    for (i, number) in numbers.iter().enumerate() {
        let left = grid.across((wide + BETWEEN) * i as f64);
        canvas.text(left, grid.down(VALUE + 2.0), Align::Left, capital, &number.value, number.tone.colour());
        let (label, detail) = below(canvas, number, wide, scale);
        let mut baseline = VALUE_LINE + 15.0;
        for line in &label {
            canvas.text(left, grid.down(baseline), Align::Left, scale * TEXT, line, INK);
            baseline += LABEL_LINE;
        }
        for line in &detail {
            canvas.text(left, grid.down(baseline), Align::Left, scale * SMALL, line, QUIET);
            baseline += DETAIL_LINE;
        }
    }
}
