//! The track, with the line that the opponents drive.

use std::sync::Arc;

use driver::{braked_caps, Course, Limits, Mark, Origin, Plan, PractisedLine, Spot, Station};
use math::{clamp, Vec3};
use sim::Car;
use tb_text::TextError;
use tb_types::{Road, GRAVITY};
use track::{Centre, Track};

use super::Form;

/// The ways to drive: 0 is the practised line, and the others are corridors from the right edge to the left one.
pub(super) const TARGETS: usize = 6;
/// Where the lanes sit on straights, by the half of the width that a car's middle has.
const LANES: [f64; TARGETS - 1] = [-1.0, -0.5, 0.0, 0.5, 1.0];
/// Each target's share of the usable width from right to left. The outer corridors stay strictly apart so two cars
/// side by side never share the same space, and defending on 1 or 5 always covers the inside; the middle corridors
/// stay wide so off-line cars don't lift through fast sweepers.
pub(super) const CORRIDORS: [(f64, f64); TARGETS] =
    [(0.0, 1.0), (0.0, 0.38), (0.05, 0.62), (0.15, 0.85), (0.38, 0.95), (0.62, 1.0)];
/// From the edge of the asphalt to a car's side in m.
const MARGIN: f64 = 0.38;
/// Of `Circuit::brakes_lose`. With all that the bend takes, they braked too early for each other.
const BEND_TAKES: f64 = 0.5;

/// It takes some ms to make, and all races on this track can use it.
#[derive(Clone, Debug)]
pub struct Circuit {
    pub(super) track: Arc<Track>,
    /// The opponents' car.
    pub(super) car: Car,
    pub(super) course: Course,
    pub(super) limits: Limits,
    pub(super) form: Form,
    pub(super) line: PractisedLine,
    /// The offset of each target at each station.
    pub(super) targets: Vec<Vec<f64>>,
    /// The usable right and left asphalt limits for a car's middle at each station.
    edges: Vec<(f64, f64)>,
    /// How far apart the stations are.
    spacing: f64,
    /// How tight the line bends at each station in 1/m, and how high it is there in m.
    bends: Vec<f64>,
    heights: Vec<f64>,
}

impl Circuit {
    /// `line` is the text of the practised line, and `origin` tells which track and car it has to be for.
    pub fn read(track: Arc<Track>, car: &Car, line: &str, origin: &Origin) -> Result<Circuit, TextError> {
        let course = course_of(&track);
        let limits = Limits::in_weather(car, track.weather());
        let line = PractisedLine::read(line, origin, &course, limits.width)?;
        Ok(Circuit::with(track, car, course, limits, line))
    }

    /// With a calculated line that nobody has practised, for tests on any track.
    pub fn unpractised(track: Arc<Track>, car: &Car) -> Circuit {
        let (course, limits) = (course_of(&track), Limits::in_weather(car, track.weather()));
        let line = PractisedLine::of(&Plan::new(&course, &limits, &driver::Style::FAST));
        Circuit::with(track, car, course, limits, line)
    }

    fn with(track: Arc<Track>, car: &Car, course: Course, limits: Limits, line: PractisedLine) -> Circuit {
        let margin = 0.5 * limits.width + MARGIN;
        let edges: Vec<(f64, f64)> = course
            .stations
            .iter()
            .map(|station| (lane_at(station, -1.0, margin), lane_at(station, 1.0, margin)))
            .collect();
        let mut targets = vec![line.offsets.clone()];
        for (idx, &lane) in LANES.iter().enumerate() {
            targets.push(corridor_lane(&course, &edges, lane, CORRIDORS[idx + 1]));
        }
        let (count, spacing) = (course.stations.len(), course.length / course.stations.len() as f64);
        let at = |k: usize| course.stations[k % count].position + course.stations[k % count].left * line.offsets[k % count];
        let step = (8.0 / spacing) as usize + 1;
        let bend = |i: usize| {
            let (one, two) = (at(i) - at(i + count - step), at(i + step) - at(i));
            let long = 0.5 * (one.length() + two.length());
            ((one.x * two.y - one.y * two.x) / (long * long * long)).abs()
        };
        let bends = (0..count).map(bend).collect();
        let heights = (0..count).map(|i| at(i).z).collect();
        Circuit { form: Form::of(&limits), limits, car: car.clone(), track, course, line, targets, edges, spacing, bends, heights }
    }

    pub fn track(&self) -> &Track {
        &self.track
    }

    /// The lap at a share of the grip that practice has found.
    pub(super) fn plan(&self, limits: &Limits, share: f64) -> Plan {
        self.line.plan(&self.course, limits, share)
    }

    /// The lap of somebody in the opponents' car who keeps so many m to the left of the line at each station, or on it without `beside`, with the
    /// grip that practice has found on it, also beside it. For people in trials.
    pub fn plan_beside(&self, share: f64, beside: &[f64]) -> Plan {
        let mut offsets = self.line.offsets.clone();
        offsets.iter_mut().zip(beside).for_each(|(offset, more)| *offset += more);
        PractisedLine { offsets, grips: self.line.grips.clone() }.plan(&self.course, &self.limits, share)
    }

    /// How many stations there are, and how far apart they are in m along the centreline.
    pub(super) fn count(&self) -> usize {
        self.course.stations.len()
    }

    pub(super) fn spacing(&self) -> f64 {
        self.spacing
    }

    /// The last station before a distance along the track, which may be more than a lap or below 0.
    pub(super) fn station(&self, distance: f64) -> usize {
        let length = self.course.length;
        // Mostly it is on this lap already, and the division is slow.
        let along = if distance >= 0.0 && distance < length { distance } else { distance.rem_euclid(length) };
        ((along / self.spacing) as usize).min(self.count() - 1)
    }

    /// The place at a station that is so far to the left of the centreline.
    pub(super) fn point(&self, station: usize, offset: f64) -> Vec3 {
        let Station { position, left, .. } = self.course.stations[station];
        position + left * offset
    }

    /// The offsets between which a car's middle may be at a station.
    pub(super) fn room(&self, station: usize) -> (f64, f64) {
        self.edges[station]
    }

    /// Whether two cars can fit side by side inside the usable asphalt at this distance.
    pub(super) fn can_pass(&self, distance: f64) -> bool {
        let (right, left) = self.room(self.station(distance));
        left - right >= self.form.width + 0.5
    }

    /// The share of the grip that there is beside the line. Straights and fast sweepers keep most of the practised
    /// grip so off-line cars don't lift through flat-out bends; tighter bends cap off-line grip safely below full
    /// practised grip so bumpy corners never run wide. When `careful` (somebody ahead stands or crawls), falls back
    /// to `1.0` off-line so pile-up avoidance has full margin.
    pub(super) fn grip(&self, station: usize, offset: f64, share: f64, careful: bool) -> f64 {
        let learned = self.line.grips[station];
        let away = clamp((offset - self.line.offsets[station]).abs(), 0.0, 1.0);
        let off = if careful {
            learned.min(1.0)
        } else {
            let fast_bend = clamp((self.bends[station] - 0.006) / 0.008, 0.0, 1.0);
            let tight_bend = clamp((self.bends[station] - 0.014) / 0.010, 0.0, 1.0);
            let cap = math::blend(1.16, 1.08, tight_bend);
            math::blend(learned, learned.min(cap), fast_bend)
        };
        share * math::blend(learned, off, away)
    }

    /// For each target, the greatest speed at each station from which all that follows can still be made.
    pub(super) fn caps(&self, share: f64) -> Vec<Vec<f64>> {
        let caps = |offsets: &Vec<f64>| {
            let plan = Plan::along(&self.course, &self.limits, offsets, 1.0);
            let spot = |(i, mark): (usize, &Mark)| {
                let grip = self.grip(i, mark.offset, share, false);
                Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip }
            };
            braked_caps(&self.limits, &plan.marks.iter().enumerate().map(spot).collect::<Vec<Spot>>())
        };
        self.targets.iter().map(caps).collect()
    }

    /// What a car on the line loses of its brakes over the next second: the share that the bend takes, and the pull
    /// downhill in m/s^2. Of what `turn_takes` says, only a part counts, since the car is slower by the time that it is in the bend.
    pub(super) fn brakes_lose(&self, distance: f64, speed: f64) -> (f64, f64) {
        let takes = self.turn_takes(distance, speed).max(self.turn_takes(distance + 0.5 * speed, 0.9 * speed));
        let ahead = speed.max(10.0);
        let height = |distance: f64| self.heights[self.station(distance)];
        let down = GRAVITY * (height(distance) - height(distance + ahead)) / ahead;
        (BEND_TAKES * takes, down.max(0.0))
    }

    /// How tight the line bends at this distance in 1/m.
    pub(super) fn bend_at(&self, distance: f64) -> f64 {
        self.bends[self.station(distance)]
    }

    /// What a turn at this speed on the line takes from the brakes, from 0 to 1.
    pub(super) fn turn_takes(&self, distance: f64, speed: f64) -> f64 {
        let bend = self.bends[self.station(distance)];
        let share = clamp(bend * speed * speed / self.limits.at(speed).turn, 0.0, 1.0);
        let table = &self.limits.brake_left;
        let place = share * (table.len() - 1) as f64;
        let low = (place as usize).min(table.len() - 2);
        1.0 - math::blend(table[low], table[low + 1], place - low as f64)
    }

    /// How much quicker the opponents' car gets at full throttle on the level, in m/s^2.
    pub(super) fn pull(&self, speed: f64) -> f64 {
        let row = self.limits.at(speed);
        let push = self.limits.forces(self.limits.gear_at(speed), speed).0 / self.limits.mass;
        (push.min(row.push) - row.resistance).max(0.0)
    }

    /// The practised line's offset from the centreline at a distance along the track, both in m.
    pub fn offset(&self, distance: f64) -> f64 {
        let past = distance.rem_euclid(self.course.length) / self.spacing();
        let near = self.station(distance);
        let (from, to) = (self.line.offsets[near], self.line.offsets[(near + 1) % self.count()]);
        math::blend(from, to, clamp(past - near as f64, 0.0, 1.0))
    }

    /// The shortest way from one place along the track to another in m, positive forward.
    pub(super) fn between(&self, from: f64, to: f64) -> f64 {
        let (away, length) = (to - from, self.course.length);
        away - (away / length).round() * length
    }
}

fn course_of(track: &Track) -> Course {
    Course::new(track.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        Station { distance, position, forward, left, width_left, width_right }
    })
}

fn lane_at(station: &Station, lane: f64, margin: f64) -> f64 {
    let (low, high) = (margin - station.width_right, station.width_left - margin);
    // A road that is narrower than a car has only one lane.
    0.5 * (low + high) + 0.5 * lane * (high - low).max(0.0)
}

/// A smooth racing line inside a corridor of the usable track width, starting from `lane` on straights.
fn corridor_lane(course: &Course, edges: &[(f64, f64)], lane: f64, (from, to): (f64, f64)) -> Vec<f64> {
    let share = 0.5 * (lane + 1.0);
    let mut bases = Vec::with_capacity(course.stations.len());
    let mut stations = Vec::with_capacity(course.stations.len());
    for (station, &(right, left)) in course.stations.iter().zip(edges) {
        let low = math::blend(right, left, from);
        let high = math::blend(right, left, to);
        let base = clamp(math::blend(right, left, share), low, high);
        bases.push(base);
        stations.push(Station {
            position: station.position + station.left * base,
            width_right: (base - low).max(0.0),
            width_left: (high - base).max(0.0),
            ..*station
        });
    }
    let shifted = Course { length: course.length, stations };
    driver::racing_line(&shifted, 0.0).into_iter().zip(bases).map(|(offset, base)| offset + base).collect()
}

/// Of the circle through three places in 1/m as seen from above, positive to the left.
pub(super) fn bend(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (x3, y3) = (c.x - a.x, c.y - a.y);
    let sides = ((x1 * x1 + y1 * y1) * (x2 * x2 + y2 * y2) * (x3 * x3 + y3 * y3)).sqrt();
    math::divide_or(2.0 * (x1 * y2 - y1 * x2), sides, 0.0)
}
