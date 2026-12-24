//! How fast one can be along a line: as fast as the tyres hold in each bend, and in between as hard on the brakes and
//! on the throttle as what they have left allows.

use math::{clamp, divide_or};
use tb_types::GRAVITY;

use super::limits::{Limits, Slope};

/// One place on the line.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// To the next place in m.
    pub spacing: f64,
    /// Of the line in 1/m as seen from above, positive in a left turn.
    pub bend: f64,
    pub slope: Slope,
    /// How much of the tyres' grip to use, 1 being all of it.
    pub grip: f64,
}

/// No bend is slower than this in m/s, whatever the line does.
pub(super) const LEAST_SPEED: f64 = 3.0;
const MOST_SPEED: f64 = 110.0;

/// What the tyres hold at one place and speed, as accelerations in m/s^2.
pub(super) struct Held {
    /// What the turn leaves of the brakes and of the push.
    brake_left: f64,
    push_left: f64,
    /// By how much the ground presses harder than on a level road.
    scale: f64,
    speed: f64,
    /// What the tyres give to the left.
    sideways: f64,
}

pub(super) fn held(limits: &Limits, spot: &Spot, speed: f64) -> Held {
    let row = limits.at(speed);
    let (sideways, _) = spot.slope.turned(spot.bend, speed);
    let scale = spot.grip * limits.pressed(&spot.slope, spot.bend, speed);
    let used = divide_or(sideways, row.turn * scale, 0.0);
    let (brake_left, push_left) = limits.left_in_turn(used);
    Held { brake_left, push_left, scale, speed, sideways }
}

/// The greatest speed at which the tyres hold the bend.
pub(super) fn turning_speed(limits: &Limits, spot: &Spot) -> f64 {
    let bend = spot.bend.abs();
    let side = if spot.bend < 0.0 { -1.0 } else { 1.0 };
    let mut speed: f64 = 30.0;
    // Grip hardly depends on the speed, so this settles at once.
    for _ in 0..6 {
        let most = spot.grip * limits.turn_on(&spot.slope, spot.bend, speed) - side * GRAVITY * spot.slope.sin;
        let squared = divide_or(most.max(0.0), bend * spot.slope.cos, MOST_SPEED * MOST_SPEED);
        speed = clamp(squared.sqrt(), LEAST_SPEED, MOST_SPEED);
    }
    speed
}

/// The hardest braking, positive, on the way to a place where the speed is known.
pub(super) fn braking(limits: &Limits, spot: &Spot, held: &Held) -> f64 {
    let row = limits.at(held.speed);
    row.brake * held.scale * held.brake_left + row.resistance - spot.slope.along
}

pub(super) struct Profile {
    /// In m/s at each place.
    pub(super) speeds: Vec<f64>,
    /// In s, once round.
    pub(super) time: f64,
    /// The sum of the squares of what the acceleration to the side changes by from each place to the next.
    pub(super) roughness: f64,
}

/// `spots` go once round a closed line.
pub(super) fn profile(limits: &Limits, spots: &[Spot]) -> Profile {
    let count = spots.len();
    let mut speeds = Vec::with_capacity(count);
    let mut slowest = 0;
    for i in 0..count {
        speeds.push(turning_speed(limits, &spots[i]));
        if speeds[i] < speeds[slowest] {
            slowest = i;
        }
    }
    // The slowest bend is as slow whatever comes before and after it, so both passes start there.
    let mut own = slowest;
    for _ in 1..count {
        let next = own;
        own = if own == 0 { count - 1 } else { own - 1 };
        let held = held(limits, &spots[next], speeds[next]);
        let slowing = braking(limits, &spots[next], &held);
        let squared = speeds[next] * speeds[next] + 2.0 * slowing * spots[own].spacing;
        speeds[own] = speeds[own].min(squared.max(LEAST_SPEED * LEAST_SPEED).sqrt());
    }
    let mut gear = limits.gear_at(speeds[slowest]);
    let mut shifting = 0.0;
    let mut time = 0.0;
    let mut roughness = 0.0;
    let mut before = held(limits, &spots[slowest], speeds[slowest]).sideways;
    own = slowest;
    for _ in 0..count {
        let next = if own + 1 == count { 0 } else { own + 1 };
        let speed = speeds[own];
        let now = limits.next_gear(gear, speed);
        // Only a shift up costs anything, since one brakes while shifting down.
        if now > gear {
            shifting = limits.shift_time;
        }
        gear = now;
        let held = held(limits, &spots[own], speed);
        roughness += (held.sideways - before) * (held.sideways - before);
        before = held.sideways;
        let gained = accelerating(limits, &spots[own], &held, gear, shifting > 0.0);
        let squared = speed * speed + 2.0 * gained * spots[own].spacing;
        let reached = squared.max(LEAST_SPEED * LEAST_SPEED).sqrt();
        // The slowest place keeps its speed.
        if next != slowest && reached < speeds[next] {
            speeds[next] = reached;
        }
        let taken = 2.0 * spots[own].spacing / (speed + speeds[next]);
        shifting -= taken;
        time += taken;
        own = next;
    }
    Profile { speeds, time, roughness }
}

pub(super) fn accelerating(limits: &Limits, spot: &Spot, held: &Held, gear: usize, is_shifting: bool) -> f64 {
    let row = limits.at(held.speed);
    if is_shifting || limits.gears.is_empty() {
        return spot.slope.along - row.resistance;
    }
    let (open, _) = limits.forces(gear, held.speed);
    let by_engine = (open - row.resistance * limits.mass) / limits.gears[gear].mass;
    let by_grip = row.push * held.scale * held.push_left - row.resistance;
    by_engine.min(by_grip) + spot.slope.along
}
