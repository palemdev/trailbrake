//! Tyres that are cold, hot or worn, and what heats and wears them on the whole car. `sim/tyre` tests one tyre alone,
//! and the lap of `simlab/lap` says that a clean lap leaves them as they are.

use crate::aided::{DRY, GRASS, GRAVEL, Patch, Trip, pedals};
use crate::bicycle::Bicycle;
use crate::drive::{cruising_gear, rolling};
use crate::estimate::KMH;
use crate::report::{Report, shown};
use crate::turns::{RADIUS, circle};
use sim::{Car, State};
use tb_types::{Aids, DT, Surface};
use tyre::Tread;

const FRONT: usize = 0;
const REAR: usize = 2;

pub fn tyres(car: &Car, report: &mut Report) {
    held(car, report);
    let Some(live) = garage::fitted(car, "live") else { return report.holds("live tyres", false, "none", "a set") };
    stopped(&live, report);
    drifted(&live, report);
    on_loose_ground(&live, report);
    halved(&live, report);
}

/// Tyres that stay cold, hot or worn drive as ones whose data say that they have just that much less grip.
fn held(car: &Car, report: &mut Report) {
    let stop = |car: &Car| {
        let aids = Aids { has_abs: true, has_traction_control: false };
        let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 100.0 * KMH, 3), aids);
        trip.brake_to(10.0 * KMH, |_| pedals(0.0, 0.0, 1.0));
        trip.distance
    };
    let Some(warm) = garage::fitted(car, "warm") else { return };
    let best = stop(&warm);
    for (tyres, name) in [
        ("cold", "tyres at 20 degrees"),
        ("hot", "tyres at 110 degrees"),
        ("worn", "tyres without tread"),
        ("front-hot", "the front ones at 90 degrees"),
        ("rear-hot", "the rear ones at 90 degrees"),
    ] {
        report.title(&format!("tyres: {name}"));
        let Some(fitted) = garage::fitted(car, tyres) else { return report.holds("tyres", false, tyres, "known") };
        let share = fitted.new_tyres().map(|tread| car.rubber.grip_of(&tread));
        let mut poorer = warm.clone();
        poorer.front_tyre = car.front_tyre.with_grip(share[FRONT], 0.0);
        poorer.rear_tyre = car.rear_tyre.with_grip(share[REAR], 0.0);
        report.note(&format!("they have {} of the grip in front, and {} behind", shown(share[FRONT]), shown(share[REAR])));

        let distance = stop(&fitted);
        report.within_percent("stop with ABS, against such data", distance, stop(&poorer), 1.0, "m");
        if share[FRONT] == share[REAR] {
            report.of("Tyre heat").within_percent(&format!("stop, {tyres}"), distance, best / share[FRONT], 3.0, "m");
        }
        let peak = circle(&fitted, report).peak;
        let expected = Bicycle::of(&poorer).peak(RADIUS);
        report.of("Tyre heat").within_percent(&format!("lateral peak, {tyres}"), peak, expected, 5.0, "m/s^2");
    }
}

/// With the wheels locked from 160 km/h.
fn stopped(car: &Car, report: &mut Report) {
    report.title("tyres: wheels locked from 160 km/h");
    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 160.0 * KMH, 0), Aids::NONE);
    let hottest = worst(&mut trip, 15.0, |trip| (pedals(0.0, 0.0, 1.0), trip.speed() < 0.5));
    alike(&hottest, report);
    report.of("Tyre heat").within("front tread after a locked stop", hottest[FRONT].temperature(), 90.0, 140.0, "C");
    let lost = 1.0 - car.rubber.grip_of(&hottest[FRONT]);
    report.of("Tyre heat").within("grip that it costs there", lost, 0.05, 0.20, "");
    report.at_least("front against rear, over the start", warmed(car, &hottest[FRONT]) / warmed(car, &hottest[REAR]), 1.3, "");
    report.within("wear of a front tyre", hottest[FRONT].wear, 0.002, 0.01, "");
    cooled(car, &hottest, report);
}

/// Full throttle and full lock in second gear, for 10 s.
fn drifted(car: &Car, report: &mut Report) {
    report.title("tyres: full throttle and full lock for 10 s");
    let mut trip = Trip::new(car, Patch::of(DRY), rolling(car, 40.0 * KMH, 2), Aids::NONE);
    let hottest = worst(&mut trip, 10.0, |_| (pedals(1.0, 1.0, 0.0), false));
    report.of("Tyre heat").within("rear tread after a long slide", hottest[REAR].temperature(), 90.0, 180.0, "C");
    let lost = 1.0 - car.rubber.grip_of(&hottest[REAR]);
    report.of("Tyre heat").within("grip that it costs there", lost, 0.05, 0.35, "");
    report.at_least("rear against front, over the start", warmed(car, &hottest[REAR]) / warmed(car, &hottest[FRONT]), 1.3, "");
    cooled(car, &hottest, report);
}

/// Drives with this input for `most` seconds or until it says to end, and keeps each tyre as it was when it was hottest.
fn worst(
    trip: &mut Trip<Patch>,
    most: f64,
    input: impl Fn(&Trip<Patch>) -> (tb_types::ControlInput, bool),
) -> [Tread; 4] {
    let mut hottest = trip.state.treads;
    while trip.seconds < most {
        let (input, is_over) = input(trip);
        if is_over || !trip.step(input) {
            break;
        }
        for wheel in 0..4 {
            if trip.state.treads[wheel].temperature() > hottest[wheel].temperature() {
                hottest[wheel] = trip.state.treads[wheel];
            }
        }
    }
    hottest
}

fn warmed(car: &Car, tread: &Tread) -> f64 {
    (tread.temperature() - car.rubber.start().temperature()).max(1.0)
}

fn alike(treads: &[Tread; 4], report: &mut Report) {
    for (name, left) in [("front tyres, left less right", FRONT), ("rear tyres, left less right", REAR)] {
        report.near(name, treads[left].temperature() - treads[left + 1].temperature(), 0.0, 0.01, "C");
    }
}

/// On a straight at 90 km/h. The wear stays.
fn cooled(car: &Car, treads: &[Tread; 4], report: &mut Report) {
    let speed = 90.0 * KMH;
    let start = State { treads: *treads, ..rolling(car, speed, cruising_gear(car, speed)) };
    let mut trip = Trip::new(car, Patch::of(DRY), start, Aids::NONE);
    trip.go_on(10.0, |trip| pedals(0.0, (0.1 + 0.5 * (speed - trip.speed())).clamp(0.0, 1.0), 0.0));
    let mut lost = 0.0_f64;
    let mut is_worn = true;
    for (now, before) in trip.state.treads.iter().zip(treads) {
        lost = lost.max(1.0 - car.rubber.grip.at(now.temperature()));
        is_worn = is_worn && now.wear >= before.wear;
    }
    report.of("Tyre heat").at_most("heat still costs, 10 s later", lost, 0.01, "of the grip");
    report.holds("the wear stays", is_worn, if is_worn { "yes" } else { "no" }, "yes");
}

/// Wheels that spin or stand on grass and gravel move the ground, and hardly heat the tyre.
fn on_loose_ground(car: &Car, report: &mut Report) {
    report.title("tyres: full throttle for 5 s and full brakes for 3 s, on each ground");
    let drive = |surface: Surface| {
        let mut trip = Trip::new(car, Patch::of(surface), rolling(car, 40.0 * KMH, 1), Aids::NONE);
        trip.go_on(5.0, |_| pedals(0.0, 1.0, 0.0));
        trip.go_on(8.0, |_| pedals(0.0, 0.0, 1.0));
        trip.state.treads
    };
    let asphalt = drive(DRY);
    for (name, surface) in [("grass", GRASS), ("gravel", GRAVEL)] {
        let loose = drive(surface);
        for (axle, wheel) in [("front", FRONT), ("rear", REAR)] {
            let core = format!("{name}: {axle} core, over asphalt's");
            report.at_most(&core, loose[wheel].core - asphalt[wheel].core, 0.5, "C");
        }
    }
}

/// The same inputs with half the timestep.
fn halved(car: &Car, report: &mut Report) {
    report.title("tyres: a locked stop from 160 km/h on hot tyres, with half the timestep");
    let hot = Tread { surface: 100.0, core: 80.0, wear: 0.0 };
    let drive = |tick: f64| {
        let start = State { treads: [hot; 4], ..rolling(car, 160.0 * KMH, 0) };
        let mut trip = Trip::new(car, Patch::of(DRY), start, Aids::NONE);
        trip.tick = tick;
        trip.go_on(4.0, |_| pedals(0.0, 0.0, 1.0));
        trip.state.treads
    };
    let (whole, half) = (drive(DT), drive(0.5 * DT));
    let (mut apart, mut worn) = (0.0_f64, 0.0_f64);
    for (one, other) in whole.iter().zip(&half) {
        apart = apart.max((one.surface - other.surface).abs()).max((one.core - other.core).abs());
        worn = worn.max((one.wear / other.wear - 1.0).abs());
    }
    report.of("Tyre heat").at_most("temperatures with half the timestep", apart, 0.5, "C");
    report.at_most("wear with half the timestep", 100.0 * worn, 1.0, "%");
}
