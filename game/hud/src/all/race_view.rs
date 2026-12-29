//! What the display shows in a race against others: the starting lights, the place, the lap, the gaps, and who is beside
//! the car. It takes the place of the lap times and of the ghost's gap.

use canvas::{faded, Align, Canvas, Colour, Grid, DASH_LENGTH, DASH_WAYS};
use super::gauges::{AMBER, CORNER, DARK, GREEN, INK, LABEL, MARGIN, PAD, PANEL, QUIET, RED, TRACK};
use canvas::{clock, fixed, NO_TIME};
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
    /// Nobody can touch the player's car.
    pub is_see_through: bool,
    /// The player's, all together in s.
    pub penalty: u32,
    /// The player's incident points, and how many are too many. `None` if they aren't counted.
    pub points: Option<(u32, u32)>,
    pub dots: Vec<Dot>,
}

/// How many lamps there are.
pub const LAMPS: u32 = 5;

const HEIGHT: f64 = 195.0;
/// Of the panel with all that can be in it or below it. The lap times take 1 less, with the strip below them.
pub(super) const FULL_HEIGHT: f64 = HEIGHT + POINTS + 8.0 + STRIP;
/// How much more it is with points.
const POINTS: f64 = 25.0;
/// Heights of capitals.
const PLACE: f64 = 44.0;
const OF: f64 = 20.0;
const LAP: f64 = 30.0;
const ROW: f64 = 16.0;
const SAYS: f64 = 14.0;
/// Of what is below the panel.
const STRIP: f64 = 40.0;
/// The greatest gap that has room, in s.
const GREATEST: f64 = 999.9;
const LIGHTS_HEIGHT: f64 = 60.0;
const WIDEST: f64 = 360.0;
/// Where the lights end, down from the top of the window.
pub(super) const LIGHTS_BOTTOM: f64 = MARGIN + LIGHTS_HEIGHT;
/// Of the arrows, from the middle of the window, and their size.
const ASIDE: f64 = 430.0;
const ARROW: f64 = 30.0;

/// All but the panel with the place, which `panel` draws at `times`.
pub(super) fn draw(canvas: &mut Canvas<'_>, view: &RaceView, has_arrows: bool, times: Grid, scale: f64) {
    if view.is_see_through {
        see_through(canvas, height(view), times);
    }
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

/// The place, and of how many cars.
pub(super) fn place(view: &RaceView) -> (String, String) {
    (format!("{}", view.place.min(99)), format!("/{}", view.cars.min(99)))
}

pub(super) fn lap(view: &RaceView) -> (String, Colour) {
    if view.has_finished { (String::from("FINISHED"), GREEN) } else { (format!("{}/{}", view.lap.min(99), view.laps.min(99)), INK) }
}

/// To the car ahead or behind, or a dash if there is none.
pub(super) fn gap(gap: Option<f64>) -> (String, Colour) {
    let text = gap.map_or(String::from("-"), |gap| fixed(gap, 1, GREATEST));
    let colour = if text.starts_with('-') { QUIET } else { INK };
    (text, colour)
}

fn height(view: &RaceView) -> f64 {
    HEIGHT + if view.points.is_some() { POINTS } else { 0.0 }
}

/// Amber from half of the points on that are too many.
fn points((points, limit): (u32, u32)) -> (String, Colour) {
    (format!("{}/{}", points.min(999), limit.min(999)), if points.saturating_mul(2) >= limit { AMBER } else { INK })
}

pub(super) fn panel(canvas: &mut Canvas<'_>, view: &RaceView, times: Option<&LapTimes>, grid: Grid) {
    let scale = grid.scale;
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, height(view)), scale * CORNER, PANEL);
    let (left, right) = (grid.across(PAD), grid.across(laps::WIDTH - PAD));
    canvas.text(left, grid.down(33.0), Align::Left, scale * LABEL, "PLACE", QUIET);
    if view.penalty > 0 {
        let beside = left + canvas.measure("PLACE", scale * LABEL) + scale * 8.0;
        let penalty = format!("+{} s", view.penalty.min(999));
        canvas.text(beside, grid.down(33.0), Align::Left, scale * ROW, &penalty, AMBER);
    }
    let (place, cars) = place(view);
    canvas.text(left, grid.down(92.0), Align::Left, scale * PLACE, &place, INK);
    let beside = left + canvas.measure(&place, scale * PLACE) + scale * 6.0;
    canvas.text(beside, grid.down(92.0), Align::Left, scale * OF, &cars, QUIET);
    if !view.has_finished {
        canvas.text(right, grid.down(33.0), Align::Right, scale * LABEL, "LAP", QUIET);
    }
    let (lap, colour) = lap(view);
    canvas.text(right, grid.down(92.0), Align::Right, scale * if view.has_finished { OF } else { LAP }, &lap, colour);
    let last = match times.and_then(|times| times.last) {
        Some(lap) => (clock(lap.ticks), INK),
        None => (String::from(NO_TIME), QUIET),
    };
    let rows = [(125.0, "AHEAD", gap(view.ahead)), (150.0, "BEHIND", gap(view.behind)), (175.0, "LAST LAP", last)];
    let below = view.points.map(|both| (200.0, "POINTS", points(both)));
    for (y, name, (text, colour)) in rows.into_iter().chain(below) {
        let baseline = grid.down(y);
        canvas.text(left, baseline, Align::Left, scale * LABEL, name, QUIET);
        canvas.text(right, baseline, Align::Right, scale * ROW, &text, colour);
    }
}

/// Below the panel, in the place of the strip for a lap that is done.
fn see_through(canvas: &mut Canvas<'_>, below: f64, times: Grid) {
    let scale = times.scale;
    let grid = Grid { y: times.y - scale * MARGIN + scale * (MARGIN + below + 8.0), ..times };
    canvas.panel(grid.area(0.0, 0.0, laps::WIDTH, STRIP), scale * CORNER, PANEL);
    canvas.text_across(grid.across(PAD), grid.down(0.5 * STRIP), Align::Left, scale * SAYS, "Others can't touch you", INK);
}

/// At the top in the middle, as large as there is room between the panels.
fn lights(canvas: &mut Canvas<'_>, lights: Lights, scale: f64) {
    if lights == Lights::None || !(scale > 0.0) {
        return;
    }
    let (grid, width) = between(canvas, LIGHTS_HEIGHT, scale);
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

/// A panel at the top between the laps and the map, and how wide it is. `scale` is above 0.
pub(super) fn between(canvas: &mut Canvas<'_>, height: f64, scale: f64) -> (Grid, f64) {
    between_for(canvas, height, scale, 0.0)
}

/// One that gets as wide as `wanted`, in units of the design, if there is room.
pub(super) fn between_for(canvas: &mut Canvas<'_>, height: f64, scale: f64, wanted: f64) -> (Grid, f64) {
    let beside = laps::WIDTH.max(map::WIDTH) + MARGIN + 8.0;
    let width = clamp(canvas.window().w / scale - 2.0 * beside, race::WIDTH, WIDEST.max(wanted));
    let grid = Grid { x: 0.5 * (canvas.window().w - scale * width), y: scale * MARGIN, scale };
    canvas.panel(grid.area(0.0, 0.0, width, height), scale * CORNER, PANEL);
    (grid, width)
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
