//! Whether the checks themselves can fail: that a ribbed kerb has ribs and a smooth one none, that the time on a kerb is
//! counted, and that a stop which is too long is refused.

use math::vec3;
use sim::Car;
use tb_types::{Road, Segment, DT};

use crate::along::beside;
use crate::field::{field, Kerb, HALF_WIDTH};
use crate::pedals::is_short;
use crate::report::Report;
use crate::trip::{pedals, Line, Trip};
use crate::{KMH, RIBS, SHAPES};

pub fn controls(car: &Car, report: &mut Report) {
    report.title("what the checks below go by");
    let mut is_met = true;
    for kerb in [SHAPES[0], SHAPES[1], SHAPES[2], Kerb::wide(RIBS)] {
        for (kerb, expected) in [(kerb.smooth(), 0.0), (kerb, 0.008)] {
            let top = vec3(200.0, HALF_WIDTH + kerb.top(), 0.0);
            let mut near = Segment::UNKNOWN;
            let under = field(kerb, 0.0).under(top, &mut near);
            is_met &= (under.rib_height - expected).abs() < 1e-9;
        }
    }
    report.holds("ribs", is_met, "8 mm on ribbed kerbs, and none on the smooth ones that they are compared with");

    let kerb = Kerb::wide(RIBS);
    let track = field(kerb, 0.0);
    let share = |offset: f64| {
        let line = Line { offset };
        let mut trip = Trip::new(car, &track, vec3(100.0, offset, 0.0), math::FORWARD, 100.0 * KMH, DT);
        while trip.seconds < 0.5 && trip.step(pedals(trip.steer(&line), trip.hold(100.0 * KMH), 0.0), None) {}
        trip.on_kerb()
    };
    let (middle, side) = (share(0.0), share(beside(car, &kerb)));
    let detail = format!("{:.0}% of the time in the middle of the road, {:.0}% beside it", 100.0 * middle, 100.0 * side);
    report.holds("time on a kerb", middle == 0.0 && side == 1.0, &detail);

    // In m: on ribs, on a smooth kerb and with locked wheels.
    let is_met = is_short(111.0, 100.0, 150.0) && !is_short(113.0, 100.0, 150.0) && !is_short(105.0, 100.0, 104.0);
    report.holds("stops", is_met, "13% longer than on a smooth kerb is too long, and so is one longer than with locked wheels");
}
