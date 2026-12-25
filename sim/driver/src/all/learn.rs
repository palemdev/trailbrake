//! Practice: a plan gets quicker where the tyres had something left, and slower where they had not enough.

use math::clamp;
use tb_types::Snapshot;

use super::limits::Limits;
use super::plan::Plan;

/// How a lap was at one mark, at its worst there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// `grip_used` of the front and the rear axle, by the wheels' loads.
    pub front: f64,
    pub rear: f64,
    /// From the line in m, never negative.
    pub error: f64,
}

impl Feel {
    pub const NONE: Feel = Feel { front: 0.0, rear: 0.0, error: 0.0 };

    pub fn of(snapshot: &Snapshot, error: f64) -> Feel {
        Feel { front: axle_used(snapshot, 0), rear: axle_used(snapshot, 2), error: error.abs() }
    }

    /// The worse of both.
    pub fn and(&self, other: &Feel) -> Feel {
        Feel {
            front: self.front.max(other.front),
            rear: self.rear.max(other.rear),
            error: self.error.max(other.error),
        }
    }
}

/// The mean of an axle's `grip_used` by its wheels' loads. `left` is the axle's left wheel.
pub fn axle_used(snapshot: &Snapshot, left: usize) -> f64 {
    let (a, b) = (&snapshot.wheels[left], &snapshot.wheels[left + 1]);
    math::divide_or(a.grip_used * a.load + b.grip_used * b.load, a.load + b.load, 0.0)
}

/// How much of the slip at the tyres' peak a driver aims for. Nearly all the force is there already, and the car still
/// answers.
const WANTED: f64 = 0.85;
/// By how much the plan's grip changes for a use of one more or less, and at most in one lap.
const LEARNING: f64 = 0.06;
const MOST_CHANGE: f64 = 0.03;
/// An error of the line above this in m costs grip on the way to it, from so many marks before it on.
const FINE_ERROR: f64 = 0.35;
const ERROR_COST: f64 = 0.03;
const BEFORE: usize = 14;
pub(super) const LEAST_GRIP: f64 = 0.7;
pub(super) const MOST_GRIP: f64 = 1.12;

impl Plan {
    /// Goes by one lap, which has a `Feel` for each mark. `share` is how much of the usual step to take, up to 1.
    pub fn learn(&mut self, limits: &Limits, lap: &[Feel], share: f64) {
        let count = self.marks.len();
        if lap.len() != count || count == 0 {
            return;
        }
        let mut changes = Vec::with_capacity(count);
        for feel in lap {
            changes.push(clamp(LEARNING * (WANTED - feel.front.max(feel.rear)), -MOST_CHANGE, MOST_CHANGE));
        }
        for i in 0..count {
            let over = lap[i].error - FINE_ERROR;
            if over > 0.0 {
                let cost = clamp(ERROR_COST * over, 0.0, MOST_CHANGE);
                for back in 0..BEFORE.min(count) {
                    let at = (i + count - back) % count;
                    changes[at] = changes[at].min(-cost);
                }
            }
        }
        // A change of grip from one mark to the next would only be another jerk.
        for i in 0..count {
            let mut sum = 0.0;
            for k in 0..7 {
                sum += changes[(i + 3 * count + k - 3) % count];
            }
            self.marks[i].grip = clamp(self.marks[i].grip + clamp(share, 0.0, 1.0) * sum / 7.0, LEAST_GRIP, MOST_GRIP);
        }
        self.pace(limits);
    }
}
