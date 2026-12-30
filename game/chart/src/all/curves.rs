//! Curves over the way along the track, in lanes below each other.

use canvas::{faded, Align, Area, Canvas, Grid, INK, QUIET, TRACK};

use super::ticks::{step_for, Ticks};
use super::words::{headed, heading, SMALL, SOFT, TEXT};
use super::{Chart, Curve, Lane, Mark, Name, Span, Tone};

/// Left of the lanes, for the numbers of their lines.
const LEFT: f64 = 54.0;
const LEGEND: f64 = 26.0;
/// Between two names there, and what stands before each.
const NAMES: f64 = 26.0;
const SWATCH: f64 = 30.0;
/// The words of a mark, above the lanes.
const MARK: f64 = 22.0;
const LANE_TITLE: f64 = 24.0;
/// How high the field of a lane is at least, and at most if it is the only one or one of several.
const LEAST_FIELD: f64 = 84.0;
const MOST_FIELD: f64 = 250.0;
const MOST_FIELD_OF_SEVERAL: f64 = 170.0;
const BELOW_LANE: f64 = 10.0;
/// The names of the corners, and the distance.
const SPANS: f64 = 24.0;
const DISTANCE: f64 = 22.0;
/// The player's own curve is thicker than the others, so that it isn't only its colour that tells it apart.
const OWN: f64 = 3.6;
const THIN: f64 = 2.4;
/// So many dashes for a curve are enough, unless it goes up and down all the time.
const MOST_DASHES: usize = 1200;
/// Lines behind a curve.
const STEPS: usize = 4;
const STEPS_ACROSS: f64 = 6.0;

fn field_width(width: f64) -> f64 {
    (width - LEFT).max(1.0)
}

/// Where each name begins, in lines of this width.
fn names(canvas: &Canvas<'_>, names: &[Name], width: f64, scale: f64) -> Vec<(usize, f64)> {
    let (mut line, mut left) = (0, 0.0);
    let mut places = Vec::new();
    for name in names {
        let wide = SWATCH + canvas.measure(&name.text, scale * TEXT) / scale;
        if left > 0.0 && left + wide > width {
            (line, left) = (line + 1, 0.0);
        }
        places.push((line, left));
        left += wide + NAMES;
    }
    places
}

/// Where each mark's words begin and in which line, so that none cover each other. They are right of their place, or left of
/// it if there is no room. A mark's own line begins at its words and goes down through all lines below, so whoever is further
/// right has its words further down.
fn words_of_marks(canvas: &Canvas<'_>, chart: &Chart, width: f64, scale: f64) -> Vec<(usize, f64)> {
    let place = |mark: &Mark| {
        let wide = canvas.measure(&mark.text, scale * TEXT) / scale + 12.0;
        let at = LEFT + across(chart, mark.place) * field_width(width);
        if at + wide > width { ((at - wide).max(0.0), at, at) } else { (at, at + wide, at) }
    };
    let places: Vec<(f64, f64, f64)> = chart.marks.iter().map(place).collect();
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| places[*b].2.total_cmp(&places[*a].2));
    // From the lowest line up, which has the number 0 here.
    let mut taken: Vec<(usize, usize)> = Vec::new();
    for mark in order {
        let (left, right, _) = places[mark];
        let is_below = |other: usize| {
            let (from, to, at) = places[other];
            (left < to && from < right) || (at >= left && at <= right)
        };
        let line = taken.iter().filter(|(other, _)| is_below(*other)).map(|(_, line)| line + 1).max().unwrap_or(0);
        taken.push((mark, line));
    }
    let highest = taken.iter().map(|(_, line)| *line).max().unwrap_or(0);
    taken.sort_by_key(|(mark, _)| *mark);
    taken.into_iter().map(|(mark, line)| (highest - line, places[mark].0)).collect()
}

fn lines(places: &[(usize, f64)]) -> f64 {
    places.iter().map(|(line, _)| line + 1).max().unwrap_or(0) as f64
}

/// Without the fields of the lanes.
fn around(canvas: &Canvas<'_>, chart: &Chart, width: f64, scale: f64) -> f64 {
    let legend = LEGEND * lines(&names(canvas, &chart.names, width, scale));
    let marks = MARK * lines(&words_of_marks(canvas, chart, width, scale));
    let spans = if chart.spans.is_empty() { 0.0 } else { SPANS };
    headed(&chart.title) + legend + marks + (LANE_TITLE + BELOW_LANE) * chart.lanes.len() as f64 + spans + DISTANCE
}

/// The least and the most that it may be.
pub(super) fn heights(canvas: &Canvas<'_>, chart: &Chart, width: f64, scale: f64) -> (f64, f64) {
    let (around, count) = (around(canvas, chart, width, scale), chart.lanes.len() as f64);
    let most = if chart.lanes.len() > 1 { MOST_FIELD_OF_SEVERAL } else { MOST_FIELD };
    (around + LEAST_FIELD * count, around + most * count)
}

/// Where a place is, from 0 at the beginning of the chart to 1 at its end.
fn across(chart: &Chart, place: f64) -> f64 {
    let share = place / chart.length;
    if share.is_finite() { share.max(0.0).min(1.0) } else { 0.0 }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, grid: &Grid, chart: &Chart, width: f64, height: f64) {
    let scale = grid.scale;
    let mut top = heading(canvas, grid, &chart.title, width);
    top += legend(canvas, grid, &chart.names, top, width);
    let words = words_of_marks(canvas, chart, width, scale);
    let marks = (top, words);
    top += MARK * lines(&marks.1);

    let count = chart.lanes.len();
    let field = (height - around(canvas, chart, width, scale)) / count.max(1) as f64;
    // Nothing of a chart without room for its lanes is of any use.
    if count == 0 || !(field >= 8.0) {
        return;
    }
    let place = |top: f64| Area { x: LEFT, y: top, w: field_width(width), h: field };
    let first = top + LANE_TITLE;
    let next = LANE_TITLE + field + BELOW_LANE;
    let bottom = first + next * (count - 1) as f64 + field;
    for (i, _) in chart.lanes.iter().enumerate() {
        shades(canvas, grid, chart, &place(first + next * i as f64));
    }
    below(canvas, grid, chart, &place(first), bottom);
    // Behind the curves, which they are about.
    for (mark, (line, left)) in chart.marks.iter().zip(&marks.1) {
        draw_mark(canvas, grid, chart, mark, (marks.0 + MARK * *line as f64, *left), bottom, width);
    }
    for (i, lane) in chart.lanes.iter().enumerate() {
        let field = place(first + next * i as f64);
        canvas.text(grid.across(LEFT), grid.down(field.y - 7.0), Align::Left, scale * SMALL, &lane.title, SOFT);
        draw_lane(canvas, grid, chart, lane, &field);
    }
}

fn legend(canvas: &mut Canvas<'_>, grid: &Grid, names_: &[Name], top: f64, width: f64) -> f64 {
    let places = names(canvas, names_, width, grid.scale);
    for (name, (line, left)) in names_.iter().zip(&places) {
        let y = top + LEGEND * *line as f64 + 0.5 * LEGEND - 4.0;
        let thick = if name.tone == Tone::You { OWN } else { THIN };
        let ends = [(grid.across(left + 2.0), grid.down(y)), (grid.across(left + 20.0), grid.down(y))];
        canvas.path(&ends, grid.scale * thick, name.tone.colour(), MOST_DASHES);
        let capital = canvas.fitting(&name.text, grid.scale * TEXT, grid.scale * (width - left - SWATCH));
        canvas.text_across(grid.across(left + SWATCH), grid.down(y), Align::Left, capital, &name.text, INK);
    }
    LEGEND * lines(&places)
}

/// Where the corners are, behind the curves.
fn shades(canvas: &mut Canvas<'_>, grid: &Grid, chart: &Chart, field: &Area) {
    for span in &chart.spans {
        let (from, to) = (across(chart, span.from), across(chart, span.to));
        if to > from {
            canvas.fill(grid.area(field.x + from * field.w, field.y, (to - from) * field.w, field.h), faded(TRACK, 0.5));
        }
    }
}

/// The names of the corners and the distance, below the last lane, which ends at `bottom`.
fn below(canvas: &mut Canvas<'_>, grid: &Grid, chart: &Chart, field: &Area, bottom: f64) {
    let scale = grid.scale;
    let mut taken = f64::MIN;
    for Span { text, from, to } in &chart.spans {
        let middle = field.x + 0.5 * (across(chart, *from) + across(chart, *to)) * field.w;
        let wide = canvas.measure(text, scale * SMALL) / scale;
        let left = (middle - 0.5 * wide).min(field.x + field.w - wide).max(0.0);
        // Among many corners there is no room for each name.
        if left > taken {
            canvas.text(grid.across(left), grid.down(bottom + 18.0), Align::Left, scale * SMALL, text, SOFT);
            taken = left + wide + 10.0;
        }
    }
    let top = bottom + if chart.spans.is_empty() { 0.0 } else { SPANS };
    let step = step_for(chart.length / STEPS_ACROSS);
    let mut metres = 0.0;
    for _ in 0..=STEPS_ACROSS as usize + 1 {
        if !(metres <= chart.length) {
            break;
        }
        let x = field.x + across(chart, metres) * field.w;
        let text = format!("{metres:.0} m");
        let align = if metres == 0.0 { Align::Left } else if x > field.x + field.w - 20.0 { Align::Right } else { Align::Centre };
        canvas.text(grid.across(x), grid.down(top + 16.0), align, scale * SMALL, &text, QUIET);
        metres += step;
    }
}

fn draw_lane(canvas: &mut Canvas<'_>, grid: &Grid, chart: &Chart, lane: &Lane, field: &Area) {
    let values = || lane.curves.iter().flat_map(|curve| curve.values.iter().copied()).filter(|value| value.is_finite());
    let ticks = Ticks::around(values().fold(f64::INFINITY, f64::min), values().fold(f64::NEG_INFINITY, f64::max), STEPS);
    let line = grid.line(1.0);
    let level = |value: f64| field.y + field.h * (1.0 - ticks.share(value));
    // Where there is little room, only every other line has its number.
    let every = if field.h / (ticks.count.max(2) - 1) as f64 >= 19.0 { 1 } else { 2 };
    for number in 0..ticks.count {
        let y = level(ticks.at(number));
        let is_zero = ticks.at(number).abs() < 0.01 * ticks.step && ticks.first < 0.0;
        canvas.fill(Area { h: line, ..grid.area(field.x, y, field.w, 0.0) }, faded(QUIET, if is_zero { 0.8 } else { 0.28 }));
        if number % every == 0 {
            let text = ticks.text(number);
            let capital = canvas.fitting(&text, grid.scale * SMALL, grid.scale * (field.x - 10.0));
            canvas.text_across(grid.across(field.x - 10.0), grid.down(y), Align::Right, capital, &text, QUIET);
        }
    }
    let is_own = |curve: &&Curve| chart.names.get(curve.name).is_some_and(|name| name.tone == Tone::You);
    // The player's own is above the others.
    let others = lane.curves.iter().filter(|curve| !is_own(curve));
    for curve in others.chain(lane.curves.iter().filter(is_own)) {
        let Some(name) = chart.names.get(curve.name) else { continue };
        let last = curve.values.len().saturating_sub(1).max(1) as f64;
        let point = |(i, value): (usize, &f64)| {
            let place = curve.from + (curve.to - curve.from) * i as f64 / last;
            let x = grid.x + grid.scale * (field.x + across(chart, place) * field.w);
            // One that isn't finite is left out by the line.
            let y = if value.is_finite() { grid.y + grid.scale * level(*value) } else { f64::NAN };
            (x, y)
        };
        let points: Vec<(f64, f64)> = curve.values.iter().enumerate().map(point).collect();
        canvas.path(&points, (grid.scale * if name.tone == Tone::You { OWN } else { THIN }).max(1.5), name.tone.colour(), MOST_DASHES);
    }
}

/// A line through all lanes, with its words above them.
fn draw_mark(canvas: &mut Canvas<'_>, grid: &Grid, chart: &Chart, mark: &Mark, (top, left): (f64, f64), bottom: f64, width: f64) {
    let x = LEFT + across(chart, mark.place) * field_width(width);
    let line = grid.line(1.6);
    let place = grid.area(x, top + 2.0, 0.0, bottom - top - 2.0);
    canvas.fill(Area { x: place.x - (0.5 * line).floor(), w: line, ..place }, faded(INK, 0.55));
    // Left of the line if there is no room to its right.
    let left = left + if left < x - 1.0 { 5.0 } else { 7.0 };
    let capital = canvas.fitting(&mark.text, grid.scale * TEXT, grid.scale * (width - left));
    canvas.text(grid.across(left), grid.down(top + 14.0), Align::Left, capital, &mark.text, INK);
}
