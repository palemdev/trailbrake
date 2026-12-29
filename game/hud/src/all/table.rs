//! Who is on the server and how they do. Its usual place is below the clock on the left.

use canvas::{cleaned, Align, Canvas, Grid};
use super::gauges::{AMBER, CORNER, INK, LABEL, PAD, PANEL, QUIET};
use super::laps;

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub title: String,
    /// At the right of the title, such as the time that is left.
    pub note: String,
    /// The first `MOST_ROWS`, from the top down.
    pub rows: Vec<Row>,
    /// Below them, unless it is empty.
    pub foot: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    /// A time or a word.
    pub value: String,
    pub is_own: bool,
    /// Not on the road, or without a time.
    pub is_quiet: bool,
}

const MOST_ROWS: usize = 12;
pub(super) const TOP: f64 = laps::BOTTOM + 8.0;
const TITLE: f64 = 34.0;
const ROW: f64 = 23.0;
const TEXT: f64 = 13.0;
/// The names begin here, after the number of the row.
const NAMES: f64 = PAD + 28.0;
/// The last column at its widest, `9:59.999`.
const VALUES: f64 = 86.0;

/// With all rows and something below them.
pub(super) const FULL_HEIGHT: f64 = TITLE + ROW * (MOST_ROWS + 1) as f64 + 10.0;

/// Of its panel.
pub(super) fn height(table: &Table) -> f64 {
    bottom(table) - TOP
}

/// Where its panel ends at its usual place.
pub(super) fn bottom(table: &Table) -> f64 {
    TOP + TITLE + rows(table) + if table.foot.is_empty() { 0.0 } else { ROW } + 10.0
}

fn rows(table: &Table) -> f64 {
    ROW * table.rows.len().min(MOST_ROWS) as f64
}

pub(super) fn draw(canvas: &mut Canvas<'_>, table: &Table, grid: Grid) {
    let scale = grid.scale;
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, height(table)), scale * CORNER, PANEL);
    let (left, right) = (grid.across(PAD), grid.across(laps::WIDTH - PAD));
    let title = cleaned(&table.title).unwrap_or_default();
    let note = cleaned(&table.note).unwrap_or_default();
    let room = right - left - canvas.measure(&note, scale * LABEL) - scale * PAD;
    // In a window of a few pixels, the letters are too large for both.
    if room > scale * 3.0 * LABEL {
        let capital = canvas.fitting(&title, scale * LABEL, room);
        canvas.text(left, grid.down(24.0), Align::Left, capital, &title, QUIET);
    }
    canvas.text(right, grid.down(24.0), Align::Right, scale * LABEL, &note, QUIET);
    for (i, row) in table.rows.iter().take(MOST_ROWS).enumerate() {
        let baseline = grid.down(TITLE + ROW * i as f64 + 17.0);
        let colour = if row.is_own { AMBER } else if row.is_quiet { QUIET } else { INK };
        canvas.text(left, baseline, Align::Left, scale * TEXT, &format!("{}", i + 1), QUIET);
        let name = cleaned(&row.name).unwrap_or_default();
        let room = scale * (laps::WIDTH - PAD - VALUES - NAMES);
        let capital = canvas.fitting(&name, scale * TEXT, room);
        canvas.text(grid.across(NAMES), baseline, Align::Left, capital, &name, colour);
        let value = cleaned(&row.value).unwrap_or_default();
        let capital = canvas.fitting(&value, scale * TEXT, scale * VALUES);
        canvas.text(right, baseline, Align::Right, capital, &value, colour);
    }
    let foot = cleaned(&table.foot).unwrap_or_default();
    let capital = canvas.fitting(&foot, scale * LABEL, right - left);
    canvas.text(left, grid.down(TITLE + rows(table) + 17.0), Align::Left, capital, &foot, QUIET);
}
