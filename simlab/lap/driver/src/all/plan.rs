//! The lap as it should be: where to drive, and how fast at each place.

use math::{clamp, divide_or, Vec3, FORWARD, LEFT};

use super::course::{Course, Station};
use super::limits::{Limits, Slope};
use super::line::{curvature, distance, place, racing_line, room, Room};
use super::profile::{profile, Profile, Spot};

/// How a driver drives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// From the middle of the car to the edge of the asphalt in m, at least.
    pub margin: f64,
    /// The share of the tyres' grip that the plan uses.
    pub grip: f64,
    /// How often to go over the line for a quicker one. Each round takes about as long as the whole rest of the plan.
    pub rounds: usize,
    /// Whether the line may put the wheels of one side on top of the kerbs.
    pub uses_kerbs: bool,
}

impl Style {
    /// At the limit, with both wheels of a side on the asphalt.
    pub const FAST: Style = Style { margin: 1.15, grip: 1.0, rounds: 6, uses_kerbs: false };
    /// The same, but with the kerbs as a part of the road.
    pub const KERBS: Style = Style { uses_kerbs: true, ..Style::FAST };
}

/// One place on the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Along the centreline in m, and from it to the left.
    pub distance: f64,
    pub offset: f64,
    pub position: Vec3,
    /// Of length 1, along the line.
    pub forward: Vec3,
    /// To the next mark in m.
    pub spacing: f64,
    /// Of the line in 1/m as seen from above, positive in a left turn.
    pub bend: f64,
    pub slope: Slope,
    /// The share of the tyres' grip to use here.
    pub grip: f64,
    /// In m/s, and what it changes by until the next mark in m/s^2.
    pub speed: f64,
    pub acceleration: f64,
}

/// Once round, from the start line on.
#[derive(Clone, Debug)]
pub struct Plan {
    pub marks: Vec<Mark>,
    /// What the lap would take in s if the car did all that the plan says.
    pub time: f64,
}

impl Plan {
    pub fn new(course: &Course, limits: &Limits, style: &Style) -> Plan {
        let mut offsets = racing_line(course, style.margin);
        quicken(course, limits, style, &mut offsets);
        Plan::along(course, limits, &offsets, style.grip)
    }

    /// The plan for a line that is given by its offset at each station.
    pub fn along(course: &Course, limits: &Limits, offsets: &[f64], grip: f64) -> Plan {
        let points = points_of(course, offsets);
        let spots = spots_of(&course.stations, &points, grip);
        let bends = even(&spots);
        let count = spots.len();
        let mut marks = Vec::with_capacity(count);
        for i in 0..count {
            let (before, after) = (points[(i + count - 1) % count], points[(i + 1) % count]);
            marks.push(Mark {
                distance: course.length * i as f64 / count as f64,
                offset: offsets[i],
                position: points[i],
                forward: (after - before).normalized_or(FORWARD),
                spacing: spots[i].spacing,
                bend: bends[i],
                slope: spots[i].slope,
                grip,
                speed: 0.0,
                acceleration: 0.0,
            });
        }
        let mut plan = Plan { marks, time: 0.0 };
        plan.pace(limits);
        plan
    }

    /// Works the speeds out again, after a change of the marks' `grip`.
    pub fn pace(&mut self, limits: &Limits) {
        let count = self.marks.len();
        let mut spots = Vec::with_capacity(count);
        for mark in &self.marks {
            spots.push(Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip: mark.grip });
        }
        let profile = profile(limits, &spots);
        self.time = profile.time;
        for i in 0..count {
            let (from, to) = (profile.speeds[i], profile.speeds[(i + 1) % count]);
            self.marks[i].speed = from;
            self.marks[i].acceleration = divide_or(to * to - from * from, 2.0 * self.marks[i].spacing, 0.0);
        }
    }

    /// The mark that is nearest to a point, among all of them.
    pub fn nearest(&self, point: Vec3) -> usize {
        let (mut best, mut least) = (0, f64::MAX);
        for i in 0..self.marks.len() {
            let away = distance(self.marks[i].position, point);
            if away < least {
                (best, least) = (i, away);
            }
        }
        best
    }
}

/// The line's bends without the jitter of three points that lie close together.
fn even(spots: &[Spot]) -> Vec<f64> {
    let count = spots.len();
    let mut bends = Vec::with_capacity(count);
    for i in 0..count {
        let mut sum = 0.0;
        for (k, weight) in [1.0, 2.0, 3.0, 2.0, 1.0].iter().enumerate() {
            sum += weight * spots[(i + 2 * count + k - 2) % count].bend;
        }
        bends.push(sum / 9.0);
    }
    bends
}

fn points_of(course: &Course, offsets: &[f64]) -> Vec<Vec3> {
    let mut points = Vec::with_capacity(offsets.len());
    for i in 0..course.stations.len() {
        points.push(place(&course.stations[i], offsets[i]));
    }
    points
}

fn spots_of(stations: &[Station], points: &[Vec3], grip: f64) -> Vec<Spot> {
    let mut spots = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        spots.push(spot_at(stations, points, i, grip));
    }
    spots
}

fn spot_at(stations: &[Station], points: &[Vec3], i: usize, grip: f64) -> Spot {
    let count = points.len();
    let (before, own, after) = (points[(i + count - 1) % count], points[i], points[(i + 1) % count]);
    let (to_before, spacing) = (distance(before, own).max(1e-3), distance(own, after).max(1e-3));
    // The rise by the distance after the point, less that before it.
    let dip = ((after.z - own.z) / spacing - (own.z - before.z) / to_before) * 2.0 / (spacing + to_before);
    let forward = (after - before).normalized_or(FORWARD);
    // Across the line instead of across the centreline.
    let normal = stations[i].forward.cross(stations[i].left);
    let left = normal.cross(forward).normalized_or(LEFT);
    Spot { spacing, bend: curvature(before, own, after), slope: Slope::of(forward, left, dip), grip }
}

/// Half of each bump's length, in stations.
const BUMPS: [usize; 4] = [24, 14, 8, 5];
/// The first bumps' height in m. Each round halves it.
const HEIGHT: f64 = 0.8;

/// In s for each (m/s^2)^2. A car needs a few tenths of a second to lean into a bend, so a line that wants it at once is
/// no good. This makes a change from nothing to 1 g within 0.3 s cost about 12 ms.
const ROUGHNESS_COST: f64 = 5e-4;

fn cost(profile: &Profile) -> f64 {
    profile.time + ROUGHNESS_COST * profile.roughness
}

/// The geometric line is a little slower than the best one, which gives up some speed in a bend for a longer run out of
/// it. So this pushes the line to the side in one place after the other, and keeps what makes the lap quicker.
fn quicken(course: &Course, limits: &Limits, style: &Style, offsets: &mut [f64]) {
    let stations = &course.stations;
    let count = stations.len();
    let mut rooms: Vec<Room> = Vec::with_capacity(count);
    for station in stations {
        rooms.push(room(station, style.margin));
    }
    let mut points = points_of(course, offsets);
    let mut spots = spots_of(stations, &points, style.grip);
    let mut best = cost(&profile(limits, &spots));
    let mut height = HEIGHT;
    for _ in 0..style.rounds {
        for half in BUMPS {
            if 4 * half > count {
                continue;
            }
            let mut middle = 0;
            while middle < count {
                for side in [height, -height] {
                    let first = middle + count - half;
                    let mut old = Vec::with_capacity(2 * half + 1);
                    for k in 0..2 * half + 1 {
                        let i = (first + k) % count;
                        old.push(offsets[i]);
                        let away = (k as f64 - half as f64) / half as f64;
                        let bump = (1.0 - away * away) * (1.0 - away * away);
                        offsets[i] = clamp(offsets[i] + side * bump, rooms[i].low, rooms[i].high);
                        points[i] = place(&stations[i], offsets[i]);
                    }
                    for k in 0..2 * half + 3 {
                        let i = (first + count - 1 + k) % count;
                        spots[i] = spot_at(stations, &points, i, style.grip);
                    }
                    let time = cost(&profile(limits, &spots));
                    if time < best {
                        best = time;
                        break;
                    }
                    for k in 0..2 * half + 1 {
                        let i = (first + k) % count;
                        offsets[i] = old[k];
                        points[i] = place(&stations[i], offsets[i]);
                    }
                    for k in 0..2 * half + 3 {
                        let i = (first + count - 1 + k) % count;
                        spots[i] = spot_at(stations, &points, i, style.grip);
                    }
                }
                middle += half / 2;
            }
        }
        height *= 0.5;
    }
}
