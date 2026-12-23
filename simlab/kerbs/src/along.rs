//! With wheels on a kerb's top, straight on and in a bend.

use math::{clamp, vec3};
use sim::Car;
use tb_types::{Road, DT, GRAVITY};

use crate::field::{field, Both, Kerb, HALF_WIDTH, RADIUS, STRAIGHT};
use crate::report::Report;
use crate::trip::{pedals, Line, Trip};
use crate::{KMH, RIBS, SHAPES};

const PHASES: usize = 8;
const SPEEDS: [f64; 9] = [20.0, 23.0, 30.0, 50.0, 80.0, 120.0, 160.0, 200.0, 240.0];

/// The least and most load on any wheel in N, the longest in the air in s, and whether there was a fault.
struct Worst {
    least: f64,
    most: f64,
    air: f64,
    /// The least share of the time on the kerb.
    on_kerb: f64,
    has_fault: bool,
}

/// The offset of a car whose left wheels are in the middle of the left kerb's top.
pub fn beside(car: &Car, kerb: &Kerb) -> f64 {
    HALF_WIDTH + kerb.top() - 0.5 * car.chassis.front.track
}

pub fn straight(car: &Car, report: &mut Report) {
    report.title("straight on, with the wheels on the kerb's top: the worst of 8 places to begin");
    for is_both in [false, true] {
        // The least load on the smooth kerb at each speed. Ribs take a good part of it away.
        let mut least = [f64::INFINITY; SPEEDS.len()];
        for kerb in [Kerb::wide(0.0), Kerb::wide(RIBS)] {
            let kind = if kerb.ribs > 0.0 { "ribbed" } else { "smooth" };
            let sides = if is_both { "all wheels" } else { "left wheels" };
            for (i, kmh) in SPEEDS.into_iter().enumerate() {
                let whole = worst(car, kerb, is_both, kmh * KMH, DT, report);
                let half = worst(car, kerb, is_both, kmh * KMH, 0.5 * DT, report);
                let change = (half.most / whole.most - 1.0).abs() * 100.0;
                // Up to 160 km/h no wheel leaves the ground at all.
                let most_air = if kmh <= 160.0 { 0.0 } else { 0.003 };
                let is_met = !whole.has_fault && !half.has_fault && whole.on_kerb == 1.0
                    && whole.air <= most_air && change <= 2.0
                    && (kerb.ribs == 0.0 || (whole.least < 0.75 * least[i] && half.most != whole.most));
                least[i] = whole.least;
                let detail = format!(
                    "{:5.0} to {:5.0} N, {:.0} ms in the air, {change:.2}% other with half the timestep",
                    whole.least,
                    whole.most,
                    1e3 * whole.air
                );
                report.holds(&format!("{kind}, {sides}, {kmh:.0} km/h"), is_met, &detail);
            }
        }
    }
    report.tell_hash("straight on");
}

fn worst(car: &Car, kerb: Kerb, is_both: bool, speed: f64, tick: f64, report: &mut Report) -> Worst {
    let mut worst = Worst { least: f64::INFINITY, most: 0.0, air: 0.0, on_kerb: 1.0, has_fault: false };
    // A smooth kerb is the same everywhere.
    for phase in 0..if kerb.ribs > 0.0 { PHASES } else { 1 } {
        let track = field(kerb, phase as f64 / PHASES as f64);
        let line = Line { offset: beside(car, &kerb) };
        let both = Both { track: &track, middle: line.offset, apart: car.chassis.front.track };
        if is_both {
            along(car, &both, line, speed, tick, &mut worst, report);
        } else {
            along(car, &track, line, speed, tick, &mut worst, report);
        }
    }
    worst
}

fn along<R: Road>(car: &Car, road: &R, line: Line, speed: f64, tick: f64, worst: &mut Worst, report: &mut Report) {
    let mut trip = Trip::new(car, road, vec3(48.0, line.offset, 0.0), math::FORWARD, speed, tick);
    // Over the start and then for 2.5 s.
    let until = 15.0 / speed + 2.5;
    let mut is_new = true;
    while trip.seconds < until && trip.step(pedals(trip.steer(&line), trip.hold(speed), 0.0), Some(&line)) {
        // What it took to come to rest in the springs doesn't count, and all of it is on the kerb.
        if is_new && trip.state.chassis.position.x > 62.0 {
            trip.look_anew();
            is_new = false;
        }
    }
    worst.least = worst.least.min(trip.least);
    worst.most = worst.most.max(trip.most);
    worst.air = worst.air.max(trip.air);
    worst.on_kerb = worst.on_kerb.min(trip.on_kerb());
    worst.has_fault |= trip.has_fault;
    report.add(&trip.state);
}

/// Around the bend, ever faster until it is 0.9 g, with the wheels of one side on a kerb.
pub fn bend(car: &Car, report: &mut Report) {
    report.title("in the 60 m bend with 0.9 g");
    let half = 0.5 * car.chassis.front.track;
    let kerb = SHAPES[1];
    let edge = HALF_WIDTH + kerb.top() - half;
    for (name, offset) in [("inner wheels", edge), ("outer wheels", -edge)] {
        let line = Line { offset };
        let speed = (0.9 * GRAVITY * (RADIUS - offset)).sqrt();
        let first = 0.7 * speed;
        let mut drive = |kerb: Kerb| {
            let track = field(kerb, 0.0);
            let mut trip = Trip::new(car, &track, vec3(STRAIGHT - 60.0, offset, 0.0), math::FORWARD, first, DT);
            let mut is_new = true;
            while trip.seconds < 15.0 && trip.state.chassis.position.y < 1.7 * RADIUS {
                // The straight is over after about 4 s.
                let wanted = clamp(first + 1.7 * (trip.seconds - 4.0), first, speed);
                if !trip.step(pedals(trip.steer(&line), trip.hold(wanted), 0.0), Some(&line)) {
                    break;
                }
                if is_new && trip.state.chassis.position.y > 0.4 * RADIUS {
                    trip.look_anew();
                    is_new = false;
                }
            }
            report.add(&trip.state);
            (trip.off, trip.slid, trip.has_fault || trip.on_kerb() < 0.95, trip.speed(), trip.on_kerb())
        };
        let (smooth, ribbed) = (drive(kerb.smooth()), drive(kerb));
        let is_met = !smooth.2 && !ribbed.2 && ribbed.0 <= smooth.0 + 0.1;
        let detail = format!(
            "{:.2} m off the line, sliding by {:.1} deg and on it for {:.0}% up to {:.0} km/h; smooth {:.2} m, {:.1} deg",
            ribbed.0, ribbed.1, 100.0 * ribbed.4, ribbed.3 / KMH, smooth.0, smooth.1
        );
        report.holds(name, is_met, &detail);
    }
    report.tell_hash("in the bend");
}
