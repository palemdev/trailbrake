//! Across a kerb at every angle, and where it ends.

use math::vec3;
use sim::{Car, Observer};
use tb_types::{Aids, SurfaceKind, DT};
use track::Track;

use crate::field::{field, Kerb, HALF_WIDTH};
use crate::report::Report;
use crate::trip::{pedals, Trip};
use crate::{KMH, SHAPES};

struct Seen {
    air: f64,
    flight: f64,
    most: f64,
    jolt: f64,
    leaned: f64,
    has_fault: bool,
}

/// Hands off, from the asphalt onto the kerb and over it, or from behind it. With a foot on the brake, that is flat from
/// 5 m before the kerb on, and ABS is on.
fn cross(car: &Car, track: &Track, kerb: &Kerb, way: Way, tick: f64, report: &mut Report) -> Seen {
    let Way { degrees, kmh, is_from_behind, is_braking } = way;
    let (sin, cos) = elementary::sin_cos(degrees * std::f64::consts::PI / 180.0);
    let (from, to_side) = if is_from_behind { (HALF_WIDTH + kerb.width + 6.0, -1.0) } else { (0.0, 1.0) };
    let mut trip = Trip::new(car, track, vec3(100.0, from, 0.0), vec3(cos, to_side * sin, 0.0), kmh * KMH, tick);
    trip.aids = Aids::ALL;
    let until = (6.0 + kerb.width) / sin / (kmh * KMH) + 1.5;
    let brake_at = 6.0 / sin - 5.0;
    let mut gone = 0.0;
    while trip.seconds < until {
        let input = if is_braking && gone > brake_at { pedals(0.0, 0.0, 1.0) } else { pedals(0.0, trip.hold(kmh * KMH), 0.0) };
        if !trip.step(input, None) {
            break;
        }
        gone += trip.speed() * tick;
    }
    report.add(&trip.state);
    Seen {
        air: trip.air,
        flight: trip.flight,
        most: trip.most,
        jolt: trip.jolt,
        leaned: trip.leaned,
        has_fault: trip.has_fault,
    }
}

#[derive(Clone, Copy)]
struct Way {
    degrees: f64,
    kmh: f64,
    is_from_behind: bool,
    is_braking: bool,
}

pub fn crossing(car: &Car, report: &mut Report) {
    report.title("across every kerb, at 5 to 90 degrees and 50 to 200 km/h, both ways: the worst of 24");
    for (is_braking, how) in [(false, "at an even speed"), (true, "braking")] {
        for shape in SHAPES {
            let mut worst = [Seen::none(), Seen::none()];
            // A change of exactly 0 would mean that the half timestep isn't one.
            let mut change = 0.0_f64;
            for (i, kerb) in [shape.smooth(), shape].into_iter().enumerate() {
                let track = field(kerb, 0.0);
                for degrees in [5.0, 15.0, 30.0, 90.0] {
                    for kmh in [50.0, 120.0, 200.0] {
                        for is_from_behind in [false, true] {
                            let way = Way { degrees, kmh, is_from_behind, is_braking };
                            let whole = cross(car, &track, &kerb, way, DT, report);
                            let half = cross(car, &track, &kerb, way, 0.5 * DT, report);
                            change = change.max((half.most / whole.most - 1.0).abs() * 100.0);
                            worst[i].add(&whole);
                            worst[i].has_fault |= half.has_fault;
                        }
                    }
                }
            }
            let [smooth, ribbed] = &worst;
            let is_met = !smooth.has_fault && !ribbed.has_fault
                && ribbed.air <= 1.15 * smooth.air + 0.005
                && ribbed.jolt <= 50.0
                && change > 0.0 && change <= 2.0;
            let shown = |seen: &Seen| {
                format!(
                    "{:.0} ms in the air, all four {:.0}, {:.0} N, {:.0} m/s2, leaning {:.1} deg",
                    1e3 * seen.air, 1e3 * seen.flight, seen.most, seen.jolt, seen.leaned
                )
            };
            let name = format!("{:.1} m by {:.0} mm, {how}", shape.width, 1e3 * shape.height);
            report.holds(&name, is_met, &format!("{}; smooth {}; half the timestep {change:.2}%", shown(ribbed), shown(smooth)));
        }
    }
    report.tell_hash("across");
}

impl Seen {
    fn none() -> Seen {
        Seen { air: 0.0, flight: 0.0, most: 0.0, jolt: 0.0, leaned: 0.0, has_fault: false }
    }

    fn add(&mut self, other: &Seen) {
        self.air = self.air.max(other.air);
        self.flight = self.flight.max(other.flight);
        self.most = self.most.max(other.most);
        self.jolt = self.jolt.max(other.jolt);
        self.leaned = self.leaned.max(other.leaned);
        self.has_fault |= other.has_fault;
    }
}

/// A lap counts as long as one wheel is over asphalt or a kerb, so what is below a wheel at a kerb's edge matters.
pub fn edges(car: &Car, report: &mut Report) {
    report.title("where a kerb ends for the rules of the track");
    for kerb in SHAPES {
        let track = field(kerb, 0.0);
        let mut seen = String::new();
        let mut is_met = true;
        for (gap, inside) in [(-0.03, true), (0.03, false)] {
            // The rear axle is up to 2 cm wider than the front one. The right wheels are at the kerb's outer edge, and the left ones beyond it.
            let offset = HALF_WIDTH + kerb.width + gap + 0.5 * car.chassis.front.track;
            let state = sim::standing(car, &track, vec3(200.0, offset, 0.0), math::FORWARD);
            let snapshot = Observer::new(car).begin(car, &track, &state);
            // The right wheels are within 5 cm of the edge, or this tests something else.
            let edge = HALF_WIDTH + kerb.width;
            for i in [1, 3] {
                let wheel = snapshot.body.position + snapshot.body.orientation.rotate(snapshot.wheels[i].centre);
                is_met &= (wheel.y - edge).abs() < 0.05;
            }
            // Half a metre above, the surfaces are the same but no wheel touches, by which `timing` waits for the landing.
            let mut above = state;
            above.chassis.position.z += 0.5;
            let flying = Observer::new(car).begin(car, &track, &above);
            for i in 0..4 {
                is_met &= flying.wheels[i].surface == snapshot.wheels[i].surface;
                is_met &= !flying.wheels[i].is_touching();
            }
            let on = |kind: SurfaceKind| snapshot.wheels.iter().filter(|wheel| wheel.surface == kind).count();
            let (kerbs, beyond) = (on(SurfaceKind::Kerb), on(SurfaceKind::RunOff));
            is_met &= (kerbs, beyond) == if inside { (2, 2) } else { (0, 4) };
            seen.push_str(&format!("{:+.0} mm: {kerbs} on it and {beyond} beyond. ", 1e3 * gap));
        }
        report.holds(&format!("{:.1} m wide", kerb.width), is_met, &seen);
    }
}
