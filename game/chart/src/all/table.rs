//! Rows and columns of short texts.

use canvas::{faded, Align, Canvas, Grid, INK, QUIET};

use super::words::{headed, heading, SMALL, SOFT, TEXT};
use super::Table;

const HEAD: f64 = 30.0;
const ROW: f64 = 30.0;
/// Between two columns.
const GAP: f64 = 22.0;

pub(super) fn height(table: &Table) -> f64 {
    headed(&table.title) + HEAD + ROW * table.rows.len() as f64
}

/// Where each column begins and how wide it is. If all together are too wide, each gets less by the same share.
fn columns(canvas: &Canvas<'_>, table: &Table, width: f64, scale: f64) -> Vec<(f64, f64)> {
    let count = table.columns.len();
    let wide = |at: usize| {
        let head = canvas.measure(&table.columns[at], scale * SMALL);
        let cells = table.rows.iter().filter_map(|row| row.get(at)).map(|cell| canvas.measure(cell, scale * TEXT));
        cells.fold(head, f64::max) / scale
    };
    let wides: Vec<f64> = (0..count).map(wide).collect();
    let gaps = GAP * count.saturating_sub(1) as f64;
    let whole = wides.iter().sum::<f64>().max(1.0);
    let room = (width - gaps).max(1.0);
    // What is left over goes to all of them alike.
    let (share, more) = if whole > room { (room / whole, 0.0) } else { (1.0, (room - whole) / count.max(1) as f64) };
    let mut left = 0.0;
    let mut places = Vec::new();
    for wide in wides {
        let wide = share * wide + more;
        places.push((left, wide));
        left += wide + GAP;
    }
    places
}

pub(super) fn draw(canvas: &mut Canvas<'_>, grid: &Grid, table: &Table, width: f64) {
    let top = heading(canvas, grid, &table.title, width);
    let scale = grid.scale;
    let places = columns(canvas, table, width, scale);
    let line = grid.line(1.0);
    let write = |canvas: &mut Canvas<'_>, at: usize, baseline: f64, capital: f64, text: &str, colour| {
        let (left, wide) = places[at];
        let capital = canvas.fitting(text, scale * capital, scale * wide);
        // The first one says what the row is about, and the others are mostly numbers.
        let (x, align) = if at == 0 { (left, Align::Left) } else { (left + wide, Align::Right) };
        canvas.text(grid.across(x), grid.down(baseline), align, capital, text, colour);
    };
    for (at, column) in table.columns.iter().enumerate() {
        write(canvas, at, top + 17.0, SMALL, column, QUIET);
    }
    canvas.fill(canvas::Area { h: line, ..grid.area(0.0, top + HEAD - 4.0, width, 0.0) }, faded(QUIET, 0.6));
    for (i, row) in table.rows.iter().enumerate() {
        for (at, cell) in row.iter().enumerate().take(places.len()) {
            write(canvas, at, top + HEAD + ROW * i as f64 + 20.0, TEXT, cell, if at == 0 { SOFT } else { INK });
        }
    }
}
