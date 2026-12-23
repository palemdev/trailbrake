//! Traction control: full throttle from rest and out of corners, with the bare car beside it.

use crate::aided::{DAMP, DRY, GRASS, GRAVEL, Patch, Trip, pedals};
use crate::drive::{Driver, rolling, speed, yaw_rate};
use crate::estimate::KMH;
use crate::report::Report;
use math::clamp;
use sim::Car;
use tb_types::{Aids, ControlInput, DT, Surface};

const CONTROLLED: Aids = Aids { has_abs: false, has_traction_control: true };

pub fn traction(car: &Car, report: &mut Report) {
    launches(car, report);
    corners(car, report);
    others(car, report);
}

/// Seconds from rest to `kmh` with the foot down.
fn launch(car: &Car, surface: Surface, kmh: f64, aids: Aids, tick: f64) -> f64 {
    let mut trip = Trip::new(car, Patch::of(surface), sim::initial(car), aids);
    trip.tick = tick;
    let mut driver = Driver::new(car);
    while speed(&trip.state) < kmh * KMH && trip.seconds < 40.0 {
        driver.shift_up_if_due(&trip.state);
        if !trip.step(driver.input(0.0, 1.0, 0.0)) {
            return f64::NAN;
        }
    }
    trip.seconds
}

fn launches(car: &Car, report: &mut Report) {
    report.title("traction: full throttle from rest");
    let cases = [
        ("asphalt, to 100 km/h", DRY, 100.0, 5.8, 0.1),
        ("damp asphalt, to 100 km/h", DAMP, 100.0, 6.7, 0.0),
        ("grass, to 60 km/h", GRASS, 60.0, 9.5, 0.0),
        ("gravel, to 30 km/h", GRAVEL, 30.0, 6.4, 0.0),
    ];
    let mut most = 0.0_f64;
    for (name, surface, kmh, limit, slower) in cases {
        let bare = launch(car, surface, kmh, Aids::NONE, DT);
        let aided = launch(car, surface, kmh, CONTROLLED, DT);
        report.note(&format!("{name}: {bare:.2} s without it"));
        report.of("Traction control").at_most(name, aided, (bare + slower).min(limit), "s");
        most = most.max((launch(car, surface, kmh, CONTROLLED, 0.5 * DT) / aided - 1.0).abs());
    }
    report.at_most("half the tick: most that a launch changes", 100.0 * most, 2.0, "%");
}

/// Near the limit in second gear, and then the foot down for 3 s with the steering held. It gives the most that the car
/// slid in degrees, and its speed in km/h.
fn out_of_corner(car: &Car, surface: Surface, kmh: f64, side: f64, aids: Aids) -> (f64, f64) {
    const SHARE: f64 = 0.92;
    const LATERAL_GRIP: f64 = 9.4;
    let driver = Driver::new(car);
    let mut trip = Trip::new(car, Patch::of(surface), rolling(car, kmh * KMH, 2), aids);
    let goal = SHARE * LATERAL_GRIP * surface.grip;
    let mut hand = 0.0;
    while trip.seconds < 4.0 {
        let turning = (yaw_rate(&trip.state) * speed(&trip.state)).abs();
        hand = clamp(hand + 0.6 * DT * (goal - turning) / goal, 0.0, 0.5);
        if !trip.step(pedals(side * hand, driver.hold(&trip.state, kmh * KMH), 0.0)) {
            return (f64::NAN, f64::NAN);
        }
    }
    trip.look_anew();
    trip.go_on(7.0, |_| pedals(side * hand, 1.0, 0.0));
    (trip.slid, trip.speed() / KMH)
}

fn corners(car: &Car, report: &mut Report) {
    report.title("traction: full throttle in second gear in a tight turn, with the steering held");
    // A limiter that sees the true slip goes from 45 and 55 km/h to 64 and 78, or 62 and 74 on damp asphalt.
    let cases = [
        ("asphalt, 45 km/h", DRY, 45.0, 57.0, 10.0),
        ("asphalt, 55 km/h", DRY, 55.0, 75.0, 10.0),
        ("asphalt, 65 km/h", DRY, 65.0, 86.0, 10.0),
        ("damp asphalt, 45 km/h", DAMP, 45.0, 60.0, 10.0),
        ("damp asphalt, 55 km/h", DAMP, 55.0, 66.0, 10.0),
        ("damp asphalt, 65 km/h", DAMP, 65.0, 72.0, 10.0),
        ("damp asphalt, 75 km/h", DAMP, 75.0, 73.0, 14.0),
        ("grass, 40 km/h", GRASS, 40.0, 40.0, 10.0),
    ];
    for (name, surface, kmh, least, most) in cases {
        let (bare, _) = out_of_corner(car, surface, kmh, 1.0, Aids::NONE);
        let (slid, after) = out_of_corner(car, surface, kmh, 1.0, CONTROLLED);
        let (mirrored, _) = out_of_corner(car, surface, kmh, -1.0, CONTROLLED);
        report.note(&format!("{name}: slides {bare:.0} deg without it"));
        report.of("Traction control").at_most(&format!("{name}: slides"), slid, most, "deg");
        report.at_least("  its speed after 3 s", after, least, "km/h");
        report.near("  slides to the other side", mirrored, slid, 0.01, "deg");
    }
}

fn others(car: &Car, report: &mut Report) {
    report.title("traction: shifts, both pedals, reverse and a stalled engine");
    let driver = Driver::new(car);
    let turn = |hand: f64, until: f64| {
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 55.0 * KMH, 2), CONTROLLED);
        trip.go_on(until, |trip| pedals(hand, driver.hold(&trip.state, 55.0 * KMH), 0.0));
        trip.look_anew();
        trip
    };
    let mut trip = turn(0.21, 3.0);
    trip.go_on(6.0, |trip| ControlInput { shift_up: (trip.seconds > 3.6) as u32, ..pedals(0.21, 1.0, 0.0) });
    report.at_most("shifting up in a turn: slides", trip.slid, 10.0, "deg");
    report.at_least("  its speed after 3 s", trip.speed() / KMH, 70.0, "km/h");

    let mut trip = turn(0.18, 2.0);
    let mut hand = 0.18;
    while trip.seconds < 6.0 {
        let goal = if trip.seconds < 2.6 { 0.18 } else if trip.seconds < 3.8 { -0.16 } else { 0.0 };
        hand += clamp(goal - hand, -0.0012, 0.0012);
        if !trip.step(pedals(hand, 1.0, 0.0)) {
            break;
        }
    }
    report.at_most("an S-bend with the foot down: slides", trip.slid, 10.0, "deg");
    report.at_least("  its speed after 4 s", trip.speed() / KMH, 85.0, "km/h");

    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 100.0 * KMH, 3), Aids::ALL);
    trip.brake_to(10.0 * KMH, |_| pedals(0.0, 1.0, 1.0));
    report.at_most("both pedals, with ABS: from 100 to 10 km/h", trip.distance, 60.0, "m");
    report.at_most("  longest that a wheel stood", trip.locked, 0.05, "s");

    let backwards = |aids: Aids| {
        let mut trip = Trip::new(car, Patch::of(DRY), sim::initial(car), aids);
        let into = |shift_down: u32, throttle: f64| ControlInput { shift_down, ..pedals(0.0, throttle, 0.0) };
        trip.go_on(0.6, |_| into(1, 0.0));
        trip.go_on(1.2, |_| into(2, 0.0));
        trip.go_on(4.2, |_| into(2, 1.0));
        let speed = -speed(&trip.state);
        let begun = trip.seconds;
        trip.brake_to(0.1, |_| ControlInput { brake: 1.0, ..into(2, 0.0) });
        (speed, trip.seconds - begun)
    };
    let ((bare, _), (fast, stop)) = (backwards(Aids::NONE), backwards(Aids::ALL));
    report.at_least("backwards for 3 s", fast, bare - 0.1, "m/s");
    // Most of the braking is up to the rear wheels, which carry less then.
    report.at_most("  and its stop", stop, 2.2, "s");

    let stalled = |aids: Aids| {
        let mut state = sim::initial(car);
        state.powertrain.is_stalled = true;
        state.powertrain.engine_speed = 0.0;
        let mut trip = Trip::new(car, Patch::of(DRY), state, aids);
        trip.go_on(3.0, |_| pedals(0.0, 1.0, 0.0));
        speed(&trip.state)
    };
    report.at_least("a stalled engine: speed after 3 s", stalled(CONTROLLED), stalled(Aids::NONE) - 0.1, "m/s");
}
