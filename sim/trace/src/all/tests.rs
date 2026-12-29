//! A made-up drive whose every moment is known: laps of a circle, with a wall, jumps and changes of gear.

mod damage;
mod paths;

use math::{vec3, Quat, UP};
use std::f64::consts::TAU;
use tb_types::{Aids, Blow, Body, Lap, Ribs, SurfaceKind, TrackPoint, DT};

use super::block::Table;
use super::channels::{visit, Channel, Visitor};
use super::*;

pub(super) const RADIUS: f64 = 100.0;
/// In m/s. A lap takes 15.708 s.
pub(super) const SPEED: f64 = 40.0;
pub(super) const LENGTH: f64 = TAU * RADIUS;

/// Xorshift, so that each run is the same.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 8) % end as u64) as usize
    }
}

/// The car after so many ticks. It begins 50 m before the line, and each lap begins at the first tick after it.
pub(super) fn car(time: u64) -> Sample {
    let way = SPEED * time as f64 * DT - 50.0;
    let laps = (way / LENGTH).floor();
    let distance = way - laps * LENGTH;
    let angle = way / RADIUS;
    let (s, c) = (elementary_sin(angle), elementary_sin(angle + 0.25 * TAU));
    let mut sample = Sample { time, ..Sample::NOTHING };
    let snapshot = &mut sample.snapshot;
    snapshot.tick = time;
    snapshot.body = Body {
        position: vec3(RADIUS * s, RADIUS * (1.0 - c), 0.5),
        velocity: vec3(SPEED * c, SPEED * s, 0.0),
        orientation: Quat::about(UP, angle),
        angular_velocity: vec3(0.0, 0.0, SPEED / RADIUS),
    };
    for i in 0..4 {
        // More than half a turn between two samples.
        let spin = SPEED / 0.2;
        let turned = spin * time as f64 * DT;
        snapshot.wheels[i].spin = spin;
        snapshot.wheels[i].angle = turned - TAU * (turned / TAU).floor();
        snapshot.wheels[i].load = 3000.0 + i as f64;
        snapshot.wheels[i].tread_temperature = 40.0 + i as f64 + time as f64 * DT;
        snapshot.wheels[i].wear = 1e-5 * time as f64 * DT;
        snapshot.wheels[i].condition = 1.0 - 1e-4 * time as f64 * DT;
        snapshot.wheels[i].ribs = Ribs { height: 2e-3 * i as f64, rate: 80.0 + 0.5 * time as f64 * DT };
    }
    snapshot.wheels[2].surface = if time % 3000 < 1500 { SurfaceKind::Kerb } else { SurfaceKind::Gravel };
    snapshot.engine_speed = 300.0;
    snapshot.gear = 1 + (time / 2000 % 5) as i32;
    snapshot.next_gear = snapshot.gear;
    snapshot.control.shift_up = 4_000_000_000 + (time / 2000) as u32;
    snapshot.control.aids = Aids { has_abs: true, has_traction_control: false };
    snapshot.place = Some(TrackPoint { distance, offset: -1.5 });
    snapshot.last_blow = if time >= 7777 { Some(Blow { tick: 7777, speed: 3.0 }) } else { None };
    sample.lap = if laps < 0.0 {
        Lap::Out
    } else {
        // The tick in which the lap began.
        let begin = ((laps * LENGTH + 50.0) / (SPEED * DT)).ceil() as u64;
        Lap::Timed { ticks: time - begin.min(time), sector: if distance < 300.0 { 0 } else { 1 }, is_valid: true }
    };
    sample.is_automatic = true;
    sample
}

/// `math` doesn't hand on the one of `elementary`, and a turn has it.
fn elementary_sin(angle: f64) -> f64 {
    2.0 * Quat::about(UP, angle).z * Quat::about(UP, angle).w
}

/// Those between two times, as the game keeps them.
pub(super) fn path(from: u64, to: u64) -> Path {
    let mut recorder = Recorder::new();
    record(&mut recorder, from, to);
    recorder.path().unwrap()
}

pub(super) fn record(recorder: &mut Recorder, from: u64, to: u64) {
    let mut sampler = Sampler::new(EVERY);
    let mut keep = |sample: &Sample, is_jump: bool| recorder.push(sample, is_jump);
    for time in from..to + 1 {
        sampler.tick(&car(time), &mut keep);
    }
    sampler.finish(&mut keep);
}

/// The path is where the car was, within the steps of the channels and what a blend may cost.
pub(super) fn is_close(a: &Sample, b: &Sample) -> bool {
    let (one, other) = (&a.snapshot, &b.snapshot);
    let turned = one.body.orientation.inverse().times(other.body.orientation);
    let wheel = |i: usize| {
        let (a, b) = (&one.wheels[i], &other.wheels[i]);
        math::wrap_half(a.angle - b.angle).abs() < 0.01
            && (a.load - b.load).abs() <= 2.5
            && (a.tread_temperature - b.tread_temperature).abs() < 0.051
            && (a.wear - b.wear).abs() < 5.1e-5
            && (a.condition - b.condition).abs() < 5.1e-4
            && (a.ribs.height - b.ribs.height).abs() < 5.1e-5
            && (a.ribs.rate - b.ribs.rate).abs() < 0.051
    };
    let is_same_place = match (one.place, other.place) {
        (Some(a), Some(b)) => (a.distance - b.distance).abs() < 0.01 && (a.offset - b.offset).abs() < 0.001,
        (None, None) => true,
        _ => false,
    };
    a.time == b.time
        && one.tick == other.tick
        && (one.body.position - other.body.position).length() < 2e-4
        && vec3(turned.x, turned.y, turned.z).length() < 5e-5
        && (one.body.velocity - other.body.velocity).length() < 0.01
        && wheel(0)
        && wheel(1)
        && wheel(2)
        && wheel(3)
        && is_same_place
        && a.lap == b.lap
        && a.is_automatic == b.is_automatic
        && one.last_blow == other.last_blow
        && one.control.aids == other.control.aids
}

/// A file names its columns, so two names that change places give a wrong path without any error.
#[test]
fn a_wheels_columns_keep_their_names() {
    let names = Table::own().names;
    let of_first: Vec<&str> = names.iter().filter_map(|name| name.strip_prefix("wheel0.")).collect();
    assert!(of_first.starts_with(&["centre.x", "centre.y", "centre.z", "steer", "lean", "angle", "spin", "load"]));
    let last = ["tread_temperature", "wear", "condition", "ribs.height", "ribs.rate", "bumps", "surface", "brake_cap"];
    assert!(of_first.ends_with(&last));
    // The value of each is where its name is.
    let mut sample = Sample::NOTHING;
    sample.snapshot.wheels[0].ribs = Ribs { height: 0.003, rate: 80.0 };
    let mut finder = Finder { found: Vec::new() };
    visit(&mut sample, &mut finder);
    assert!(finder.found == [("ribs.height", 0.003), ("ribs.rate", 80.0)]);
}

struct Finder {
    found: Vec<(&'static str, f64)>,
}

impl Visitor for Finder {
    fn number(&mut self, channel: Channel, value: &mut f64) {
        if channel.wheel == Some(0) && channel.name.starts_with("ribs") {
            self.found.push((channel.name, *value));
        }
    }
}
