//! From the tyres to the two motors of a gamepad.

use play::Snapshot;
use s2_math::clamp;

/// The slips at which the tyres of `spikes/s2/data/roadster.car` push hardest: the slip ratio, and the tangent of
/// the slip angle.
const PEAK_RATIO: f64 = 0.12;
const PEAK_TANGENT: f64 = 0.16;
/// The motors start a little before the peak, and give all they have at this many times the peak.
const START: f64 = 0.9;
const FULL: f64 = 3.0;
/// A tyre with less load than this, in N, counts for less, since it hardly holds the car.
const LOAD: f64 = 1000.0;
/// A car that stands or creeps, in m/s, has slip that means nothing.
const CREEPING: f64 = 1.0;
const MOVING: f64 = 4.0;

/// The strengths of the low and the high motor, from 0 to 1. The low one hums when the front tyres slide or lock, and
/// the high one buzzes when the rear ones slide or spin, so the driver can tell which end is going.
pub fn rumble(snapshot: &Snapshot) -> (f64, f64) {
    if snapshot.state.fault.is_some() {
        return (0.0, 0.0);
    }
    let speed = snapshot.state.chassis.velocity.length();
    let share = clamp((speed - CREEPING) / (MOVING - CREEPING), 0.0, 1.0);
    let front = sliding(snapshot, 0).max(sliding(snapshot, 1));
    let rear = sliding(snapshot, 2).max(sliding(snapshot, 3));
    (share * front, share * rear)
}

/// How much one tyre slides, from 0 to 1. A number that isn't finite counts as none.
fn sliding(snapshot: &Snapshot, wheel: usize) -> f64 {
    let tyre = &snapshot.state.tyres[wheel];
    let (ratio, tangent) = (tyre.slip_ratio / PEAK_RATIO, tyre.slip_tangent / PEAK_TANGENT);
    let slip = (ratio * ratio + tangent * tangent).sqrt();
    clamp((slip - START) / (FULL - START), 0.0, 1.0) * clamp(snapshot.feedback.loads[wheel] / LOAD, 0.0, 1.0)
}
