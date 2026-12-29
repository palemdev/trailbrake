//! The cars around the player's, seen from above on a faint disc over the road: red where one is beside the player, and
//! amber where one is behind. The player's car is in the middle and points up. Without a car near by, there is no radar.

use super::gauges::MARGIN;
use super::{laps, mirror, notice};
use canvas::{Canvas, Colour, Grid, Quarter};

/// Another car, by its place on level ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearby {
    /// From the player's car to this one in m, where the player's points and to its left.
    pub ahead: f64,
    pub left: f64,
    /// How far it is turned to the left of the player's, in rad.
    pub turn: f64,
    /// From 0, where nobody sees it, to 1.
    pub solid: f64,
}

/// What is around the player's car.
#[derive(Clone, Debug, PartialEq)]
pub struct Radar {
    /// Those too far away for the disc do no harm.
    pub cars: Vec<Nearby>,
    /// How strongly it warns of a car to the left, to the right and behind, from 0 to 1.
    pub left: f64,
    pub right: f64,
    pub behind: f64,
}

/// From the middle of the disc to its edge in m.
const RANGE: f64 = 13.0;
/// From a car's middle to its corners, by its length. A car is gone where they would reach over the edge, and wholly
/// there so many m before that.
const CORNERS: f64 = 0.556;
const FADES: f64 = 2.0;

/// Below the starting lights, and above the horizon. With a mirror, it begins below that and is smaller.
const TOP: f64 = 100.0;
const BOTTOM: f64 = 400.0;
/// Without a mirror above it, and wherever the driver has put it.
pub(super) const RADIUS: f64 = 0.5 * (BOTTOM - TOP);
/// Between the radar and what is beside or below it.
const GAP: f64 = 8.0;

/// Linear, and as opaque as they get. White cars have to show in front of a bright sky.
const DISC: Colour = [0.004, 0.005, 0.008, 0.62];
const CAR: Colour = [0.95, 0.96, 0.97, 1.0];
const BESIDE: Colour = [1.0, 0.035, 0.02, 0.8];
const BEHIND: Colour = [1.0, 0.42, 0.01, 0.8];

/// From the top of the window to the middle of the disc, and its radius, in units of the design. `mirror` is where
/// the mirror ends, and `width` is the window's.
pub(super) fn place(mirror: Option<f64>, width: f64) -> (f64, f64) {
    let top = mirror.map_or(TOP, |bottom| bottom + mirror::GAP);
    // Between the panel on the left and as much on the right.
    let beside = 0.5 * width - MARGIN - laps::WIDTH - GAP;
    // Where a notice has no room at the top, it is in the middle, further down.
    let bottom = if notice::is_at_top(width) { BOTTOM } else { laps::BOTTOM };
    let radius = (0.5 * (bottom - top)).min(beside).max(0.0);
    (top + radius, radius)
}

/// From 0 to 1, and 0 for what isn't a number.
fn share(value: f64) -> f64 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

/// How solid a car of this length in m is on the disc.
fn solid(car: &Nearby, length: f64) -> f64 {
    let distance = (car.ahead * car.ahead + car.left * car.left).sqrt();
    // An angle that isn't a number would have no direction.
    if car.turn.is_finite() { share(car.solid) * share((RANGE - CORNERS * length - distance) / FADES) } else { 0.0 }
}

/// How solid all of it is.
fn strength(radar: &Radar, length: f64) -> f64 {
    let warnings = share(radar.left).max(share(radar.right)).max(share(radar.behind));
    radar.cars.iter().map(|car| solid(car, length)).fold(warnings, f64::max)
}

/// Where it ends, down from the top of the window in units of the design, or 0 if there is none.
pub(super) fn bottom(radar: &Radar, length: f64, mirror: Option<f64>, width: f64) -> f64 {
    let (middle, radius) = place(mirror, width);
    if strength(radar, length) > 0.0 { middle + radius + GAP } else { 0.0 }
}

/// Some cars to show where it is and how large.
pub(super) fn example() -> Radar {
    let car = |ahead: f64, left: f64, turn: f64| Nearby { ahead, left, turn, solid: 1.0 };
    Radar { cars: vec![car(7.0, -2.6, 0.1), car(1.2, 2.7, 0.0), car(-7.5, 0.4, -0.05)], left: 1.0, right: 0.0, behind: 0.5 }
}

/// `length` is that of every car in m, since they are of one kind. `moved` is where the driver has put it.
pub(super) fn draw(canvas: &mut Canvas<'_>, radar: &Radar, length: f64, mirror: Option<f64>, moved: Option<Grid>, scale: f64) {
    let all = strength(radar, length);
    if !(all > 0.0 && scale > 0.0) {
        return;
    }
    // On whole pixels, so that nothing flickers and the edges are sharp.
    let (x, y, radius) = match moved {
        Some(grid) => (grid.across(RADIUS), grid.down(RADIUS), (grid.scale * RADIUS).floor()),
        None => {
            let (middle, radius) = place(mirror, canvas.window().w / scale);
            ((0.5 * canvas.window().w).round(), (scale * middle).round(), (scale * radius).round())
        }
    };
    let faded = |colour: Colour, share: f64| canvas::faded(colour, share as f32);
    canvas.radar(x, y, radius, faded(DISC, all));
    for (quarter, colour, strength) in [
        (Quarter::Left, BESIDE, radar.left),
        (Quarter::Right, BESIDE, radar.right),
        (Quarter::Behind, BEHIND, radar.behind),
    ] {
        if share(strength) > 0.0 {
            canvas.warning(x, y, radius, quarter, faded(colour, share(strength)));
        }
    }
    let metre = radius / RANGE;
    for car in &radar.cars {
        let solid = solid(car, length);
        if solid > 0.0 {
            canvas.car(x - metre * car.left, y - metre * car.ahead, metre * length, car.turn, faded(CAR, solid));
        }
    }
    canvas.car(x, y, metre * length, 0.0, faded(CAR, all));
}
