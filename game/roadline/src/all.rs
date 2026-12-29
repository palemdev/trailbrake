//! The racing line that a player may see on the road: dashes where the computer drives, which are of another colour where
//! it brakes.
//!
//! Where it brakes goes by a pace, since who drives slower has to brake earlier. The dashes stay at their places, and
//! only which of them are for braking differs from one pace to the next.

#[cfg(test)]
mod tests;

use driver::Plan;
use math::{Vec3, smooth_step};
use racecraft::Circuit;
use tb_types::TrackPoint;

/// How much of the tyres' grip each pace uses, from the slowest to the quickest.
pub const SHARES: [f64; 9] = [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.88, 0.94, 1.0];

/// About how far it is from one dash to the next along the centreline, in m.
const SPACING: f64 = 5.0;
/// From the car on, in m along the track: there are no dashes before the first, all of each from the second to the third,
/// and none after the last.
const FROM: [f64; 2] = [10.0, 18.0];
const TO: [f64; 2] = [110.0, 160.0];
/// A car brakes if it gets slower by more than this, in m/s^2. Without the brakes, the air and the engine take less.
const BRAKING: f64 = 1.5;
/// Who has to lose less than this, in m/s, only lifts.
const LEAST_LOSS: f64 = 2.5;

/// One on the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// In the world, on the asphalt.
    pub position: Vec3,
    /// Of length 1: the way that one drives, and up from the road.
    pub forward: Vec3,
    pub normal: Vec3,
}

/// One that is to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub dash: Dash,
    /// One brakes here.
    pub brakes: bool,
    /// From 0, where it isn't there, to 1.
    pub solid: f64,
}

#[derive(Clone, Debug)]
struct Pace {
    /// Of a lap by calculation, in s.
    time: f64,
    /// For each dash.
    brakes: Vec<bool>,
}

/// Of one car on one track.
#[derive(Clone, Debug)]
pub struct Line {
    /// Of the track, in m.
    length: f64,
    /// At even distances along the centreline from the start line on.
    dashes: Vec<Dash>,
    /// As in `SHARES`.
    paces: Vec<Pace>,
}

impl Line {
    /// It takes some ms.
    pub fn new(circuit: &Circuit) -> Line {
        let track = circuit.track();
        let length = track.info().length;
        let count = (length / SPACING).round().max(1.0) as usize;
        let place = |i: usize| length * i as f64 / count as f64;
        let on_road = |distance: f64| track.ground_at(TrackPoint { distance, offset: circuit.offset(distance) });
        let dash = |i: usize| {
            let (before, here, after) = (on_road(place(i) - 1.0), on_road(place(i)), on_road(place(i) + 1.0));
            let forward = (after.point - before.point).normalized_or(track.centre(place(i)).forward);
            Dash { position: here.point, forward, normal: here.normal }
        };
        let pace = |share: &f64| {
            let plan = circuit.plan_beside(*share, &[]);
            let braking = braking(&plan);
            let at = |i: usize| braking.get(i * braking.len() / count).copied().unwrap_or(false);
            Pace { time: plan.time, brakes: (0..count).map(at).collect() }
        };
        Line { length, dashes: (0..count).map(dash).collect(), paces: SHARES.iter().map(pace).collect() }
    }

    /// The slowest pace that is quicker than a lap of so many s, or the quickest one. Without a lap it is the slowest one, which
    /// brakes early enough for everybody.
    pub fn pace_for(&self, lap: Option<f64>) -> usize {
        let Some(lap) = lap else { return 0 };
        self.paces.iter().position(|pace| pace.time < lap).unwrap_or(self.paces.len() - 1)
    }

    /// What somebody at this distance along the track sees before them, from the furthest to the nearest. Only the dashes
    /// for braking are there, unless they want to see `all`.
    pub fn ahead(&self, pace: usize, distance: f64, all: bool) -> Vec<Seen> {
        let count = self.dashes.len();
        let mut seen = Vec::new();
        let Some(pace) = self.paces.get(pace) else { return seen };
        if !distance.is_finite() {
            return seen;
        }
        let spacing = self.length / count as f64;
        let distance = distance.rem_euclid(self.length);
        let (first, last) = (((distance + FROM[0]) / spacing) as usize, ((distance + TO[1]) / spacing) as usize);
        // None is there twice on a short track.
        for i in (first..(last + 1).min(first + count)).rev() {
            let away = i as f64 * spacing - distance;
            let solid = smooth_step(FROM[0], FROM[1], away) * (1.0 - smooth_step(TO[0], TO[1], away));
            let brakes = pace.brakes[i % count];
            if solid > 0.0 && (brakes || all) {
                seen.push(Seen { dash: self.dashes[i % count], brakes, solid });
            }
        }
        seen
    }
}

/// For each mark of a lap, whether one brakes there for something that is worth it.
fn braking(plan: &Plan) -> Vec<bool> {
    let marks = &plan.marks;
    let count = marks.len();
    let slows = |i: usize| marks[i % count].acceleration < -BRAKING;
    let mut braking = vec![false; count];
    // From somewhere outside, so that no zone is cut in two.
    let Some(start) = (0..count).find(|i| !slows(*i)) else { return braking };
    let mut i = start;
    while i < start + count {
        let mut end = i;
        while end < start + count && slows(end) {
            end += 1;
        }
        let speed = |at: usize| marks[at % count].speed;
        if end > i && speed(i) - speed(end) > LEAST_LOSS {
            (i..end).for_each(|at| braking[at % count] = true);
        }
        i = end + 1;
    }
    braking
}
