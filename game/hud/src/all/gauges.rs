//! What is on the screen while driving. Numbers here are units of the design: see `Grid`.

use super::lamps;
use super::revs::Revs;
use canvas::fixed;
use super::tyre::{self, Grip, Warmth};
use super::{Force, Hud};
use canvas::{faded, Align, Area, Canvas, Colour, Grid, DIAL_INNER};
pub(super) use canvas::{AMBER, CORNER, DARK, GREEN, INK, PANEL, QUIET, TRACK};
use math::clamp_finite;
use tb_types::{AxleInfo, Snapshot, SurfaceKind, Wheel, GRAVITY, KMH_PER_M_S, RPM_PER_RAD_S};

/// Linear, and only for what is worse than amber says.
pub(super) const RED: Colour = [1.0, 0.07, 0.04, 1.0];
/// A tyre that is too cold for its full grip. One that is too hot is amber.
pub(super) const BLUE: Colour = [0.12, 0.42, 1.0, 1.0];
/// What a wheel stands on, behind its picture.
const GRASS: Colour = [0.05, 0.36, 0.04, 1.0];
const GRAVEL: Colour = [0.55, 0.36, 0.14, 1.0];
const KERB_RED: Colour = [0.42, 0.03, 0.02, 1.0];

pub(super) const MARGIN: f64 = 24.0;
pub(super) const PAD: f64 = 20.0;
pub(super) const PANEL_WIDTH: f64 = 372.0;
pub(super) const PANEL_HEIGHT: f64 = 188.0;
/// Heights of capitals.
const SPEED: f64 = 72.0;
const GEAR: f64 = 44.0;
/// Below the gear, where there isn't more room.
const WORD: f64 = 8.0;
const VALUE: f64 = 13.0;
/// Length of a pedal's bar.
const PEDAL: f64 = 54.0;
pub(super) const LABEL: f64 = 11.0;
/// Of the frame rate's panel, at the top right.
pub(super) const RATE_HEIGHT: f64 = 24.0;

/// The narrowest window that has room for both panels at full size.
pub(super) const WIDTH: f64 = 2.0 * PANEL_WIDTH + 3.0 * MARGIN;

const KM_PER_MILE: f64 = 1.609344;

/// The outer ring of the g-meter, so that the inner one is 1 g.
const DIAL_G: f64 = 1.0 / DIAL_INNER;
/// A tyre's picture is full at this many times its load at rest.
const FULL_LOAD: f64 = 2.5;
/// How far the colour of the ground reaches out around a tyre, so that a full load doesn't hide it.
const FRAME: f64 = 3.0;
/// The slip bar is full at this many times the slip with the most force.
const FULL_SLIP: f64 = 2.0;
/// With less than this share of its tread, a tyre is due for a change.
const LITTLE_TREAD: f64 = 0.2;

/// A share of a bar: 0 if the value isn't finite.
pub(super) fn share(value: f64) -> f64 {
    clamp_finite(value, 0.0, 1.0)
}

/// What the car does with it.
pub(super) fn car(canvas: &mut Canvas<'_>, grid: &Grid, hud: &Hud, snapshot: &Snapshot) {
    panel(canvas, grid);
    tyres(canvas, grid, hud, snapshot);
    g_meter(canvas, grid, snapshot);
}

/// Lines along the inner edges of a place, so thick in pixels.
pub(super) fn frame(canvas: &mut Canvas<'_>, outer: Area, line: f64, colour: Colour) {
    let inner = Area { x: outer.x + line, y: outer.y + line, w: outer.w - 2.0 * line, h: outer.h - 2.0 * line };
    canvas.fill(Area { h: line, ..outer }, colour);
    canvas.fill(Area { y: inner.y + inner.h, h: line, ..outer }, colour);
    canvas.fill(Area { x: outer.x, w: line, ..inner }, colour);
    canvas.fill(Area { x: inner.x + inner.w, w: line, ..inner }, colour);
}

fn panel(canvas: &mut Canvas<'_>, grid: &Grid) {
    canvas.panel(grid.area(0.0, 0.0, PANEL_WIDTH, PANEL_HEIGHT), grid.scale * CORNER, PANEL);
}

/// What the driver does.
pub(super) fn driver(canvas: &mut Canvas<'_>, grid: &Grid, hud: &Hud, snapshot: &Snapshot) {
    panel(canvas, grid);
    rev_bar(canvas, grid, hud, snapshot);
    gear(canvas, grid, hud, snapshot);
    speed(canvas, grid, snapshot, hud.style.is_mph);
    lamps::draw(canvas, grid, &hud.lamps, snapshot);
    pedals(canvas, grid, snapshot);
    steering(canvas, grid, snapshot);
    if let Some(force) = &hud.force {
        push(canvas, grid, force);
    }
}

/// Of the engine's speed: white, amber from where to shift up, and red at the limiter.
pub(super) fn rev_colour(revs: &Revs, snapshot: &Snapshot) -> Colour {
    if revs.is_at_limiter(snapshot) {
        RED
    } else if revs.wants_shift(snapshot) {
        AMBER
    } else {
        INK
    }
}

/// The fill is dim below idle speed.
fn rev_bar(canvas: &mut Canvas<'_>, grid: &Grid, hud: &Hud, snapshot: &Snapshot) {
    let (x, y, width, height) = (PAD, PAD, PANEL_WIDTH - 2.0 * PAD, 14.0);
    let revs = &hud.revs;
    let at = |rpm: f64| width * share(rpm / revs.end);
    let limit = at(revs.limit);
    canvas.fill(grid.area(x, y, limit, height), TRACK);
    canvas.fill(grid.area(x + limit, y, width - limit, height), faded(RED, 0.45));

    let colour = rev_colour(revs, snapshot);
    let rpm = RPM_PER_RAD_S * snapshot.engine_speed;
    let now = at(rpm);
    let idle = at(revs.idle).min(now);
    canvas.fill(grid.area(x, y, idle, height), faded(colour, 0.4));
    canvas.fill(grid.area(x + idle, y, now - idle, height), colour);

    // Each thousand is a gap in the bar.
    let count = (revs.end / revs.step).round() as u32;
    for i in 0..count + 1 {
        let mark = x + at(i as f64 * revs.step);
        if i > 0 && i < count {
            let gap = grid.area(mark, y, 2.0, height);
            canvas.fill(Area { w: grid.line(2.0), ..gap }, faded(DARK, 0.75));
        }
        let colour = if i as f64 * revs.step >= revs.limit { RED } else { QUIET };
        let align = if i == 0 {
            Align::Left
        } else if i == count {
            Align::Right
        } else {
            Align::Centre
        };
        let thousands = fixed(i as f64 * revs.step / 1000.0, 0, 999.0);
        canvas.text(grid.across(mark), grid.down(y + height + 18.0), align, grid.scale * LABEL, &thousands, colour);
    }
}

/// The gear in, or during a shift the one to come, which is dim until it is in.
fn gear(canvas: &mut Canvas<'_>, grid: &Grid, hud: &Hud, snapshot: &Snapshot) {
    let place = grid.area(PAD, 70.0, SPEED, SPEED);
    let wants_shift = hud.revs.wants_shift(snapshot);
    let (back, front) = if hud.revs.is_at_limiter(snapshot) && wants_shift {
        (RED, INK)
    } else if wants_shift {
        (AMBER, DARK)
    } else if snapshot.next_gear != snapshot.gear {
        (TRACK, QUIET)
    } else {
        (TRACK, INK)
    };
    canvas.panel(place, grid.scale * 6.0, back);
    let name = gear_name(snapshot.next_gear);
    let middle = (place.x + 0.5 * place.w, place.y + 0.5 * place.h);
    canvas.text_across(middle.0, middle.1, Align::Centre, grid.scale * GEAR, &name, front);
    if hud.is_automatic {
        canvas.text(middle.0, grid.down(70.0 + SPEED - 4.0), Align::Centre, grid.scale * WORD, "AUTO", front);
    }
}

pub(super) fn gear_name(gear: i32) -> String {
    if gear < 0 {
        String::from("R")
    } else if gear == 0 {
        String::from("N")
    } else {
        fixed(gear as f64, 0, 99.0)
    }
}

/// How many there are in 1 m/s, and the name.
pub(super) fn unit_of_speed(is_mph: bool) -> (f64, &'static str) {
    if is_mph { (KMH_PER_M_S / KM_PER_MILE, "mph") } else { (KMH_PER_M_S, "km/h") }
}

/// The number and its unit.
pub(super) fn speed_text(snapshot: &Snapshot, is_mph: bool) -> (String, &'static str) {
    let (unit, name) = unit_of_speed(is_mph);
    (fixed(unit * snapshot.body.velocity.length(), 0, 999.0), name)
}

fn speed(canvas: &mut Canvas<'_>, grid: &Grid, snapshot: &Snapshot, is_mph: bool) {
    let (speed, name) = speed_text(snapshot, is_mph);
    let baseline = grid.down(70.0 + SPEED);
    canvas.text(grid.across(268.0), baseline, Align::Right, grid.scale * SPEED, &speed, INK);
    canvas.text(grid.across(272.0), baseline, Align::Left, grid.scale * LABEL, name, QUIET);
}

/// Brake and throttle, side by side as the pedals are.
fn pedals(canvas: &mut Canvas<'_>, grid: &Grid, snapshot: &Snapshot) {
    let control = &snapshot.control;
    for (x, value, name) in [(322.0, control.brake, "B"), (340.0, control.throttle, "T")] {
        canvas.fill(grid.area(x, 70.0, 12.0, PEDAL), TRACK);
        let height = PEDAL * share(value);
        canvas.fill(grid.area(x, 70.0 + PEDAL - height, 12.0, height), INK);
        canvas.text(grid.across(x + 6.0), grid.down(70.0 + SPEED), Align::Centre, grid.scale * LABEL, name, QUIET);
    }
}

/// From the middle, to the side where the wheel goes.
fn steering(canvas: &mut Canvas<'_>, grid: &Grid, snapshot: &Snapshot) {
    let (y, height, half) = (158.0, 10.0, 0.5 * PANEL_WIDTH - PAD);
    let middle = PAD + half;
    canvas.fill(grid.area(PAD, y, 2.0 * half, height), TRACK);
    let value = snapshot.control.steering;
    let (left, right) = (half * share(value), half * share(-value));
    canvas.fill(grid.area(middle - left, y, left + right, height), INK);
    let line = grid.line(2.0);
    let notch = grid.area(middle, y - 3.0, 2.0, height + 6.0);
    canvas.fill(Area { x: notch.x - (0.5 * line).floor(), w: line, ..notch }, QUIET);
}

/// The same for the force of the driver's steering wheel, thin and close below. It is red where the wheel can't do more.
fn push(canvas: &mut Canvas<'_>, grid: &Grid, force: &Force) {
    let (y, height, half) = (174.0, 5.0, 0.5 * PANEL_WIDTH - PAD);
    let middle = PAD + half;
    canvas.fill(grid.area(PAD, y, 2.0 * half, height), TRACK);
    let (left, right) = (half * share(force.share), half * share(-force.share));
    canvas.fill(grid.area(middle - left, y, left + right, height), if force.is_at_limit { RED } else { AMBER });
}

/// A tyre's temperature, and the colour that says whether that is right.
pub(super) fn temperature(wheel: &Wheel, axle: &AxleInfo) -> (String, Colour) {
    let colour = match tyre::warmth(wheel, axle) {
        Warmth::Cold => BLUE,
        Warmth::Right => INK,
        Warmth::Hot => AMBER,
    };
    (fixed(wheel.tread_temperature, 0, 999.0), colour)
}

/// Seen from above, so the front wheels are at the top. Each picture fills with the load, and a thin line across it is
/// the load at rest. The bar beside it is the slip, and its mark is where the tyre gives the most force. Beside the
/// asphalt, the picture's back shows what the wheel stands on, and a word says it. On the other side are the tread that
/// is left, as a thin bar, and its temperature.
fn tyres(canvas: &mut Canvas<'_>, grid: &Grid, hud: &Hud, snapshot: &Snapshot) {
    let (width, height) = (24.0, 64.0);
    for number in 0..4 {
        let (wheel, axle) = (&snapshot.wheels[number], hud.car.axle_of(number));
        let is_left = number % 2 == 0;
        let y = if number < 2 { PAD } else { PANEL_HEIGHT - PAD - height };
        let speed = snapshot.body.velocity.length();
        let (colour, word) = match tyre::grip(wheel, speed, axle.wheel_radius) {
            Grip::Calm => (INK, ""),
            Grip::Near => (AMBER, "LIMIT"),
            Grip::Sliding => (RED, "SLIDE"),
            Grip::Locked => (RED, "LOCK"),
        };

        // Mirrored about the car's middle: text, tread, tyre, slip.
        let (tread, tile, bar) = if is_left { (70.0, 78.0, 106.0) } else { (161.0, 132.0, 122.0) };
        let place = grid.area(tile, y, width, height);
        let framed = grid.area(tile - FRAME, y - FRAME, width + 2.0 * FRAME, height + 2.0 * FRAME);
        let ground = if wheel.is_touching() { wheel.surface } else { SurfaceKind::Asphalt };
        let below = match ground {
            SurfaceKind::Asphalt => {
                canvas.panel(place, grid.scale * 5.0, TRACK);
                ""
            }
            SurfaceKind::RunOff => {
                canvas.panel(place, grid.scale * 5.0, TRACK);
                "OFF"
            }
            SurfaceKind::Kerb => {
                kerb(canvas, grid, tile - FRAME, y - FRAME, width + 2.0 * FRAME, height + 2.0 * FRAME);
                "KERB"
            }
            SurfaceKind::Grass => {
                canvas.panel(framed, grid.scale * 7.0, GRASS);
                "GRASS"
            }
            SurfaceKind::Gravel => {
                canvas.panel(framed, grid.scale * 7.0, GRAVEL);
                "GRAVEL"
            }
        };
        let full = height * share(wheel.load / (FULL_LOAD * axle.load_at_rest));
        canvas.panel(grid.area(tile, y + height - full, width, full), grid.scale * 5.0, colour);
        let rest = grid.area(tile, y + height * (1.0 - 1.0 / FULL_LOAD), width, 2.0);
        canvas.fill(Area { h: grid.line(1.0), ..rest }, faded(DARK, 0.8));

        canvas.fill(grid.area(bar, y, 6.0, height), TRACK);
        let slid = height * share(wheel.grip_used / FULL_SLIP);
        canvas.fill(grid.area(bar, y + height - slid, 6.0, slid), colour);
        let peak = grid.area(bar, y + height * (1.0 - 1.0 / FULL_SLIP), 6.0, 2.0);
        canvas.fill(Area { h: grid.line(2.0), ..peak }, QUIET);

        let left = height * share(1.0 - wheel.wear);
        canvas.fill(grid.area(tread, y, 3.0, height), if left > 0.0 { TRACK } else { RED });
        let rubber = if left < LITTLE_TREAD * height { AMBER } else { QUIET };
        canvas.fill(grid.area(tread, y + height - left, 3.0, left), rubber);

        let (x, align) = if is_left { (66.0, Align::Right) } else { (168.0, Align::Left) };
        let x = grid.across(x);
        let (degrees, warmth) = temperature(wheel, axle);
        canvas.text(x, grid.down(y + 0.5 * height), align, grid.scale * VALUE, &degrees, warmth);
        canvas.text(x, grid.down(y + 0.5 * height + 18.0), align, grid.scale * LABEL, word, colour);
        canvas.text(x, grid.down(y + 0.5 * height - 21.0), align, grid.scale * LABEL, below, QUIET);
    }
}

/// White and red stripes. The corners are white.
fn kerb(canvas: &mut Canvas<'_>, grid: &Grid, x: f64, y: f64, width: f64, height: f64) {
    canvas.panel(grid.area(x, y, width, height), grid.scale * 7.0, faded(INK, 0.45));
    let stripe = height / 7.0;
    for i in 0..3 {
        let top = y + (2 * i + 1) as f64 * stripe;
        canvas.fill(grid.area(x, top, width, stripe), KERB_RED);
    }
}

/// The dot goes where the car is pushed: up under power, down under braking, and left in a left turn. That is what the
/// tyres do to the car, as an accelerometer in the body shows it. So on level ground, gravity isn't in it, apart from
/// the little that comes in as the body leans and dives.
fn g_meter(canvas: &mut Canvas<'_>, grid: &Grid, snapshot: &Snapshot) {
    let acceleration = snapshot.acceleration;
    let (forward, left) = (acceleration.x / GRAVITY, acceleration.y / GRAVITY);
    let size = (forward * forward + left * left).sqrt();
    let (x, y) = (grid.across(292.0), grid.down(PAD + 58.0));
    let radius = canvas.dial(x, y, grid.scale * 58.0, faded(INK, 0.6));
    if size.is_finite() {
        // One beyond the edge stays on it.
        let reach = radius / DIAL_G.max(size);
        canvas.disc((x - reach * left).round(), (y - reach * forward).round(), (grid.scale * 6.0).round().max(2.0), INK);
    }
    let text = fixed(size, 2, 9.99);
    let (value, unit) = (grid.scale * VALUE, grid.scale * LABEL);
    let baseline = grid.down(PANEL_HEIGHT - PAD);
    let gap = grid.line(2.0);
    let width = canvas.measure(&text, value) + gap + canvas.measure("g", unit);
    let start = (x - 0.5 * width).round();
    let middle = start + canvas.measure(&text, value) + gap;
    canvas.text(start, baseline, Align::Left, value, &text, INK);
    canvas.text(middle, baseline, Align::Left, unit, "g", QUIET);
}

pub(super) fn frame_rate(canvas: &mut Canvas<'_>, frames_per_second: f64, scale: f64) {
    let text = fixed(frames_per_second, 0, 9999.0);
    let capital = scale * LABEL;
    let (number, unit) = (canvas.measure(&text, capital), canvas.measure(" fps", capital));
    let (height, pad) = ((scale * RATE_HEIGHT).round(), (scale * 8.0).round());
    let right = canvas.window().w - (scale * MARGIN).round();
    let top = (scale * MARGIN).round();
    let width = number + unit + 2.0 * pad;
    canvas.panel(Area { x: right - width, y: top, w: width, h: height }, scale * 6.0, PANEL);
    let middle = top + 0.5 * height;
    canvas.text_across(right - pad - unit, middle, Align::Right, capital, &text, INK);
    canvas.text_across(right - pad, middle, Align::Right, capital, " fps", QUIET);
}
