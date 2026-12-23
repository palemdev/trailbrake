//! What the camera follows with some delay: the direction that it looks in, and the car's height.
//!
//! The camera's distance from the car isn't damped, so the car never runs away from it.

use s2_chassis::ChassisState;
use s2_math::{clamp, vec3, Vec3};

use super::pose::wrapped;

/// How fast the springs settle, in rad/s. After three times the inverse, a fifth of a step is left.
const DIRECTION_RATE: f64 = 9.0;
const HEIGHT_RATE: f64 = 7.0;
/// How much of the angle between heading and travel the camera takes over. The rest is what the car is seen to
/// slide by across the picture.
const TRAVEL_SHARE: f64 = 0.7;
/// Beyond this angle, in rad, the camera gives back what it took over, evenly up to a car that goes straight backwards.
/// If it did so within a few degrees, every spin would throw the picture round.
const WIDEST: f64 = std::f64::consts::PI / 3.0;
/// The direction of travel counts from the first of these speeds, and fully from the second. So it doesn't when the
/// car stands.
const SLOW: f64 = 2.0;
const FAST: f64 = 8.0;

/// A critically damped spring to a target that moves, solved exactly for a target that moves evenly during each
/// frame. So the result depends hardly on the frame rate, and there is no lag behind an even motion.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spring {
    pub value: f64,
    /// Per second.
    pub speed: f64,
    pub target: f64,
}

impl Spring {
    pub fn at(target: f64) -> Spring {
        Spring { value: target, speed: 0.0, target }
    }

    pub fn advanced(&self, target: f64, rate: f64, seconds: f64) -> Spring {
        if !(seconds > 1e-6) {
            // The next frame covers this one.
            return *self;
        }
        let target_speed = (target - self.target) / seconds;
        // Without its even motion, the target stands still, and this is the distance to it.
        let gap = self.value - self.target;
        let pull = self.speed - target_speed + rate * gap;
        let fade = (-rate * seconds).exp();
        let gap_after = (gap + pull * seconds) * fade;
        let gap_speed = pull * fade - rate * gap_after;
        Spring { value: target + gap_after, speed: target_speed + gap_speed, target }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Follow {
    epoch: u64,
    /// Radians from x towards y.
    direction: Spring,
    height: Spring,
}

impl Follow {
    /// A level unit vector.
    pub fn direction(&self) -> Vec3 {
        vec3(self.direction.value.cos(), self.direction.value.sin(), 0.0)
    }

    /// Of the body's centre of mass, without its fast bounces.
    pub fn height(&self) -> f64 {
        self.height.value
    }
}

/// `before` counts only if it is of the same epoch.
pub(super) fn advance(before: &Option<Follow>, epoch: u64, chassis: &ChassisState, seconds: f64) -> Follow {
    let direction = direction_of(chassis);
    let height = chassis.position.z;
    if let Some(follow) = before {
        if follow.epoch == epoch {
            let old = follow.direction;
            let next = old.advanced(old.target + wrapped(direction - old.target), DIRECTION_RATE, seconds);
            // Keeps the numbers small however often the car turns round.
            let turns = next.target - wrapped(next.target);
            return Follow {
                epoch,
                direction: Spring { value: next.value - turns, speed: next.speed, target: next.target - turns },
                height: follow.height.advanced(height, HEIGHT_RATE, seconds),
            };
        }
    }
    Follow { epoch, direction: Spring::at(direction), height: Spring::at(height) }
}

/// Between where the car points and where it goes.
fn direction_of(chassis: &ChassisState) -> f64 {
    let ahead = chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
    let heading = ahead.y.atan2(ahead.x);
    let (sin, cos) = (heading.sin(), heading.cos());
    let forward = chassis.velocity.x * cos + chassis.velocity.y * sin;
    let left = chassis.velocity.y * cos - chassis.velocity.x * sin;
    let weight = smooth_step(SLOW, FAST, (forward * forward + left * left).sqrt());
    if weight > 0.0 { heading + TRAVEL_SHARE * weight * taken_over(left.atan2(forward)) } else { heading }
}

/// The part of the angle between heading and travel that the camera takes its share of. Both are from -pi to pi.
fn taken_over(slide: f64) -> f64 {
    let size = slide.abs();
    if size <= WIDEST {
        return slide;
    }
    let rest = WIDEST * (std::f64::consts::PI - size) / (std::f64::consts::PI - WIDEST);
    if slide < 0.0 { -rest } else { rest }
}

/// From 0 at `low` to 1 at `high`, level at both.
pub(super) fn smooth_step(low: f64, high: f64, x: f64) -> f64 {
    let share = clamp((x - low) / (high - low), 0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}
