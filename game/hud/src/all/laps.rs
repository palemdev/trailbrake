//! The clock, whose usual place is at the top left: this lap, the last one and the best one, and which lap the ghost drives. Below it, a strip appears for some seconds when a
//! lap is complete, and says how good it was.

use canvas::{faded, Align, Canvas, Colour, Grid};
use super::gauges::{AMBER, CORNER, DARK, GREEN, INK, LABEL, MARGIN, PAD, PANEL, QUIET};
use canvas::{clock, difference, fixed, NO_TIME};
use super::race::Rival;
use math::clamp;
use tb_types::{Lap, LapTime, LapTimes};

pub(super) const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 195.0;
const GAP: f64 = 8.0;
const STRIP_HEIGHT: f64 = 64.0;
/// Where all of this ends at its usual place, down from the top of the window.
pub(super) const BOTTOM: f64 = MARGIN + HEIGHT + GAP + STRIP_HEIGHT;

/// Heights of capitals.
const TIME: f64 = 44.0;
const OTHER: f64 = 16.0;
const RESULT: f64 = 21.0;

/// How long the strip stays, and how long it takes to fade at the end, in ticks.
const SHOWN: u64 = 6000;
const FADING: u64 = 500;

/// A lap that was just completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Finished {
    pub(super) lap: LapTime,
    /// The best one before it.
    pub(super) best: Option<u64>,
}

impl Finished {
    pub(super) fn is_best(&self) -> bool {
        match self.best {
            Some(best) => self.lap.is_valid && self.lap.ticks < best,
            None => self.lap.is_valid,
        }
    }
}

/// The lap that ended between two looks at the clock. `counts` is how many had a time at each.
pub(super) fn finished(before: &LapTimes, now: &LapTimes, counts: Option<(u64, u64)>) -> Option<Finished> {
    // Two laps can take equally long, and then only the clock shows that a new one began.
    let has_restarted = match (before.lap, now.lap) {
        (Lap::Timed { ticks: earlier, .. }, Lap::Timed { ticks, .. }) => ticks < earlier,
        _ => false,
    };
    let has_ended = match counts {
        Some((earlier, count)) => count != earlier,
        None => has_restarted || now.last != before.last,
    };
    match now.last {
        Some(lap) if has_ended => Some(Finished { lap, best: before.best }),
        _ => None,
    }
}

/// The present lap's time. One that doesn't count is grey, as everything is that matters less.
pub(super) fn present(times: &LapTimes) -> (String, Colour) {
    match times.lap {
        Lap::None | Lap::Out => (String::from(NO_TIME), QUIET),
        Lap::Timed { ticks, is_valid, .. } => (clock(ticks), if is_valid { INK } else { QUIET }),
    }
}

pub(super) fn last(times: &LapTimes) -> (String, Colour) {
    match times.last {
        Some(lap) => (clock(lap.ticks), if lap.is_valid { INK } else { QUIET }),
        None => (String::from(NO_TIME), QUIET),
    }
}

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    times: &LapTimes,
    is_by_wall: bool,
    finished: &Option<Finished>,
    rival: Option<Rival>,
    grid: Grid,
) {
    let scale = grid.scale;
    canvas.panel(grid.area(0.0, 0.0, WIDTH, HEIGHT), scale * CORNER, PANEL);
    let (left, right) = (grid.across(PAD), grid.across(WIDTH - PAD));

    let state = match times.lap {
        Lap::None => String::from("READY"),
        Lap::Out => String::from("OUT LAP"),
        Lap::Timed { sector, .. } => format!("SECTOR {}", fixed(sector as f64 + 1.0, 0, 99.0)),
    };
    let (time, colour) = present(times);
    canvas.text(left, grid.down(33.0), Align::Left, scale * LABEL, &state, QUIET);
    // A tag says why the time is grey.
    if let Lap::Timed { is_valid: false, .. } = times.lap {
        tag(canvas, &grid, if is_by_wall { "HIT A WALL" } else { "INVALID" });
    }
    // From an hour on, a time has more digits.
    let capital = canvas.fitting(&time, scale * TIME, right - left);
    canvas.text(left, grid.down(92.0), Align::Left, capital, &time, colour);

    let (last, last_colour) = last(times);
    let (best, best_colour) = match times.best {
        Some(ticks) => (clock(ticks), INK),
        None => (String::from(NO_TIME), QUIET),
    };
    let (ghost, ghost_colour) = match rival {
        Some(Rival::Best) => ("BEST LAP", INK),
        Some(Rival::Picked) => ("PICKED LAP", INK),
        Some(Rival::Earlier) => ("EARLIER VERSION", INK),
        None => ("NONE", QUIET),
    };
    canvas.text(left, grid.down(175.0), Align::Left, scale * LABEL, "GHOST", QUIET);
    canvas.text(right, grid.down(175.0), Align::Right, scale * LABEL, ghost, ghost_colour);
    for (y, name, text, colour) in [(125.0, "LAST", last, last_colour), (150.0, "BEST", best, best_colour)] {
        let baseline = grid.down(y);
        canvas.text(left, baseline, Align::Left, scale * LABEL, name, QUIET);
        canvas.text(right, baseline, Align::Right, scale * OTHER, &text, colour);
    }

    // The new lap's clock started when the old lap ended, so it says how long ago that was.
    if let (Some(finished), Lap::Timed { ticks, .. }) = (finished, times.lap) {
        if ticks < SHOWN {
            let share = clamp((SHOWN - ticks) as f64 / FADING as f64, 0.0, 1.0) as f32;
            strip(canvas, &grid, finished, share);
        }
    }
}

/// At the top right of a panel as wide as this one.
pub(super) fn tag(canvas: &mut Canvas<'_>, grid: &Grid, word: &str) {
    let scale = grid.scale;
    let width = canvas.measure(word, scale * LABEL) / scale + 16.0;
    let tag = grid.area(WIDTH - PAD - width, 16.0, width, 23.0);
    canvas.panel(tag, scale * 5.0, AMBER);
    let middle = (tag.x + 0.5 * tag.w, tag.y + 0.5 * tag.h);
    canvas.text_across(middle.0, middle.1, Align::Centre, scale * LABEL, word, DARK);
}

/// `share` is how opaque it is.
fn strip(canvas: &mut Canvas<'_>, grid: &Grid, finished: &Finished, share: f32) {
    let lap = finished.lap;
    let (title, back, quiet, front, change) = if finished.is_best() {
        ("BEST LAP", GREEN, DARK, DARK, DARK)
    } else if lap.is_valid {
        ("LAP", PANEL, QUIET, INK, AMBER)
    } else {
        ("LAP DIDN'T COUNT", PANEL, QUIET, QUIET, QUIET)
    };
    let top = HEIGHT + GAP;
    canvas.panel(grid.area(0.0, top, WIDTH, STRIP_HEIGHT), grid.scale * CORNER, faded(back, share));
    let (left, right) = (grid.across(PAD), grid.across(WIDTH - PAD));
    canvas.text(left, grid.down(top + 23.0), Align::Left, grid.scale * LABEL, title, faded(quiet, share));
    let baseline = grid.down(top + 51.0);
    canvas.text(left, baseline, Align::Left, grid.scale * RESULT, &clock(lap.ticks), faded(front, share));
    if let (Some(best), true) = (finished.best, lap.is_valid) {
        let text = difference(lap.ticks, best);
        canvas.text(right, baseline, Align::Right, grid.scale * RESULT, &text, faded(change, share));
    }
}
