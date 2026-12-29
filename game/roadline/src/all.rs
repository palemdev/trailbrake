//! The racing line that a player may see on the road: dashes where the computer drives, whose colour says
//! whether the car has to brake.
//!
//! That goes by the car's speed, and by a pace, since who drives slower brakes earlier and less hard. The dashes stay at
//! their places.

#[cfg(test)]
mod tests;

use driver::{Limits, Mark, Plan, Spot, braked_caps};
use math::{Vec3, blend, divide_or, smooth_step};
use racecraft::Circuit;
use tb_types::TrackPoint;

/// How much of the tyres' grip each pace uses, from the slowest to the quickest.
pub const SHARES: [f64; 9] = [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.88, 0.94, 1.0];

/// The pace of who has no lap yet, in `SHARES`.
const USUAL: usize = 4;

/// The share of the pace's own braking that a car needs from now on to be slow enough at a dash: from the first to the
/// second its colour goes from calm to that for braking, and from the third to the fourth on to that for far too fast.
const BRAKE: [f64; 2] = [0.55, 0.92];
const TOO_FAST: [f64; 2] = [1.15, 1.6];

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
    /// 0 if the car is slow enough for it, 1 if it's time to brake, up to 2 if the car is far too fast.
    pub heat: f64,
    /// From 0, where it isn't there, to 1.
    pub solid: f64,
}

#[derive(Clone, Debug)]
struct Pace {
    /// Of a lap by calculation, in s.
    time: f64,
    /// For each dash.
    places: Vec<Place>,
}

/// What a pace wants at a dash.
#[derive(Clone, Copy, Debug)]
struct Place {
    /// One brakes here.
    brakes: bool,
    /// The greatest speed in m/s from which all that follows can still be made.
    cap: f64,
    /// The share of the tyres' grip, and gravity's pull along the line in m/s^2.
    grip: f64,
    pull: f64,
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
    /// Of the car.
    limits: Limits,
}

impl Line {
    /// It takes some ms. `limits` are those of the circuit's car.
    pub fn new(circuit: &Circuit, limits: Limits) -> Line {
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
            let spot = |mark: &Mark| Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip: mark.grip };
            let caps = braked_caps(&limits, &plan.marks.iter().map(spot).collect::<Vec<Spot>>());
            let at = |i: usize| {
                let past = i as f64 * caps.len() as f64 / count as f64;
                let mark = (past as usize).min(caps.len() - 1);
                let Mark { grip, slope, .. } = plan.marks[mark];
                let cap = blend(caps[mark], caps[(mark + 1) % caps.len()], past - mark as f64);
                Place { brakes: braking[mark], cap, grip, pull: slope.along }
            };
            Pace { time: plan.time, places: (0..count).map(at).collect() }
        };
        let paces = SHARES.iter().map(pace).collect();
        Line { length, dashes: (0..count).map(dash).collect(), paces, limits }
    }

    /// The slowest pace that is quicker than a lap of so many s, or the quickest one. Without a lap it is one in the middle.
    pub fn pace_for(&self, lap: Option<f64>) -> usize {
        let Some(lap) = lap else { return USUAL };
        self.paces.iter().position(|pace| pace.time < lap).unwrap_or(self.paces.len() - 1)
    }

    /// What somebody at this distance along the track, and with this speed in m/s, sees before them, from the furthest to the
    /// nearest. Unless they want to see `all`, only those are there where one brakes at this pace, or has to at this speed.
    pub fn ahead(&self, pace: usize, distance: f64, speed: f64, all: bool) -> Vec<Seen> {
        let count = self.dashes.len();
        let mut seen = Vec::new();
        let Some(pace) = self.paces.get(pace) else { return seen };
        if !distance.is_finite() || !speed.is_finite() {
            return seen;
        }
        let spacing = self.length / count as f64;
        let distance = distance.rem_euclid(self.length);
        let (first, last) = (((distance + FROM[0]) / spacing) as usize, ((distance + TO[1]) / spacing) as usize);
        // None is there twice on a short track.
        for i in (first..(last + 1).min(first + count)).rev() {
            let away = i as f64 * spacing - distance;
            let solid = smooth_step(FROM[0], FROM[1], away) * (1.0 - smooth_step(TO[0], TO[1], away));
            let place = &pace.places[i % count];
            let heat = self.heat(place, away, speed);
            let solid = if all || place.brakes { solid } else { solid * heat.min(1.0) };
            if solid > 0.0 {
                seen.push(Seen { dash: self.dashes[i % count], heat, solid });
            }
        }
        seen
    }

    /// As in `Seen`, for a place so many m away.
    fn heat(&self, place: &Place, away: f64, speed: f64) -> f64 {
        if speed <= place.cap {
            return 0.0;
        }
        // Halfway between now and there. In a turn there is less, which the cap knows of.
        let row = self.limits.at(0.5 * (speed + place.cap));
        let own = row.brake * place.grip + row.resistance - place.pull;
        let needed = divide_or(speed * speed - place.cap * place.cap, 2.0 * away, 0.0);
        let share = needed / own.max(0.5);
        smooth_step(BRAKE[0], BRAKE[1], share) + smooth_step(TOO_FAST[0], TOO_FAST[1], share)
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
