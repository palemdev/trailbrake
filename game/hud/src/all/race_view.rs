//! What the display shows in a race against others: the starting lights, the place, the lap, the gaps, and who is beside
//! the car. It takes the place of the lap times and of the ghost's gap.

use canvas::{faded, Align, Canvas, Colour, Grid, DASH_LENGTH, DASH_WAYS};
use super::gauges::{AMBER, CORNER, DARK, GREEN, INK, LABEL, MARGIN, PAD, PANEL, QUIET, RED, TRACK};
use super::number::{clock, fixed, NO_TIME};
use super::{laps, map, race};
use math::{clamp, Vec3};
use tb_types::LapTimes;

/// The five lamps above the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lights {
    /// Long after the start.
    None,
    /// So many of them are red.
    Red(u32),
    /// They have just gone out.
    Go,
}

/// Another car on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    /// In the world.
    pub place: Vec3,
    /// Of its paint, in linear light.
    pub colour: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct RaceView {
    pub lights: Lights,
    /// From 1 on, of so many cars.
    pub place: usize,
    pub cars: usize,
    /// The same for the lap.
    pub lap: u32,
    pub laps: u32,
    pub has_finished: bool,
    /// How long ago the car ahead was here, and in how long the one behind is, both in s.
    pub ahead: Option<f64>,
    pub behind: Option<f64>,
    pub is_beside_left: bool,
    pub is_beside_right: bool,
    pub dots: Vec<Dot>,
}

/// How many lamps there are.
pub const LAMPS: u32 = 5;

const HEIGHT: f64 = 195.0;
/// Heights of capitals.
const PLACE: f64 = 44.0;
const OF: f64 = 20.0;
const LAP: f64 = 30.0;
const ROW: f64 = 16.0;
/// The greatest gap that has room, in s.
const GREATEST: f64 = 999.9;
const LIGHTS_HEIGHT: f64 = 60.0;
const WIDEST: f64 = 360.0;
/// Where the lights end, down from the top of the window.
pub(super) const LIGHTS_BOTTOM: f64 = MARGIN + LIGHTS_HEIGHT;
/// Of the arrows, from the middle of the window, and their size.
const ASIDE: f64 = 430.0;
const ARROW: f64 = 30.0;

pub(super) fn draw(canvas: &mut Canvas<'_>, view: &RaceView, times: Option<&LapTimes>, has_arrows: bool, scale: f64) {
    panel(canvas, view, times, scale);
    lights(canvas, view.lights, scale);
    if !has_arrows {
        return;
    }
    let window = canvas.window();
    // Right of the panel on the left, which reaches down to the middle on a full server.
    let free = 0.5 * window.w - scale * (MARGIN + laps::WIDTH + 8.0 + ARROW);
    let aside = (scale * ASIDE).min(free);
    if view.is_beside_left {
        arrow(canvas, 0.5 * window.w - aside, -1.0, scale);
    }
    if view.is_beside_right {
        arrow(canvas, 0.5 * window.w + aside, 1.0, scale);
    }
}

fn panel(canvas: &mut Canvas<'_>, view: &RaceView, times: Option<&LapTimes>, scale: f64) {
    let grid = Grid { x: scale * MARGIN, y: scale * MARGIN, scale };
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, HEIGHT), scale * CORNER, PANEL);
    let (left, right) = (grid.across(PAD), grid.across(laps::WIDTH - PAD));
    canvas.text(left, grid.down(33.0), Align::Left, scale * LABEL, "PLACE", QUIET);
    let place = format!("{}", view.place.min(99));
    canvas.text(left, grid.down(92.0), Align::Left, scale * PLACE, &place, INK);
    let beside = left + canvas.measure(&place, scale * PLACE) + scale * 6.0;
    canvas.text(beside, grid.down(92.0), Align::Left, scale * OF, &format!("/{}", view.cars.min(99)), QUIET);
    if view.has_finished {
        canvas.text(right, grid.down(92.0), Align::Right, scale * OF, "FINISHED", GREEN);
    } else {
        canvas.text(right, grid.down(33.0), Align::Right, scale * LABEL, "LAP", QUIET);
        let lap = format!("{}/{}", view.lap.min(99), view.laps.min(99));
        canvas.text(right, grid.down(92.0), Align::Right, scale * LAP, &lap, INK);
    }
    let gap = |gap: Option<f64>| gap.map_or(String::from("-"), |gap| fixed(gap, 1, GREATEST));
    let last = match times.and_then(|times| times.last) {
        Some(lap) => clock(lap.ticks),
        None => String::from(NO_TIME),
    };
    for (y, name, text) in [(125.0, "AHEAD", gap(view.ahead)), (150.0, "BEHIND", gap(view.behind)), (175.0, "LAST LAP", last)] {
        let baseline = grid.down(y);
        let colour = if text.starts_with('-') { QUIET } else { INK };
        canvas.text(left, baseline, Align::Left, scale * LABEL, name, QUIET);
        canvas.text(right, baseline, Align::Right, scale * ROW, &text, colour);
    }
}

/// At the top in the middle, as large as there is room between the panels.
fn lights(canvas: &mut Canvas<'_>, lights: Lights, scale: f64) {
    if lights == Lights::None || !(scale > 0.0) {
        return;
    }
    let beside = laps::WIDTH.max(map::WIDTH) + MARGIN + 8.0;
    let width = clamp(canvas.window().w / scale - 2.0 * beside, race::WIDTH, WIDEST);
    let grid = Grid { x: 0.5 * (canvas.window().w - scale * width), y: scale * MARGIN, scale };
    canvas.panel(grid.area(0.0, 0.0, width, LIGHTS_HEIGHT), scale * CORNER, PANEL);
    let red = match lights {
        Lights::Red(count) => count,
        _ => {
            canvas.text_across(grid.across(0.5 * width), grid.down(0.5 * LIGHTS_HEIGHT), Align::Centre, scale * 24.0, "GO", GREEN);
            return;
        }
    };
    let step = (width - 16.0) / LAMPS as f64;
    let radius = (0.42 * step).min(20.0);
    for i in 0..LAMPS {
        let x = grid.x + scale * (8.0 + step * (i as f64 + 0.5));
        let colour = if i < red { RED } else { TRACK };
        canvas.disc(x, grid.y + scale * 0.5 * LIGHTS_HEIGHT, scale * radius, colour);
    }
}

/// Points to the car beside the player's. `way` is -1 to the left and 1 to the right.
fn arrow(canvas: &mut Canvas<'_>, x: f64, way: f64, scale: f64) {
    let y = 0.5 * canvas.window().h;
    canvas.disc(x, y, scale * ARROW, faded(DARK, 0.6));
    let thickness = scale * 7.0;
    // Two dashes that meet at the tip, each up or down by 45 degrees.
    let half = 0.5 * DASH_LENGTH * thickness * std::f64::consts::FRAC_1_SQRT_2;
    let (up, down) = (DASH_WAYS as usize / 4, 3 * DASH_WAYS as usize / 4);
    let (above, below) = if way < 0.0 { (up, down) } else { (down, up) };
    let colour: Colour = AMBER;
    canvas.dash(x, y - half, above, thickness, colour);
    canvas.dash(x, y + half, below, thickness, colour);
}
