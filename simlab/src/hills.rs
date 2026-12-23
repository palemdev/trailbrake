//! Where the control unit of ABS and traction control may take one thing for another: a slope or turned wheels for loose
//! ground, a hump for speed, and a slope on which the car stands for a push.

use crate::aided::{DAMP, DRY, GRASS, GRAVEL, Patch, Trip, pedals};
use crate::drive::{Driver, rolling, speed, standing_on, yaw_rate};
use crate::estimate::KMH;
use crate::report::Report;
use math::{UP, Vec3, clamp, vec3};
use sim::Car;
use tb_types::{Aids, DT, Ground, Road, Segment, Surface};

const NEARLY: f64 = 10.0 * KMH;

pub fn hills(car: &Car, report: &mut Report) {
    turns(car, report);
    slopes(car, report);
    changing_slopes(car, report);
    humps(car, report);
    parked(car, report);
}

/// Where a full stick puts the front wheels at this speed, as a share of the lock. `game/input` has the numbers.
fn full_stick(car: &Car, speed: f64) -> f64 {
    let info = sim::info(car);
    let speed = speed.max(2.0);
    let understeer = 0.86 * info.front.peak_slip_tangent - 0.438 * info.rear.peak_slip_tangent;
    clamp((info.wheelbase() * 9.4 / (speed * speed) + understeer + 0.3 * 9.4 / speed) / info.steering_lock, 0.0, 1.0)
}

/// Asphalt is firm, however far the front wheels are turned.
fn turns(car: &Car, report: &mut Report) {
    report.title("hills: a full stick on even ground, and then a full pedal");
    for (name, surface, kmh) in [
        ("asphalt, 40 km/h", DRY, 40.0),
        ("asphalt, 60 km/h", DRY, 60.0),
        ("damp asphalt, 40 km/h", DAMP, 40.0),
        ("damp asphalt, 60 km/h", DAMP, 60.0),
    ] {
        let begun = || {
            let driver = Driver::new(car);
            let mut trip = Trip::new(car, Patch::of(surface), rolling(car, kmh * KMH, 2), Aids::ALL);
            trip.go_on(2.5, |trip| {
                let hand = full_stick(car, trip.speed()) * (trip.seconds / 0.3).min(1.0);
                pedals(hand, driver.hold(&trip.state, kmh * KMH), 0.0)
            });
            trip.look_anew();
            trip
        };
        let mut trip = begun();
        report.at_most(&format!("{name}: looseness of the ground"), trip.state.aids.looseness, 0.1, "");
        trip.go_on(5.5, |trip| pedals(full_stick(car, trip.speed()), 1.0, 0.0));
        report.at_most("  full throttle: slides", trip.slid, 10.0, "deg");
        let mut trip = begun();
        let (mut turned, mut loose) = (0.0, 0.0_f64);
        while trip.speed() > NEARLY && trip.step(pedals(full_stick(car, trip.speed()), 0.0, 1.0)) {
            turned += yaw_rate(&trip.state).to_degrees() * DT;
            loose = loose.max(trip.state.aids.looseness);
        }
        report.note(&format!("  full brakes: {:.1} m, and turns {turned:.0} deg", trip.distance));
        report.at_most("  full brakes: looseness of the ground", loose, 0.3, "");
    }
}

/// From a slope of `from` to one of `to`, over `length` from x = 0 on.
#[derive(Clone, Copy)]
struct Hill {
    from: f64,
    to: f64,
    length: f64,
    surface: Surface,
}

impl Road for Hill {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let x = clamp(point.x, 0.0, self.length);
        let slope = self.from + (self.to - self.from) * x / self.length;
        let height = self.from * x + 0.5 * (slope - self.from) * x + slope * (point.x - x);
        let normal = vec3(-slope, 0.0, 1.0).normalized_or(UP);
        let on = vec3(point.x, point.y, height);
        Ground { point: point - normal * (point - on).dot(normal), normal, surface: self.surface }
    }
}

/// Metres with this pedal, pressed 5 m before the slope changes.
fn stop(car: &Car, hill: Hill, kmh: f64, pedal: f64, aids: Aids) -> f64 {
    const BEFORE: f64 = 75.0;
    let normal = vec3(-hill.from, 0.0, 1.0).normalized_or(UP);
    let standing = standing_on(car, normal).chassis;
    let mut state = rolling(car, kmh * KMH, if kmh > 120.0 { 5 } else { 3 });
    state.chassis.position = standing.position - vec3(BEFORE, 0.0, BEFORE * hill.from);
    state.chassis.orientation = standing.orientation;
    state.chassis.velocity = standing.orientation.rotate(state.chassis.velocity);
    let driver = Driver::new(car);
    let mut trip = Trip::new(car, hill, state, aids);
    while trip.state.chassis.position.x < -5.0 && trip.step(pedals(0.0, driver.hold(&trip.state, kmh * KMH), 0.0)) {}
    trip.look_anew();
    trip.brake_to(NEARLY, |_| pedals(0.0, 0.0, pedal));
    if trip.has_fault { f64::NAN } else { trip.distance }
}

fn slopes(car: &Car, report: &mut Report) {
    report.title("hills: a slope isn't loose ground, nor the other way round");
    for (name, surface, slope, limit) in [
        ("asphalt, 15% uphill", DRY, 0.15, 29.5),
        ("asphalt, 20% uphill", DRY, 0.20, 28.5),
        ("gravel, 15% downhill", GRAVEL, -0.15, 55.0),
    ] {
        let hill = Hill { from: slope, to: slope, length: 1.0, surface };
        report.note(&format!("{name}: {:.1} m with locked wheels", stop(car, hill, 100.0, 1.0, Aids::NONE)));
        report.at_most(name, stop(car, hill, 100.0, 1.0, Aids::ALL), limit, "m");
    }
    for slope in [0.15, 0.20] {
        let normal = vec3(-slope, 0.0, 1.0).normalized_or(UP);
        let launch = |aids: Aids| {
            let mut trip = Trip::new(car, Patch { normal, ..Patch::of(DAMP) }, standing_on(car, normal), aids);
            let mut driver = Driver::new(car);
            while speed(&trip.state) < 50.0 * KMH && trip.seconds < 30.0 {
                driver.shift_up_if_due(&trip.state);
                if !trip.step(driver.input(0.0, 1.0, 0.0)) {
                    return f64::NAN;
                }
            }
            trip.seconds
        };
        let name = format!("damp asphalt, {:.0}% uphill, to 50 km/h", 100.0 * slope);
        report.at_most(&name, launch(Aids::ALL), launch(Aids::NONE), "s");
    }
}

fn changing_slopes(car: &Car, report: &mut Report) {
    report.title("hills: the slope changes while the car brakes from 160 km/h, against locked wheels");
    for (name, surface, from, to, length) in [
        ("asphalt, level to 8% uphill", DRY, 0.0, 0.08, 60.0),
        ("asphalt, 5% down to 5% up", DRY, -0.05, 0.05, 60.0),
        ("asphalt, 8% down to 8% up", DRY, -0.08, 0.08, 100.0),
        ("grass, 5% down to 5% up", GRASS, -0.05, 0.05, 60.0),
    ] {
        let hill = Hill { from, to, length, surface };
        for pedal in [0.3, 1.0] {
            let share = stop(car, hill, 160.0, pedal, Aids::ALL) / stop(car, hill, 160.0, pedal, Aids::NONE);
            report.at_most(&format!("{name}, {pedal:.1} of the pedal"), share, 1.03, "times");
        }
    }
}

/// 1 m long and 6 cm high, 15 m from the start.
struct Hump {
    is_there: bool,
}

impl Road for Hump {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let is_on = self.is_there && point.x > 15.0 && point.x < 16.0;
        Ground { point: vec3(point.x, point.y, if is_on { 0.06 } else { 0.0 }), normal: UP, surface: DRY }
    }
}

/// If it knew the true speed, ABS would lose 2.1 m from 100 km/h.
fn humps(car: &Car, report: &mut Report) {
    report.title("hills: a full pedal over one hump, against even ground");
    for (kmh, limit) in [(100.0, 4.0), (140.0, 5.0)] {
        let stop = |is_there: bool| {
            let mut trip = Trip::new(car, Hump { is_there }, rolling(car, kmh * KMH, 3), Aids::ALL);
            trip.brake_to(NEARLY, |_| pedals(0.0, 0.0, 1.0));
            trip.distance
        };
        report.at_most(&format!("from {kmh:.0} km/h: lost to the hump"), stop(true) - stop(false), limit, "m");
    }
}

fn parked(car: &Car, report: &mut Report) {
    report.title("hills: 30 s on the brake, with the nose up a slope of 25%");
    let normal = vec3(-0.25, 0.0, 1.0).normalized_or(UP);
    let mut trip = Trip::new(car, Patch { normal, ..Patch::of(DRY) }, standing_on(car, normal), Aids::ALL);
    trip.go_on(1.0, |_| pedals(0.0, 0.0, 1.0));
    let rest = trip.state.chassis.position;
    trip.go_on(31.0, |_| pedals(0.0, 0.0, 1.0));
    report.at_most("creeps", (trip.state.chassis.position - rest).length(), 0.01, "m");
    report.at_most("the control unit's speed", trip.state.aids.forward.abs(), 0.5, "m/s");
}
