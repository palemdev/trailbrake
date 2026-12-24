//! The speeds for a part of the lap, from a car's own speed on.

use super::limits::Limits;
use super::profile::{accelerating, braking, held, turning_speed, Spot, LEAST_SPEED};

/// How the car comes into the window.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// In m/s.
    pub speed: f64,
    /// From 0 on.
    pub gear: usize,
    /// The share of the air's drag that the car feels, which is 1 without another car ahead.
    pub air: f64,
}

/// What the air takes less than usual, in m/s^2.
fn saved(limits: &Limits, speed: f64, air: f64) -> f64 {
    (1.0 - air) * (limits.at(speed).resistance - limits.at(0.0).resistance)
}

/// The greatest speed at each spot of a closed line from which all later bends can still be made, by the brakes alone.
pub fn braked_caps(limits: &Limits, spots: &[Spot]) -> Vec<f64> {
    let count = spots.len();
    let mut caps: Vec<f64> = spots.iter().map(|spot| turning_speed(limits, spot)).collect();
    // The second round knows what comes after the end of the first.
    for back in 1..2 * count {
        let own = (2 * count - 1 - back) % count;
        let next = (own + 1) % count;
        caps[own] = caps[own].min(before(limits, spots, own, next, caps[next], 1.0));
    }
    caps
}

fn before(limits: &Limits, spots: &[Spot], own: usize, next: usize, speed: f64, air: f64) -> f64 {
    let held = held(limits, &spots[next], speed);
    let slowing = braking(limits, &spots[next], &held) - saved(limits, speed, air);
    (speed * speed + 2.0 * slowing * spots[own].spacing).max(LEAST_SPEED * LEAST_SPEED).sqrt()
}

/// The speeds at `spots`, which are an open piece of a line, into `speeds`. The last one is at most `last`. A car that
/// comes in too fast for the first spot gets the speed that it should have there.
pub fn window(limits: &Limits, spots: &[Spot], entry: &Entry, last: f64, speeds: &mut Vec<f64>) {
    speeds.clear();
    for spot in spots {
        speeds.push(turning_speed(limits, spot));
    }
    let count = spots.len();
    if count == 0 {
        return;
    }
    speeds[count - 1] = speeds[count - 1].min(last);
    for own in (0..count - 1).rev() {
        speeds[own] = speeds[own].min(before(limits, spots, own, own + 1, speeds[own + 1], entry.air));
    }
    speeds[0] = speeds[0].min(entry.speed.max(LEAST_SPEED));
    let (mut gear, mut shifting) = (entry.gear, 0.0);
    for own in 0..count - 1 {
        let speed = speeds[own];
        let now = limits.next_gear(gear, speed);
        if now > gear {
            shifting = limits.shift_time;
        }
        gear = now;
        let held = held(limits, &spots[own], speed);
        let gained = accelerating(limits, &spots[own], &held, gear, shifting > 0.0) + saved(limits, speed, entry.air);
        let reached = (speed * speed + 2.0 * gained * spots[own].spacing).max(LEAST_SPEED * LEAST_SPEED).sqrt();
        speeds[own + 1] = speeds[own + 1].min(reached);
        shifting -= 2.0 * spots[own].spacing / (speed + speeds[own + 1]);
    }
}
