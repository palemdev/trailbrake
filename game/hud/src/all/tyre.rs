//! How near each tyre is to the end of its grip, and whether heat or cold takes some of it.

use tb_types::{AxleInfo, Wheel};

/// Of the slip that gives the most force: where a tyre comes near its limit, and where it clearly slides. Between
/// them the force hardly changes.
const NEAR: f64 = 0.75;
const SLIDING: f64 = 1.2;
/// Below this speed in m/s a wheel isn't called locked, and one that doesn't turn either isn't sliding.
const SLOW: f64 = 1.0;
/// A wheel is locked if its tread moves at less than this share of the car's speed.
const LOCKED_SHARE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Calm,
    Near,
    /// Beyond the slip with the most force, to the side, under power or under braking.
    Sliding,
    /// The brakes hold the wheel still while the car moves.
    Locked,
}

/// `speed` is the car's in m/s, and `radius` the wheel's in m.
pub(super) fn grip(wheel: &Wheel, speed: f64, radius: f64) -> Grip {
    let tread = wheel.spin.abs() * radius;
    // At rest the slip is the twist of a tyre that holds the car, and in the air it means nothing.
    if !wheel.is_touching() || !(speed > SLOW || tread > SLOW) {
        Grip::Calm
    } else if speed > SLOW && tread < LOCKED_SHARE * speed && wheel.grip_used > SLIDING {
        Grip::Locked
    } else if wheel.grip_used > SLIDING {
        Grip::Sliding
    } else if wheel.grip_used > NEAR {
        Grip::Near
    } else {
        Grip::Calm
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Warmth {
    Cold,
    /// It has nearly all its grip.
    Right,
    Hot,
}

pub(super) fn warmth(wheel: &Wheel, axle: &AxleInfo) -> Warmth {
    if wheel.tread_temperature < axle.warm_from {
        Warmth::Cold
    } else if wheel.tread_temperature > axle.warm_to {
        Warmth::Hot
    } else {
        Warmth::Right
    }
}
