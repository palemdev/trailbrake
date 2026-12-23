//! ABS: full stops on every ground, with the bare car beside them. The limits are what the control unit reached while it
//! was made, with a little room. A limiter that sees the tyres' true slip needs 1 to 4% less road on even ground.

use crate::aided::{DAMP, DRY, GRASS, GRAVEL, KERB, Line, Patch, Trip, pedals};
use crate::drive::{Driver, rolling, speed, standing_on, yaw_rate};
use crate::estimate::KMH;
use crate::report::Report;
use math::{UP, Vec3, vec3};
use sim::Car;
use tb_types::{Aids, ControlInput, DT, Ground, Road, Segment};

const ABS: Aids = Aids { has_abs: true, has_traction_control: false };
/// In m/s. ABS has let go below.
const NEARLY: f64 = 10.0 * KMH;
/// In third gear.
const START: f64 = 100.0 * KMH;

pub fn abs(car: &Car, report: &mut Report) {
    straight(car, report);
    split(car, report);
    turning(car, report);
    changes(car, report);
    slopes(car, report);
}

fn full(_: &Trip<Patch>) -> ControlInput {
    pedals(0.0, 0.0, 1.0)
}

/// As a driver who shifts down while braking.
fn shifting(trip: &Trip<Patch>) -> ControlInput {
    let speed = trip.speed();
    let shift_down = if speed < 9.0 { 2 } else if speed < 17.0 { 1 } else { 0 };
    ControlInput { shift_down, ..full(trip) }
}

fn straight(car: &Car, report: &mut Report) {
    report.title("abs: a full pedal in a straight line, without steering");
    let cases = [
        ("asphalt, in neutral, to rest", DRY, 100.0, 0, 0.2, 36.0),
        ("asphalt", DRY, 100.0, 3, NEARLY, 35.5),
        ("asphalt, from 200 km/h", DRY, 200.0, 5, NEARLY, 135.0),
        ("a kerb", KERB, 100.0, 3, NEARLY, 37.0),
        ("damp asphalt", DAMP, 100.0, 3, NEARLY, 46.5),
        ("grass", GRASS, 100.0, 3, NEARLY, 80.0),
        ("grass, in neutral", GRASS, 100.0, 0, NEARLY, 80.0),
        ("gravel", GRAVEL, 100.0, 3, NEARLY, 45.0),
        ("gravel, from 50 km/h", GRAVEL, 50.0, 2, NEARLY, 11.4),
    ];
    let (mut locked, mut lost, mut swing) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (name, surface, kmh, gear, to, limit) in cases {
        let stop = |aids: Aids| {
            let mut trip = Trip::new(car, Patch::of(surface), rolling(car, kmh * KMH, gear), aids);
            trip.brake_to(to, full);
            trip
        };
        let (bare, aided) = (stop(Aids::NONE), stop(ABS));
        report.note(&format!("{name}: {:.1} m with locked wheels", bare.distance));
        report.of("ABS").at_most(name, aided.distance, bare.distance.min(limit), "m");
        locked = locked.max(aided.locked);
        lost = lost.max(aided.lost);
        swing = swing.max(swings(car, Patch::of(surface), kmh, gear));
    }
    for (name, surface, limit) in [("asphalt, shifting down", DRY, 35.5), ("grass, shifting down", GRASS, 80.0)] {
        let mut trip = Trip::new(car, Patch::of(surface), rolling(car, START, 3), ABS);
        trip.brake_to(NEARLY, shifting);
        report.at_most(name, trip.distance, limit, "m");
        report.count("  its gear at the end", trip.state.powertrain.gear.unsigned_abs() as u64, 1);
        locked = locked.max(trip.locked);
    }
    report.at_most("longest that a wheel stood", locked, 0.05, "s");
    report.at_most("greatest error of the control unit's speed", lost, 1.0, "m/s");
    report.at_most("greatest swing of the deceleration", swing, 0.5, "m/s^2");
}

/// How far the deceleration gets from its average over 0.2 s, once the car has dived and before it is slow.
fn swings(car: &Car, road: Patch, kmh: f64, gear: usize) -> f64 {
    let mut trip = Trip::new(car, road, rolling(car, kmh * KMH, gear), ABS);
    let (mut last, mut average, mut most) = (trip.speed(), f64::NAN, 0.0_f64);
    while trip.speed() > 5.0 && trip.step(full(&trip)) {
        let slowing = (last - trip.speed()) / DT;
        last = trip.speed();
        if trip.seconds > 0.4 {
            average = if average.is_nan() { slowing } else { average + DT / 0.2 * (slowing - average) };
        }
        if trip.seconds > 0.6 {
            most = most.max((slowing - average).abs());
        }
    }
    most
}

/// One side is on grass or gravel, for the whole stop.
fn split(car: &Car, report: &mut Report) {
    report.title("abs: the left wheels on grass or gravel");
    let stop = |road: Patch, kmh: f64, pedal: f64, aids: Aids, is_steered: bool| {
        let gear = if kmh > 120.0 { 5 } else { 3 };
        let mut trip = Trip::new(car, road, rolling(car, kmh * KMH, gear), aids);
        let mut first = 0.0;
        while trip.speed() > NEARLY && trip.seconds < 30.0 {
            let hand = if is_steered { trip.steer(&Line::STRAIGHT) } else { 0.0 };
            if !trip.step(pedals(hand, 0.0, pedal)) {
                break;
            }
            if trip.seconds < 1.0 {
                first = trip.turned;
            }
        }
        (trip, first)
    };
    let grass = Patch::split(GRASS);
    let (bare, _) = stop(grass, 100.0, 1.0, Aids::NONE, false);
    let (hands_off, first) = stop(grass, 100.0, 1.0, ABS, false);
    let other_side = Patch { left: DRY, right: GRASS, ..grass };
    let (mirrored, _) = stop(other_side, 100.0, 1.0, ABS, false);
    report.of("ABS").at_most("grass, hands off", hands_off.distance, bare.distance, "m");
    report.of("ABS").at_most("  turned in the first second", first, 10.0, "deg");
    report.near("  the same on the other side", mirrored.distance, hands_off.distance, 0.01, "m");
    // Half a pedal is harder than a full one: the better side brakes all it is asked to, and the other can't.
    let (mut turned, mut aside, mut off) = (0.0_f64, 0.0_f64, 0.0_f64);
    for kmh in [60.0, 100.0, 140.0] {
        for pedal in [0.2, 0.35, 0.5, 0.7, 1.0] {
            let (steered, _) = stop(grass, kmh, pedal, ABS, true);
            turned = turned.max(steered.turned);
            aside = aside.max(steered.aside);
            off = off.max(stop(grass, kmh, pedal, ABS, false).0.turned);
        }
    }
    report.at_most("grass, 15 stops, hands off: most turned", off, 30.0, "deg");
    report.of("ABS").at_most("grass, 15 stops, steered: most turned", turned, 15.0, "deg");
    report.of("ABS").at_most("  furthest aside", aside, 1.5, "m");
    let (steered, _) = stop(grass, 100.0, 1.0, ABS, true);
    report.at_most("grass, steered", steered.distance, 52.0, "m");
    let (gravel, _) = stop(Patch::split(GRAVEL), 100.0, 1.0, ABS, true);
    report.at_most("gravel, steered", gravel.distance, 44.0, "m");
    report.at_most("  furthest aside", gravel.aside, 1.0, "m");
}

/// What ABS is for: the car still goes where it is steered.
fn turning(car: &Car, report: &mut Report) {
    report.title("abs: a full pedal while turning");
    let bend = Line { aside: 0.0, begins: 30.0, radius: 60.0 };
    let in_bend = |aids: Aids| {
        let driver = Driver::new(car);
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 68.0 * KMH, 3), aids);
        trip.go_on(5.0, |trip| pedals(trip.steer(&bend), driver.hold(&trip.state, 68.0 * KMH), 0.0));
        trip.look_anew();
        let mut off = 0.0_f64;
        while trip.speed() > 20.0 * KMH && trip.seconds < 20.0 && trip.step(pedals(trip.steer(&bend), 0.0, 1.0)) {
            off = off.max(bend.at(trip.state.chassis.position).off.abs());
        }
        (trip, off)
    };
    let ((bare, bare_off), (aided, off)) = (in_bend(Aids::NONE), in_bend(ABS));
    report.note(&format!("a 60 m bend from 68 km/h: {bare_off:.2} m off the line and {:.1} m with locked wheels", bare.distance));
    report.of("ABS").at_most("60 m bend: off the line", off, 1.0, "m");
    report.at_most("  to 20 km/h", aided.distance, 17.5, "m");
    report.at_most("  most that it slid", aided.slid, 5.0, "deg");

    let across = Line { aside: 3.0, begins: 0.0, radius: 0.0 };
    let changing = |aids: Aids, line: &Line| {
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 80.0 * KMH, 3), aids);
        let mut at_gate = f64::NAN;
        while trip.speed() > NEARLY && trip.step(pedals(trip.steer(line), 0.0, 1.0)) {
            if at_gate.is_nan() && trip.state.chassis.position.x > 20.0 {
                at_gate = trip.state.chassis.position.y;
            }
        }
        (trip, at_gate)
    };
    let ((_, bare_gate), (aided, gate)) = (changing(Aids::NONE, &across), changing(ABS, &across));
    let (straight, _) = changing(ABS, &Line::STRAIGHT);
    report.note(&format!("3 m to the left from 80 km/h: with locked wheels, {bare_gate:.2} m after 20 m"));
    report.of("ABS").at_least("change of lane: aside after 20 m", gate, 1.9, "m");
    report.at_most("  the stop, against a straight one", aided.distance / straight.distance, 1.3, "times");
}

/// Two humps in the way, each 6 cm high and 1 m long, the second one only for the left wheels.
struct Humps;

impl Road for Humps {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let along = point.x - 20.0;
        let is_there = (along > 0.0 && along < 1.0) || (along > 12.0 && along < 13.0 && point.y > 0.0);
        Ground { point: vec3(point.x, point.y, if is_there { 0.06 } else { 0.0 }), normal: UP, surface: DRY }
    }
}

/// Where the control unit may lose the car's speed.
fn changes(car: &Car, report: &mut Report) {
    report.title("abs: when things change");
    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, START, 3), Aids::NONE);
    trip.brake_to(80.0 * KMH, full);
    trip.aids = ABS;
    report.at_most("switched on with locked wheels: all roll after", rolls_after(&mut trip), 0.2, "s");

    let mut state = rolling(car, 80.0 * KMH, 0);
    state.powertrain.wheel_spin = [0.0; 4];
    state.aids.is_awake = true;
    let mut trip = Trip::new(car, Patch::of(DRY), state, ABS);
    report.at_most("  if it takes the car to be standing", rolls_after(&mut trip), 1.0, "s");

    let mut trip = Trip::new(car, Patch { until: 30.0, ..Patch::of(GRASS) }, rolling(car, START, 3), ABS);
    while trip.state.chassis.position.x < 32.0 && trip.step(full(&trip)) {}
    let slowing = slowing_after(&mut trip, 0.3);
    let mut same = Trip::new(car, Patch::of(DRY), rolling(car, trip.speed() + 8.0, 3), ABS);
    let firm = slowing_after(&mut same, 0.5);
    report.at_least("from grass onto asphalt: braking after 0.3 s", slowing / firm, 0.9, "of asphalt's");

    // Half of the time the foot is nearly off the pedal, and then it presses all the way.
    let pumped = |low: f64| {
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, START, 3), ABS);
        trip.brake_to(NEARLY, |trip| pedals(0.0, 0.0, if trip.seconds * 4.0 % 1.0 < 0.5 { 1.0 } else { low }));
        trip.distance
    };
    let (off, nearly_off) = (pumped(0.0), pumped(0.015));
    report.at_most("a pedal pumped four times a second", off, 66.0, "m");
    report.near("  with a foot that never quite lets go", nearly_off, off, 2.0, "m");

    let humps = |aids: Aids| {
        let mut trip = Trip::new(car, Humps, rolling(car, START, 3), aids);
        trip.brake_to(NEARLY, |_| pedals(0.0, 0.0, 1.0));
        trip
    };
    let (bare, aided) = (humps(Aids::NONE), humps(ABS));
    report.at_most("over humps, against locked wheels", aided.distance / bare.distance, 0.9, "times");
    report.at_most("  longest that a wheel stood", aided.locked, 0.2, "s");

    let mut state = rolling(car, 110.0 * KMH, 0);
    state.chassis.angular_velocity.z = 2.5;
    let mut trip = Trip::new(car, Patch::of(DRY), state, ABS);
    let (mut turned, mut straight, mut locked) = (0.0, 0.0, 0.0);
    while trip.speed() > NEARLY && trip.seconds < 20.0 && trip.step(full(&trip)) {
        turned += yaw_rate(&trip.state).to_degrees() * DT;
        if trip.sideways().abs() < 20.0 && yaw_rate(&trip.state).abs() < 0.5 {
            straight += DT;
            locked += if trip.speed() > 5.0 && trip.slip(0) < -0.6 { DT } else { 0.0 };
        }
    }
    report.at_least("a spin with the pedal held: turned", turned, 270.0, "deg");
    report.at_least("  then slid straight on for", straight, 0.1, "s");
    report.at_most("  and of that with a locked wheel", locked, 0.05, "s");

    let mut most = 0.0_f64;
    for road in [Patch::of(DRY), Patch::of(GRASS), Patch::of(GRAVEL), Patch::split(GRASS)] {
        let stop = |tick: f64| {
            let mut trip = Trip::new(car, road, rolling(car, START, 3), ABS);
            trip.tick = tick;
            trip.brake_to(NEARLY, full);
            trip.distance
        };
        most = most.max((stop(0.5 * DT) / stop(DT) - 1.0).abs());
    }
    report.of("ABS").at_most("half the tick: most that a stop changes", 100.0 * most, 2.0, "%");
}

/// Seconds until every wheel has less than 0.3 of slip.
fn rolls_after(trip: &mut Trip<Patch>) -> f64 {
    let begun = trip.seconds;
    let mut is_locked = [true; 4];
    while trip.speed() > NEARLY && trip.step(full(trip)) {
        for wheel in 0..4 {
            is_locked[wheel] = is_locked[wheel] && trip.slip(wheel) < -0.3;
        }
        if is_locked == [false; 4] {
            return trip.seconds - begun;
        }
    }
    f64::NAN
}

/// The deceleration in m/s^2 over 0.3 s, after `pause` with the full pedal.
fn slowing_after(trip: &mut Trip<Patch>, pause: f64) -> f64 {
    trip.go_on(trip.seconds + pause, full);
    let speed = trip.speed();
    trip.go_on(trip.seconds + 0.3, full);
    (speed - trip.speed()) / 0.3
}

fn slopes(car: &Car, report: &mut Report) {
    report.title("abs: on a slope of 10%, from 100 km/h to rest, and then 60 s on the brake");
    for (name, tilt, limit) in [("uphill", -0.1, 33.8), ("downhill", 0.1, 39.5)] {
        let normal = vec3(tilt, 0.0, 1.0).normalized_or(UP);
        let (bare, _) = on_slope(car, normal, Aids::NONE);
        let (aided, mut trip) = on_slope(car, normal, ABS);
        report.note(&format!("{name}: {bare:.1} m with locked wheels"));
        report.at_most(name, aided, limit, "m");
        report.at_most("  greatest error of the speed", trip.lost, 1.0, "m/s");
        trip.go_on(trip.seconds + 2.0, full);
        let rest = trip.state.chassis.position;
        trip.go_on(trip.seconds + 60.0, full);
        report.of("ABS").at_most("  creeps", (trip.state.chassis.position - rest).length(), 0.01, "m");
        report.holds("  fault", !trip.has_fault, if trip.has_fault { "one" } else { "none" }, "none");
    }
}

/// The metres from 100 km/h to rest.
fn on_slope(car: &Car, normal: Vec3, aids: Aids) -> (f64, Trip<'_, Patch>) {
    let mut state = rolling(car, START, 3);
    let standing = standing_on(car, normal).chassis;
    state.chassis.position = standing.position;
    state.chassis.orientation = standing.orientation;
    state.chassis.velocity = standing.orientation.rotate(state.chassis.velocity);
    let mut trip = Trip::new(car, Patch { normal, ..Patch::of(DRY) }, state, aids);
    let driver = Driver::new(car);
    // A second to settle, which costs a little speed uphill.
    trip.go_on(1.0, |trip| pedals(0.0, driver.hold(&trip.state, START), 0.0));
    let share = START / speed(&trip.state);
    trip.look_anew();
    trip.brake_to(0.03, full);
    (trip.distance * share * share, trip)
}
