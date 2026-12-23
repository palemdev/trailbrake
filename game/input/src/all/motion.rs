//! How the car moves, as far as the filter goes by it.

use math::{blend, clamp_finite, smooth_step};
use tb_types::{Snapshot, SurfaceKind, Wheel};

/// Slower than this in m/s, a tyre's slip is only its twist, which also holds a parked car.
const CREEPING: f64 = 3.0;
/// With one side on grass or gravel, the brakes pull the car to the other one. Turning at this many rad/s, the driver
/// brakes only as hard as the worse side holds.
const PULLED: f64 = 0.4;
/// Of a wheel's share of the grip. More than this is all the same: it is locked.
pub(super) const MOST_USED: f64 = 10.0;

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
        let yaw_rate = to_body.rotate(snapshot.body.angular_velocity).z;
        // With one side on the grass, a pedal for the worse front wheel hardly brakes, so the better one decides, and
        // the worse one the more the faster that turns the car. The rear wheels have to keep rolling, or nothing holds
        // the car straight.
        let (left, right) = (braking_of(a), braking_of(b));
        let (better, worse) = (left.min(right), left.max(right));
        let pulled = if is_loose(a) == is_loose(b) { 1.0 } else { smooth_step(0.0, PULLED, yaw_rate.abs()) };
        let braking = blend(better, worse, pulled).max(braking_of(c)).max(braking_of(d));
        Motion {
            forward: velocity.x,
            sideways: velocity.y,
            yaw_rate,
            braking: if velocity.x > CREEPING { braking } else { 0.0 },
        }
    }

    /// Over the ground, in m/s.
    pub(super) fn speed(&self) -> f64 {
        (self.forward * self.forward + self.sideways * self.sideways).sqrt()
    }
}

/// Whether the wheel is on ground that holds much less than asphalt.
fn is_loose(wheel: &Wheel) -> bool {
    match wheel.surface {
        SurfaceKind::Grass | SurfaceKind::Gravel => true,
        SurfaceKind::Asphalt | SurfaceKind::Kerb | SurfaceKind::RunOff => false,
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
