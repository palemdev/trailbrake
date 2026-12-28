//! The driver's plan, changed so that it leads to a wish.

use driver::Plan;
use math::clamp;
use racecraft::Circuit;

/// The change is complete so long before the place, in s, since that is where a lead-in begins.
pub(super) const LEAD: f64 = 2.6;
/// It takes so long to come, and so long to go after the place: to the side, and in speed.
pub(super) const COMES: f64 = 3.0;
const GOES: f64 = 2.5;
const SPEED_GOES: f64 = 1.5;

/// A change of the usual plan.
#[derive(Clone, Copy, Debug)]
pub(super) struct Change {
    /// Where it is complete, in m from the start line.
    pub(super) place: f64,
    /// The usual speed there, by which the times above become distances.
    pub(super) usual: f64,
    /// So far to the left in m, and so many times as fast.
    pub(super) beside: f64,
    pub(super) times: f64,
}

/// From 0 to 1 without a corner.
fn eased(share: f64) -> f64 {
    let share = clamp(share, 0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

impl Change {
    /// How much of it there is at a place, if it goes within `goes` seconds.
    fn share(&self, place: f64, length: f64, goes: f64) -> f64 {
        let after = (place - self.place + 0.5 * length).rem_euclid(length) - 0.5 * length;
        let time = math::divide_or(after, self.usual, 0.0);
        if time < 0.0 { eased((time + LEAD + COMES) / COMES) } else { 1.0 - eased(time / goes) }
    }

    /// `usual` is the plan without a change, for the same share of the grip.
    pub(super) fn plan(&self, circuit: &Circuit, share: f64, usual: &Plan) -> Plan {
        let length = circuit.track().info().length;
        let beside: Vec<f64> = usual.marks.iter().map(|mark| self.beside * self.share(mark.distance, length, GOES)).collect();
        let mut plan = circuit.plan_beside(share, &beside);
        for mark in &mut plan.marks {
            mark.speed *= 1.0 + (self.times - 1.0) * self.share(mark.distance, length, SPEED_GOES);
        }
        // The driver goes by both, so they have to fit.
        let count = plan.marks.len();
        for i in 0..count {
            let (from, to) = (plan.marks[i].speed, plan.marks[(i + 1) % count].speed);
            plan.marks[i].acceleration = math::divide_or(to * to - from * from, 2.0 * plan.marks[i].spacing, 0.0);
        }
        plan
    }
}
