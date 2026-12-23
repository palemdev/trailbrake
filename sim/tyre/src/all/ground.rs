//! Ground that gives way, such as gravel. Its rolling resistance tells how deep a wheel sinks into it.
//!
//! On hard ground the tread bends before it slides, so little slip makes much force. On loose ground the ground itself
//! shears, and that takes several times the slip. A wheel also pushes a wedge of stones ahead of it, whether it rolls or
//! not. Hard ground is left exactly as it is.

use super::slip::Motion;
use math::clamp;

/// Ground with less rolling resistance than this is hard. Asphalt has 0.01 to 0.015, and a gravel road 0.02 to 0.05.
const HARDEST: f64 = 0.03;
/// Ground is as loose as it gets with this much more, and then has this much less slip stiffness.
const LOOSE_SPAN: f64 = 0.05;
const LOST_STIFFNESS: f64 = 0.8;
/// The speed in m/s at which half of the wedge pushes back. It fades out so that a car can come to rest.
const WEDGE_SPEED: f64 = 0.5;

/// The rolling resistance beyond that of hard ground.
fn excess(rolling_resistance: f64) -> f64 {
    (rolling_resistance - HARDEST).max(0.0)
}

/// What is left of the slip stiffness, 1 on hard ground.
pub(super) fn firmness(rolling_resistance: f64) -> f64 {
    1.0 - LOST_STIFFNESS * clamp(excess(rolling_resistance) / LOOSE_SPAN, 0.0, 1.0)
}

/// The force of the wedge on the tyre, forward and to the left. It is against the hub's motion.
///
/// A wheel that rolls freely has to turn against its rolling resistance, and its slip takes care of the difference. So
/// this doesn't add to the resistance of a rolling wheel, only to that of one that slides.
pub(super) fn wedge(rolling_resistance: f64, load: f64, motion: &Motion) -> (f64, f64) {
    let excess = excess(rolling_resistance);
    if !(excess > 0.0) {
        return (0.0, 0.0);
    }
    let speed = (motion.forward * motion.forward + motion.left * motion.left).sqrt();
    let per_speed = excess * load / (speed + WEDGE_SPEED);
    (-per_speed * motion.forward, -per_speed * motion.left)
}
