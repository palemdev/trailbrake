//! What stops the driver: a stalled engine, a pause and a fault.

use super::canvas::{faded, Align, Area, Canvas, Grid};
use super::gauges::{AMBER, CORNER, DARK, INK, PANEL, QUIET};
use super::notice::wrapped;
use tb_types::Phase;

const TITLE: f64 = 28.0;
const TEXT: f64 = 14.0;
const SMALL: f64 = 11.0;

/// What each control does, on a gamepad and on the keyboard.
pub(super) const CONTROLS: [[&str; 3]; 15] = [
    ["Steer", "Left stick", "A and D, or left and right"],
    ["Throttle", "Right trigger", "W or up"],
    ["Brake", "Left trigger", "S or down"],
    ["Shift up, down", "Right, left shoulder", "E, Q"],
    ["Back to the start", "Back (view)", "R"],
    ["Back on the track", "X", "T"],
    ["Pause", "Start (menu)", "Escape or P"],
    ["Next camera", "Y", "C"],
    ["ABS", "D-pad left", "1, on and off"],
    ["Traction control", "D-pad right", "2, on and off"],
    ["Automatic shifting", "D-pad up", "3, on and off"],
    ["Mouse steering", "-", "M, on and off"],
    ["Reload car file", "-", "F5"],
    ["Fullscreen", "-", "F11"],
    ["Quit", "-", "F10, in a pause"],
];
const NOTES: [&str; 2] = [
    "The cameras are behind the car, in its cockpit, on its bonnet and above it.",
    "The car starts in first gear. For reverse, stop and shift down twice.",
];
const RESET: usize = 4;
const PAUSE: usize = 6;

const LIST_WIDTH: f64 = 760.0;
const LIST_HEIGHT: f64 = 790.0;
const COLUMNS: [f64; 3] = [40.0, 236.0, 466.0];
const ROW: f64 = 36.0;

/// As large as the rest of the display, but in a small window larger, as long as it fits below `top`.
fn scale_for(canvas: &Canvas<'_>, scale: f64, top: f64, width: f64, height: f64) -> f64 {
    let window = canvas.window();
    scale.max(0.75).min(window.w / width).min((window.h - top).max(0.0) / height)
}

/// The starter turns the engine while the throttle is pressed. `top` is where a notice ends, or 0.
pub(super) fn stalled(canvas: &mut Canvas<'_>, scale: f64, top: f64) {
    let (width, height) = (480.0, 104.0);
    let scale = scale_for(canvas, scale, top, width + 32.0, 3.0 * height);
    let window = canvas.window();
    let grid = Grid { x: 0.5 * (window.w - scale * width), y: (0.14 * window.h).max(top + 16.0 * scale), scale };
    canvas.panel(grid.area(0.0, 0.0, width, height), scale * CORNER, PANEL);
    let middle = grid.across(0.5 * width);
    canvas.text(middle, grid.down(48.0), Align::Centre, scale * 20.0, "Engine stalled", AMBER);
    let advice = "Hold the throttle to start it: right trigger or W";
    canvas.text(middle, grid.down(80.0), Align::Centre, scale * SMALL, advice, INK);
}

/// Darkens everything. There is nothing to say while the car runs.
pub(super) fn darken(canvas: &mut Canvas<'_>, phase: Phase) {
    if phase != Phase::Running {
        let window = canvas.window();
        canvas.fill(window, [0.0, 0.0, 0.0, 0.75]);
    }
}

/// Lists the controls. `loaded` says which track and car there are, and `top` is where a notice ends, or 0.
pub(super) fn stopped(canvas: &mut Canvas<'_>, phase: Phase, loaded: &Option<String>, scale: f64, top: f64) {
    let (title, advice, marked) = match phase {
        Phase::Running => return,
        Phase::Paused => ("Paused", "Press Start or Escape to drive", PAUSE),
        Phase::Faulted => ("Simulation stopped", "It failed three times in ten seconds. Go back to the start.", RESET),
    };
    let window = canvas.window();
    let scale = scale_for(canvas, scale, top, LIST_WIDTH + 32.0, LIST_HEIGHT + 32.0);
    let (width, height) = (scale * LIST_WIDTH, scale * LIST_HEIGHT);
    let grid = Grid { x: 0.5 * (window.w - width), y: top + 0.5 * (window.h - top - height), scale };
    canvas.panel(grid.area(0.0, 0.0, LIST_WIDTH, LIST_HEIGHT), scale * CORNER, faded(DARK, 0.96));
    let left = grid.across(COLUMNS[0]);
    canvas.text(left, grid.down(68.0), Align::Left, scale * TITLE, title, INK);
    canvas.text(left, grid.down(100.0), Align::Left, scale * TEXT, advice, AMBER);

    if let Some(loaded) = loaded {
        let right = grid.across(LIST_WIDTH - COLUMNS[0]);
        let room = right - left - canvas.measure(title, scale * TITLE) - scale * 32.0;
        for line in &wrapped(canvas, loaded, scale * TEXT, room, 1) {
            canvas.text(right, grid.down(68.0), Align::Right, scale * TEXT, line, QUIET);
        }
    }

    let first = 160.0;
    for (i, heading) in ["", "Gamepad", "Keyboard"].iter().enumerate() {
        canvas.text(grid.across(COLUMNS[i]), grid.down(first - 14.0), Align::Left, scale * SMALL, heading, QUIET);
    }
    for i in 0..CONTROLS.len() {
        let top = first + ROW * i as f64;
        let line = grid.area(COLUMNS[0], top, LIST_WIDTH - 2.0 * COLUMNS[0], 1.0);
        canvas.fill(Area { h: grid.line(1.0), ..line }, faded(INK, 0.15));
        for j in 0..3 {
            let colour = if i == marked {
                AMBER
            } else if j == 0 {
                QUIET
            } else {
                INK
            };
            let baseline = grid.down(top + 0.5 * (ROW + TEXT));
            canvas.text(grid.across(COLUMNS[j]), baseline, Align::Left, scale * TEXT, CONTROLS[i][j], colour);
        }
    }
    for i in 0..NOTES.len() {
        let baseline = grid.down(first + ROW * CONTROLS.len() as f64 + 32.0 + 22.0 * i as f64);
        canvas.text(left, baseline, Align::Left, scale * SMALL, NOTES[i], QUIET);
    }
}
