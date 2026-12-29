//! The numbers that a sample is made of. One function names them all, for writing, reading and listing alike.

use math::{Quat, Vec3};
use std::f64::consts::TAU;
use tb_types::{
    Aids, AidsReport, Blow, Body, ControlInput, Fault, Lap, Ribs, Snapshot, SurfaceKind, TrackPoint, Wheel,
};

use super::Sample;

/// One number of a sample.
#[derive(Clone, Copy, Debug)]
pub(super) struct Channel {
    /// `None` for what the car has once.
    pub(super) wheel: Option<usize>,
    pub(super) name: &'static str,
    /// It is stored in whole multiples of this.
    pub(super) step: f64,
    /// Any number out of a file is held to this range.
    pub(super) low: f64,
    pub(super) high: f64,
}

impl Channel {
    /// Its name in a file, such as `wheel2.load`.
    pub(super) fn full_name(&self) -> String {
        match self.wheel {
            Some(wheel) => format!("wheel{wheel}.{}", self.name),
            None => String::from(self.name),
        }
    }
}

pub(super) trait Visitor {
    /// Looks at the number, or puts another one there.
    fn number(&mut self, channel: Channel, value: &mut f64);
}

/// Without these there is no path.
pub(super) const REQUIRED: [&str; 7] = [
    "body.position.x",
    "body.position.y",
    "body.position.z",
    "body.orientation.w",
    "body.orientation.x",
    "body.orientation.y",
    "body.orientation.z",
];

/// The greatest whole number that a float holds with all below it, near enough.
const WHOLE: f64 = 9e15;

/// Shows the visitor every number, always in the same order. `sample.time` isn't one of them, and has to be right.
pub(super) fn visit(sample: &mut Sample, to: &mut impl Visitor) {
    // Each struct is taken apart field by field, so that a new field can't be forgotten.
    let Sample { time, snapshot, lap, is_automatic } = sample;
    let Snapshot {
        tick,
        // It is made anew by whoever reads.
        epoch: _,
        fault,
        body,
        acceleration,
        wheels,
        engine_speed,
        engine_torque,
        is_stalled,
        gear,
        next_gear,
        control,
        aids,
        rack_force,
        place,
        last_blow,
        // It counts for one tick, and a path has only some of them.
        wall_speed: _,
    } = snapshot;
    since(to, "tick", *time, tick);
    fault_of(to, fault);
    let Body { position, velocity, orientation, angular_velocity } = body;
    vector(to, None, ["body.position.x", "body.position.y", "body.position.z"], 1e-4, 1e6, position);
    vector(to, None, ["body.velocity.x", "body.velocity.y", "body.velocity.z"], 2e-3, 1e3, velocity);
    turn(to, orientation);
    vector(to, None, ["body.turning.x", "body.turning.y", "body.turning.z"], 1e-3, 1e3, angular_velocity);
    vector(to, None, ["acceleration.x", "acceleration.y", "acceleration.z"], 1e-2, 1e5, acceleration);
    for i in 0..4 {
        wheel(to, i, &mut wheels[i]);
    }
    one(to, "engine_speed", 0.2, 0.0, 1e4, engine_speed);
    one(to, "engine_torque", 0.5, -1e5, 1e5, engine_torque);
    flag(to, "is_stalled", is_stalled);
    small(to, "gear", gear);
    small(to, "next_gear", next_gear);
    control_of(to, control);
    aids_of(to, aids);
    one(to, "rack_force", 2.0, -1e6, 1e6, rack_force);
    place_of(to, place);
    blow_of(to, last_blow);
    lap_of(to, *time, lap);
    flag(to, "is_automatic", is_automatic);
}

fn one(to: &mut impl Visitor, name: &'static str, step: f64, low: f64, high: f64, value: &mut f64) {
    to.number(Channel { wheel: None, name, step, low, high }, value);
}

fn vector(
    to: &mut impl Visitor,
    wheel: Option<usize>,
    names: [&'static str; 3],
    step: f64,
    most: f64,
    value: &mut Vec3,
) {
    let Vec3 { x, y, z } = value;
    to.number(Channel { wheel, name: names[0], step, low: -most, high: most }, x);
    to.number(Channel { wheel, name: names[1], step, low: -most, high: most }, y);
    to.number(Channel { wheel, name: names[2], step, low: -most, high: most }, z);
}

fn turn(to: &mut impl Visitor, value: &mut Quat) {
    const STEP: f64 = 1.0 / 32768.0;
    let Quat { w, x, y, z } = value;
    one(to, "body.orientation.w", STEP, -1.0, 1.0, w);
    one(to, "body.orientation.x", STEP, -1.0, 1.0, x);
    one(to, "body.orientation.y", STEP, -1.0, 1.0, y);
    one(to, "body.orientation.z", STEP, -1.0, 1.0, z);
}

fn wheel(to: &mut impl Visitor, i: usize, wheel: &mut Wheel) {
    let Wheel {
        centre,
        steer,
        lean,
        angle,
        spin,
        load,
        slip_ratio,
        slip_tangent,
        grip_used,
        tread_temperature,
        wear,
        condition,
        surface,
        ribs: Ribs { height, rate },
        bumps,
    } = wheel;
    vector(to, Some(i), ["centre.x", "centre.y", "centre.z"], 1e-4, 10.0, centre);
    let mut number = |name: &'static str, step: f64, low: f64, high: f64, value: &mut f64| {
        to.number(Channel { wheel: Some(i), name, step, low, high }, value);
    };
    number("steer", 2e-4, -2.0, 2.0, steer);
    number("lean", 2e-4, -2.0, 2.0, lean);
    number("angle", 2e-3, 0.0, TAU, angle);
    number("spin", 2e-2, -1e4, 1e4, spin);
    number("load", 5.0, 0.0, 1e6, load);
    number("slip_ratio", 2e-3, -100.0, 100.0, slip_ratio);
    number("slip_tangent", 2e-3, -100.0, 100.0, slip_tangent);
    number("grip_used", 5e-3, 0.0, 100.0, grip_used);
    number("tread_temperature", 0.1, -273.0, 2000.0, tread_temperature);
    number("wear", 1e-4, 0.0, 1.0, wear);
    number("condition", 1e-3, 0.0, 1.0, condition);
    number("ribs.height", 1e-4, 0.0, 1.0, height);
    number("ribs.rate", 0.1, 0.0, 1e5, rate);
    number("bumps", 1e-2, 0.0, 1.0, bumps);
    let mut kind = match surface {
        SurfaceKind::Asphalt => 0.0,
        SurfaceKind::Kerb => 1.0,
        SurfaceKind::Grass => 2.0,
        SurfaceKind::Gravel => 3.0,
        SurfaceKind::RunOff => 4.0,
    };
    number("surface", 1.0, 0.0, 255.0, &mut kind);
    *surface = match kind as u32 {
        1 => SurfaceKind::Kerb,
        2 => SurfaceKind::Grass,
        3 => SurfaceKind::Gravel,
        4 => SurfaceKind::RunOff,
        // One that this version doesn't know is most likely a road too.
        _ => SurfaceKind::Asphalt,
    };
}

fn control_of(to: &mut impl Visitor, control: &mut ControlInput) {
    let ControlInput { steering, throttle, brake, shift_up, shift_down, aids } = control;
    one(to, "control.steering", 1e-3, -1.0, 1.0, steering);
    one(to, "control.throttle", 2e-3, 0.0, 1.0, throttle);
    one(to, "control.brake", 2e-3, 0.0, 1.0, brake);
    counter(to, "control.shift_up", shift_up);
    counter(to, "control.shift_down", shift_down);
    let Aids { has_abs, has_traction_control } = aids;
    flag(to, "control.has_abs", has_abs);
    flag(to, "control.has_traction_control", has_traction_control);
}

fn aids_of(to: &mut impl Visitor, aids: &mut AidsReport) {
    let AidsReport { brakes, throttle, reference_speed } = aids;
    for i in 0..4 {
        let channel = Channel { wheel: Some(i), name: "brake_cap", step: 1e-2, low: 0.0, high: 1.0 };
        to.number(channel, &mut brakes[i]);
    }
    one(to, "throttle_cap", 1e-2, 0.0, 1.0, throttle);
    one(to, "reference_speed", 2e-2, -1e3, 1e3, reference_speed);
}

fn fault_of(to: &mut impl Visitor, fault: &mut Option<Fault>) {
    let mut kind = match fault {
        None => 0.0,
        Some(Fault::NotFinite) => 1.0,
        Some(Fault::OutOfRange) => 2.0,
    };
    one(to, "fault", 1.0, 0.0, 255.0, &mut kind);
    *fault = match kind as u32 {
        0 => None,
        2 => Some(Fault::OutOfRange),
        _ => Some(Fault::NotFinite),
    };
}

fn place_of(to: &mut impl Visitor, place: &mut Option<TrackPoint>) {
    let mut has_place = place.is_some();
    let mut point = place.unwrap_or(TrackPoint { distance: 0.0, offset: 0.0 });
    flag(to, "has_place", &mut has_place);
    let TrackPoint { distance, offset } = &mut point;
    one(to, "place.distance", 1e-3, 0.0, 1e6, distance);
    one(to, "place.offset", 1e-3, -1e6, 1e6, offset);
    *place = if has_place { Some(point) } else { None };
}

fn blow_of(to: &mut impl Visitor, blow: &mut Option<Blow>) {
    let mut has_blow = blow.is_some();
    let mut last = blow.unwrap_or(Blow { tick: 0, speed: 0.0 });
    flag(to, "has_blow", &mut has_blow);
    let Blow { tick, speed } = &mut last;
    let mut number = *tick as f64;
    one(to, "blow.tick", 1.0, 0.0, WHOLE, &mut number);
    *tick = number as u64;
    one(to, "blow.speed", 5e-2, 0.0, 1e3, speed);
    *blow = if has_blow { Some(last) } else { None };
}

fn lap_of(to: &mut impl Visitor, time: u64, lap: &mut Lap) {
    let (mut kind, mut ticks, mut sector, mut is_valid) = match *lap {
        Lap::None => (0.0, 0, 0, false),
        Lap::Out => (1.0, 0, 0, false),
        Lap::Timed { ticks, sector, is_valid } => (2.0, ticks, sector, is_valid),
    };
    let is_timed = kind == 2.0;
    one(to, "lap", 1.0, 0.0, 255.0, &mut kind);
    // Without a lap it stays as it is, so that the column is one number.
    if !is_timed {
        ticks = time;
    }
    since(to, "lap.ticks", time, &mut ticks);
    counter(to, "lap.sector", &mut sector);
    flag(to, "lap.is_valid", &mut is_valid);
    *lap = match kind as u32 {
        1 => Lap::Out,
        2 => Lap::Timed { ticks, sector, is_valid },
        _ => Lap::None,
    };
}

/// A count of ticks that goes on with the time. What is stored is how far it is ahead, which stays the same.
fn since(to: &mut impl Visitor, name: &'static str, time: u64, ticks: &mut u64) {
    let mut ahead = *ticks as f64 - time as f64;
    one(to, name, 1.0, -WHOLE, WHOLE, &mut ahead);
    // Below 0 becomes 0.
    *ticks = (time as f64 + ahead) as u64;
}

fn flag(to: &mut impl Visitor, name: &'static str, value: &mut bool) {
    let mut number = if *value { 1.0 } else { 0.0 };
    one(to, name, 1.0, 0.0, 1.0, &mut number);
    *value = number > 0.5;
}

fn small(to: &mut impl Visitor, name: &'static str, value: &mut i32) {
    let mut number = *value as f64;
    one(to, name, 1.0, -1.0, 30.0, &mut number);
    *value = number as i32;
}

fn counter(to: &mut impl Visitor, name: &'static str, value: &mut u32) {
    let mut number = *value as f64;
    one(to, name, 1.0, 0.0, u32::MAX as f64, &mut number);
    *value = number as u32;
}
