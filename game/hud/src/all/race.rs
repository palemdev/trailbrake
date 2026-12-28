//! How the lap goes against another one: the gap at the top in the middle, and below it for a moment the sector that
//! just ended.

use canvas::{Align, Canvas, Colour, Grid};
use super::gauges::{AMBER, CORNER, DARK, GREEN, INK, LABEL, MARGIN, PANEL, QUIET};
use canvas::{difference, fixed, short};
use tb_types::{Lap, LapTimes};

/// Which lap the ghost drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rival {
    /// The best one.
    Best,
    /// One that the player picked.
    Picked,
    /// One from before the car or the track drove as they do now.
    Earlier,
}

/// What to show of the lap against the ghost's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Race {
    /// `None` without a ghost.
    pub rival: Option<Rival>,
    /// By how many ticks the player is behind, and below 0 ahead.
    pub gap: Option<f64>,
    /// As long as it is to be shown.
    pub sector: Option<Sector>,
}

impl Race {
    pub const NONE: Race = Race { rival: None, gap: None, sector: None };
}

/// One that just ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sector {
    /// From 1 on.
    pub number: u32,
    pub ticks: u64,
    /// The ghost's time in it.
    pub against: Option<u64>,
    /// The lap counts so far.
    pub is_valid: bool,
    /// And no lap before was as quick in this sector.
    pub is_best: bool,
}

/// Fits between the laps and the map in the narrowest window.
pub(super) const WIDTH: f64 = 132.0;
pub(super) const GAP_HEIGHT: f64 = 46.0;
const BETWEEN: f64 = 6.0;
const SECTOR_HEIGHT: f64 = 74.0;
/// Where all of this ends, down from the top of the window.
pub(super) const BOTTOM: f64 = MARGIN + GAP_HEIGHT + BETWEEN + SECTOR_HEIGHT;

/// Heights of capitals.
const GAP: f64 = 22.0;
const TIME: f64 = 16.0;
const DIFFERENCE: f64 = 13.0;
/// The greatest gap that has room, in seconds.
const GREATEST: f64 = 99.99;

/// In seconds, with a sign unless it is 0.
pub(super) fn gap_text(ticks: f64) -> String {
    let text = fixed(ticks / 1000.0, 2, GREATEST);
    if ticks > 0.0 && text != "0.00" { format!("+{text}") } else { text }
}

/// The gap to the ghost, green ahead of it and amber behind, and grey in a lap that doesn't count.
pub(super) fn gap(race: &Race, times: &LapTimes) -> Option<(String, Colour)> {
    let (text, colour) = compared(race.gap?);
    Some((text, if matches!(times.lap, Lap::Timed { is_valid: false, .. }) { QUIET } else { colour }))
}

/// Green ahead and amber behind.
pub(super) fn compared(gap: f64) -> (String, Colour) {
    let text = gap_text(gap);
    let colour = if text.starts_with('-') {
        GREEN
    } else if text.starts_with('+') {
        AMBER
    } else {
        INK
    };
    (text, colour)
}

/// In a panel at the top in the middle.
pub(super) fn draw_gap(canvas: &mut Canvas<'_>, (text, colour): &(String, Colour), scale: f64) {
    let grid = Grid { x: 0.5 * (canvas.window().w - scale * WIDTH), y: scale * MARGIN, scale };
    canvas.panel(grid.area(0.0, 0.0, WIDTH, GAP_HEIGHT), scale * CORNER, PANEL);
    canvas.text(grid.across(0.5 * WIDTH), grid.down(34.0), Align::Centre, scale * GAP, text, *colour);
}

/// Whether there is anything to draw.
pub(super) fn is_shown(race: &Race) -> bool {
    race.gap.is_some() || race.sector.is_some()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, race: &Race, times: &LapTimes, scale: f64) {
    let grid = Grid { x: 0.5 * (canvas.window().w - scale * WIDTH), y: scale * MARGIN, scale };
    let middle = grid.across(0.5 * WIDTH);
    if let Some(gap) = gap(race, times) {
        draw_gap(canvas, &gap, scale);
    }
    let Some(sector) = &race.sector else { return };
    // It keeps its place, also without a gap above it.
    let top = GAP_HEIGHT + BETWEEN;
    let (back, quiet, front) = if sector.is_best {
        (GREEN, DARK, DARK)
    } else {
        (PANEL, QUIET, if sector.is_valid { INK } else { QUIET })
    };
    canvas.panel(grid.area(0.0, top, WIDTH, SECTOR_HEIGHT), scale * CORNER, back);
    let title = format!("SECTOR {}", sector.number.min(99));
    canvas.text(middle, grid.down(top + 21.0), Align::Centre, scale * LABEL, &title, quiet);
    canvas.text(middle, grid.down(top + 44.0), Align::Centre, scale * TIME, &short(sector.ticks), front);
    if let Some(against) = sector.against {
        let colour = if sector.is_best {
            DARK
        } else if !sector.is_valid {
            QUIET
        } else if sector.ticks < against {
            GREEN
        } else if sector.ticks > against {
            AMBER
        } else {
            INK
        };
        let text = difference(sector.ticks, against);
        canvas.text(middle, grid.down(top + 64.0), Align::Centre, scale * DIFFERENCE, &text, colour);
    }
}
