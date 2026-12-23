//! How the car moves, as far as the filter goes by it.

use math::clamp_finite;
use tb_types::{Snapshot, Wheel};

/// Slower than this in m/s, a tyre's slip is only its twist, which also holds a parked car.
const CREEPING: f64 = 3.0;
/// Of a wheel's share of the grip. More than this is all the same: it is locked.
const MOST_USED: f64 = 10.0;

/// What a driver feels in the seat and through the wheel. Everything is positive to the left, in the body's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Of the centre of mass along the body and to its left, in m/s.
    pub forward: f64,
    pub sideways: f64,
    /// In rad/s.
    pub yaw_rate: f64,
    /// How much of the slip with the most force the brakes take, as `Wheel::grip_used` counts it, at the wheel that has
    /// to keep rolling and is nearest to locking, which it does above 1. 0 at a walking pace.
    pub braking: f64,
}

impl Motion {
    pub const REST: Motion = Motion { forward: 0.0, sideways: 0.0, yaw_rate: 0.0, braking: 0.0 };

    /// Straight ahead, with tyres that hold.
    pub fn straight(speed: f64) -> Motion {
        Motion { forward: speed, ..Motion::REST }
    }

    pub fn of(snapshot: &Snapshot) -> Motion {
        let to_body = snapshot.body.orientation.inverse();
        let velocity = to_body.rotate(snapshot.body.velocity);
        let [a, b, c, d] = &snapshot.wheels;
        // With one side on the grass, a pedal for the worse front wheel hardly brakes, so the better one decides. The
        // rear wheels have to keep rolling, or nothing holds the car straight.
        let (left, right) = (braking_of(a), braking_of(b));
        let front = if a.surface == b.surface { left.max(right) } else { left.min(right) };
        let braking = front.max(braking_of(c)).max(braking_of(d));
        Motion {
            forward: velocity.x,
            sideways: velocity.y,
            yaw_rate: to_body.rotate(snapshot.body.angular_velocity).z,
            braking: if velocity.x > CREEPING { braking } else { 0.0 },
        }
    }

    /// Over the ground, in m/s.
    pub(super) fn speed(&self) -> f64 {
        (self.forward * self.forward + self.sideways * self.sideways).sqrt()
    }
}

/// The part of the grip used that comes from turning slower than the road. A wheel in the air has none.
fn braking_of(wheel: &Wheel) -> f64 {
    let (ratio, tangent) = (wheel.slip_ratio, wheel.slip_tangent);
    if !(ratio < 0.0) || !wheel.is_touching() {
        return 0.0;
    }
    let share = math::divide_or(-ratio, (ratio * ratio + tangent * tangent).sqrt(), 0.0);
    clamp_finite(wheel.grip_used * share, 0.0, MOST_USED)
}
