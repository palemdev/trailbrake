//! ABS and traction control with wheels on a kerb.

use math::vec3;
use sim::Car;
use tb_types::{Aids, Road, DT};

use crate::along::beside;
use crate::field::{field, Both, Kerb, HALF_WIDTH, RADIUS, STRAIGHT};
use crate::report::Report;
use crate::trip::{pedals, Line, Trip};
use crate::{KMH, RIBS, SHAPES};

/// What ABS still brakes to, in m/s.
const NEARLY: f64 = 10.0 * KMH;
const PHASES: usize = 8;

/// Means over the places to begin, but the worst for what mustn't happen.
struct Stop {
    distance: f64,
    locked: f64,
    turned: f64,
    /// Or it left the kerb.
    has_fault: bool,
}

/// Whether a stop on ribs in m is short enough, by one on a smooth kerb and one with locked wheels.
pub fn is_short(ribbed: f64, smooth: f64, bare: f64) -> bool {
    ribbed <= 1.12 * smooth && ribbed < bare
}

pub fn braking(car: &Car, report: &mut Report) {
    report.title("a full pedal in a straight line, the mean of 8 places to begin");
    for is_both in [false, true] {
        for kmh in [200.0, 100.0, 70.0, 50.0, 30.0] {
            let mut stop = |ribs: f64, aids: Aids| stop(car, Kerb::wide(ribs), is_both, kmh * KMH, aids, report);
            let smooth = stop(0.0, Aids::ALL);
            let ribbed = stop(RIBS, Aids::ALL);
            let bare = stop(RIBS, Aids::NONE);
            let is_met = !smooth.has_fault && !ribbed.has_fault && !bare.has_fault
                && is_short(ribbed.distance, smooth.distance, bare.distance)
                && ribbed.locked <= 0.05
                && bare.locked > 0.2
                && ribbed.turned <= 5.0;
            let detail = format!(
                "{:.1} m, smooth {:.1} m and with locked wheels {:.1} m; one stood for {:.0} ms; turned by {:.1} deg",
                ribbed.distance, smooth.distance, bare.distance, 1e3 * ribbed.locked, ribbed.turned
            );
            report.holds(&format!("{} wheels, from {kmh:.0} km/h", if is_both { "all" } else { "left" }), is_met, &detail);
        }
    }
    report.tell_hash("braking");
}

fn stop(car: &Car, kerb: Kerb, is_both: bool, speed: f64, aids: Aids, report: &mut Report) -> Stop {
    let mut whole = Stop { distance: 0.0, locked: 0.0, turned: 0.0, has_fault: false };
    let phases = if kerb.ribs > 0.0 { PHASES } else { 1 };
    for phase in 0..phases {
        let track = field(kerb, phase as f64 / PHASES as f64);
        let line = Line { offset: beside(car, &kerb) };
        let both = Both { track: &track, middle: line.offset, apart: car.chassis.front.track };
        let one = if is_both {
            stop_on(car, &both, line, speed, aids, report)
        } else {
            stop_on(car, &track, line, speed, aids, report)
        };
        whole.distance += one.distance / phases as f64;
        whole.locked = whole.locked.max(one.locked);
        whole.turned = whole.turned.max(one.turned);
        whole.has_fault |= one.has_fault;
    }
    whole
}

fn stop_on<R: Road>(car: &Car, road: &R, line: Line, speed: f64, aids: Aids, report: &mut Report) -> Stop {
    let mut trip = Trip::new(car, road, vec3(80.0, line.offset, 0.0), math::FORWARD, speed, DT);
    trip.aids = aids;
    while trip.seconds < 0.5 && trip.step(pedals(trip.steer(&line), trip.hold(speed), 0.0), None) {}
    trip.look_anew();
    let is_steered = aids.has_abs;
    while trip.speed() > NEARLY && trip.seconds < 30.0 {
        let hand = if is_steered { trip.steer(&line) } else { 0.0 };
        if !trip.step(pedals(hand, 0.0, 1.0), None) {
            break;
        }
    }
    report.add(&trip.state);
    let has_fault = trip.has_fault || (is_steered && trip.on_kerb() < 1.0);
    Stop { distance: trip.distance, locked: trip.locked, turned: trip.turned, has_fault }
}

/// ABS in the 60 m bend, with the inner wheels on the kerb.
pub fn in_a_bend(car: &Car, report: &mut Report) {
    report.title("a full pedal in the 60 m bend from 68 km/h to 20 km/h");
    let kerb = SHAPES[1];
    let edge = HALF_WIDTH + kerb.top() - 0.5 * car.chassis.front.track;
    for (name, offset) in [("inner wheels", edge), ("outer wheels", -edge)] {
        let line = Line { offset };
        let speed = 68.0 * KMH;
        let mut drive = |kerb: Kerb| {
            let track = field(kerb, 0.0);
            let mut trip = Trip::new(car, &track, vec3(STRAIGHT - 40.0, offset, 0.0), math::FORWARD, speed, DT);
            trip.aids = Aids::ALL;
            let hold = |trip: &Trip<'_, _>| pedals(trip.steer(&line), trip.hold(speed), 0.0);
            while trip.state.chassis.position.y < 0.5 * RADIUS && trip.seconds < 20.0 && trip.step(hold(&trip), None) {}
            trip.look_anew();
            while trip.speed() > 20.0 * KMH && trip.seconds < 20.0 {
                if !trip.step(pedals(trip.steer(&line), 0.0, 1.0), Some(&line)) {
                    break;
                }
            }
            report.add(&trip.state);
            (trip.distance, trip.off, trip.slid, trip.has_fault || trip.on_kerb() < 0.95)
        };
        let (smooth, ribbed) = (drive(kerb.smooth()), drive(kerb));
        let is_met = !smooth.3 && !ribbed.3 && is_short(ribbed.0, smooth.0, f64::INFINITY) && ribbed.1 <= 1.0 && ribbed.2 <= 5.0 + smooth.2;
        let detail = format!(
            "{:.1} m, {:.2} m off the line, sliding by {:.1} deg; smooth {:.1} m, {:.2} m, {:.1} deg",
            ribbed.0, ribbed.1, ribbed.2, smooth.0, smooth.1, smooth.2
        );
        report.holds(name, is_met, &detail);
    }
    report.tell_hash("braking in a bend");
}

/// Traction control out of the bend, with a foot flat on the throttle in second gear.
pub fn pushing(car: &Car, report: &mut Report) {
    report.title("a full throttle in the 60 m bend from 45 km/h, for 2 s with traction control");
    let kerb = SHAPES[1];
    let edge = HALF_WIDTH + kerb.top() - 0.5 * car.chassis.front.track;
    for (name, offset) in [("inner wheels", edge), ("outer wheels", -edge)] {
        let line = Line { offset };
        let speed = 45.0 * KMH;
        let mut drive = |kerb: Kerb| {
            let track = field(kerb, 0.0);
            let mut trip = Trip::new(car, &track, vec3(STRAIGHT - 40.0, offset, 0.0), math::FORWARD, speed, DT);
            trip.aids = Aids::ALL;
            let hold = |trip: &Trip<'_, _>| pedals(trip.steer(&line), trip.hold(speed), 0.0);
            while trip.state.chassis.position.y < 0.5 * RADIUS && trip.seconds < 20.0 && trip.step(hold(&trip), None) {}
            trip.look_anew();
            let until = trip.seconds + 2.0;
            while trip.seconds < until && trip.step(pedals(trip.steer(&line), 1.0, 0.0), Some(&line)) {}
            report.add(&trip.state);
            (trip.speed(), trip.slid, trip.has_fault || trip.on_kerb() < 0.95)
        };
        let (smooth, ribbed) = (drive(kerb.smooth()), drive(kerb));
        let is_met = !smooth.2 && !ribbed.2 && ribbed.0 >= 0.98 * smooth.0 && ribbed.1 <= 10.0;
        let detail = format!(
            "{:.1} km/h, sliding by {:.1} deg; smooth {:.1} km/h, {:.1} deg",
            ribbed.0 / KMH, ribbed.1, smooth.0 / KMH, smooth.1
        );
        report.holds(name, is_met, &detail);
    }
    report.tell_hash("pushing");
}
