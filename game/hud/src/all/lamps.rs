//! A lamp for each aid, between the speed and the pedals. It is dim while the aid only waits, lit while it acts, and
//! struck out when it is off.

use super::canvas::{faded, Align, Area, Canvas, Grid};
use super::gauges::{AMBER, DARK, INK, LABEL, QUIET, TRACK};
use tb_types::{Aids, Snapshot};

/// An aid acts from this far below the pedal on, as a share of its travel. `input` has the same number for the motors.
const HELD: f64 = 0.02;
/// How many ticks a lamp stays lit, which is a quarter of a second. An aid that comes and goes would flicker, and one
/// that acts for a few ticks wouldn't be seen.
const AFTER: u64 = 250;

const WIDTH: f64 = 40.0;
const HEIGHT: f64 = 20.0;

/// The epoch and the tick in which an aid was last seen at work.
type Seen = Option<(u64, u64)>;

pub(super) struct Lamps {
    aids: Aids,
    abs: Seen,
    traction_control: Seen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lamp {
    Off,
    Waiting,
    Acting,
}

impl Lamps {
    pub(super) fn new() -> Lamps {
        Lamps { aids: Aids::NONE, abs: None, traction_control: None }
    }

    /// Once a frame.
    pub(super) fn set(&mut self, aids: Aids, snapshot: &Snapshot) {
        let (control, report) = (&snapshot.control, &snapshot.aids);
        let now = Some((snapshot.epoch, snapshot.tick));
        if report.brakes.iter().any(|cap| *cap < control.brake - HELD) {
            self.abs = now;
        }
        if report.throttle < control.throttle - HELD {
            self.traction_control = now;
        }
        // One that is switched off and on again begins anew.
        if !aids.has_abs {
            self.abs = None;
        }
        if !aids.has_traction_control {
            self.traction_control = None;
        }
        self.aids = aids;
    }

    /// Those of ABS and of traction control. In a pause no ticks pass, so a lamp stays as it was.
    pub(super) fn shown(&self, snapshot: &Snapshot) -> (Lamp, Lamp) {
        (
            lamp(self.aids.has_abs, self.abs, snapshot),
            lamp(self.aids.has_traction_control, self.traction_control, snapshot),
        )
    }
}

fn lamp(is_on: bool, seen: Seen, snapshot: &Snapshot) -> Lamp {
    match seen {
        _ if !is_on => Lamp::Off,
        Some((epoch, tick)) if epoch == snapshot.epoch && snapshot.tick.wrapping_sub(tick) < AFTER => Lamp::Acting,
        _ => Lamp::Waiting,
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, grid: &Grid, lamps: &Lamps, snapshot: &Snapshot) {
    let (abs, traction_control) = lamps.shown(snapshot);
    for (y, name, lamp) in [(70.0, "ABS", abs), (95.0, "TC", traction_control)] {
        let place = grid.area(274.0, y, WIDTH, HEIGHT);
        let colour = match lamp {
            Lamp::Off => QUIET,
            Lamp::Waiting => {
                canvas.panel(place, grid.scale * 4.0, TRACK);
                QUIET
            }
            Lamp::Acting => {
                canvas.panel(place, grid.scale * 4.0, AMBER);
                DARK
            }
        };
        let middle = (place.x + 0.5 * place.w, place.y + 0.5 * place.h);
        canvas.text_across(middle.0, middle.1, Align::Centre, grid.scale * LABEL, name, colour);
        if lamp == Lamp::Off {
            let line = grid.line(1.0);
            canvas.fill(Area { y: (middle.1 - 0.5 * line).round(), h: line, ..place }, faded(INK, 0.8));
        }
    }
}
