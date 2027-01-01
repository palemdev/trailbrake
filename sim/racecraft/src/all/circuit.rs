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
/// One more way beside the targets: into each braking bend it keeps to the inside, and out of it it takes the whole road. It
/// is for whoever dives past somebody on the brakes, and for whoever keeps that door shut.
pub(super) const DIVE: usize = TARGETS;
pub(super) const WAYS: usize = TARGETS + 1;
/// That inside, as a share of the usable width. It begins at most so many m before the brakes, and the way there leaves the
/// line so many m earlier. But it stays on the line as long as that turns with more than so many m/s^2: beside it, a fast bend
/// cost 8 m/s, and whoever was to be kept behind drove past. The line comes back so many m after the slowest place, over so
/// many m.
const INSIDE: f64 = 0.22;
const COMES_IN: f64 = 100.0;
const LEAVES: f64 = 130.0;
const TURNS: f64 = 7.0;
const GOES_OUT: (f64, f64) = (90.0, 60.0);
/// A bend is a braking bend if it takes at least this share of the speed, looking so many m back, and the line brakes for it
/// with at least this share of what the brakes can do. Where bends follow each other it does less, and there the inside only
/// costs time.
const BRAKING: (f64, f64) = (0.3, 320.0);
const HARD: f64 = 0.42;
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

/// A bend for which one has to brake: the stations where its inside begins to count, where the brakes come on the line, and
/// where it is slowest. Each is counted from the start line on and may be more than a lap.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    leaves: usize,
    pub(super) begins: usize,
    pub(super) brakes: usize,
    pub(super) apex: usize,
    is_left: bool,
}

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
    /// The offset of each target at each station, and then of `DIVE`.
    pub(super) targets: Vec<Vec<f64>>,
    /// Its braking bends, from the start line on.
    entries: Vec<Entry>,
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
        let lap = line.plan(&course, &limits, 1.0);
        let entries = entries(&lap, &limits, spacing);
        let dive = dive(&course, &edges, &line.offsets, &entries, spacing);
        targets.push(dive);
        let heights = (0..count).map(|i| at(i).z).collect();
        Circuit { form: Form::of(&limits), limits, car: car.clone(), track, course, line, targets, entries, edges, spacing, bends, heights }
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

    /// The part of the usable width that a target keeps to at a station, from right to left.
    pub(super) fn part(&self, target: usize, station: usize) -> (f64, f64) {
        if target < TARGETS {
            return CORRIDORS[target];
        }
        match self.entry(station).filter(|(entry, ahead)| *ahead <= entry.apex - entry.begins) {
            Some((entry, _)) => inside(entry.is_left),
            None => (0.0, 1.0),
        }
    }

    /// The next braking bend whose slowest place isn't behind a station yet, and how many stations it is to that.
    pub(super) fn entry(&self, station: usize) -> Option<(&Entry, usize)> {
        let count = self.count();
        self.entries.iter().map(|entry| (entry, (entry.apex + 2 * count - station) % count)).min_by_key(|(_, ahead)| *ahead)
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

fn inside(is_left: bool) -> (f64, f64) {
    if is_left { (1.0 - INSIDE, 1.0) } else { (0.0, INSIDE) }
}

/// The braking bends of a lap.
fn entries(lap: &Plan, limits: &Limits, spacing: f64) -> Vec<Entry> {
    let count = lap.marks.len();
    let speed = |i: usize| lap.marks[i % count].speed;
    let near = (40.0 / spacing) as usize + 1;
    let back = ((BRAKING.1 / spacing) as usize).min(count / 2);
    let mut found: Vec<Entry> = Vec::new();
    for apex in count..2 * count {
        let own = speed(apex);
        if (1..near + 1).any(|k| speed(apex - k) <= own || speed(apex + k) < own) {
            continue;
        }
        // Back to where it was quickest, but not over the bend before.
        let mut brakes = apex;
        while brakes + back > apex && speed(brakes - 1) >= speed(brakes) - 0.01 {
            brakes -= 1;
        }
        let (from, long) = (speed(brakes), (apex - brakes) as f64 * spacing);
        let slows = math::divide_or(0.5 * (from * from - own * own), long, 0.0);
        if from * (1.0 - BRAKING.0) < own || slows < HARD * limits.at(from).brake {
            continue;
        }
        let turn = (0..2 * near / 4 + 1).map(|k| lap.marks[(apex + k - near / 4) % count].bend).sum::<f64>();
        let turns = |k: usize| lap.marks[k % count].bend.abs() * speed(k) * speed(k) > TURNS;
        let (comes_in, leaves) = ((COMES_IN / spacing) as usize, (LEAVES / spacing) as usize);
        let first = brakes.saturating_sub(comes_in + leaves);
        let leaves_at = (first..brakes + 1).rev().find(|k| turns(*k)).unwrap_or(first);
        let begins = (leaves_at + leaves).min(brakes + (apex - brakes) / 2);
        found.push(Entry { leaves: leaves_at, begins, brakes, apex, is_left: turn > 0.0 });
    }
    found
}

/// The offsets of `DIVE`: a way of its own around the braking bends, and the line everywhere else.
fn dive(course: &Course, edges: &[(f64, f64)], line: &[f64], entries: &[Entry], spacing: f64) -> Vec<f64> {
    let count = line.len();
    let mut parts = vec![(0.0, 1.0); count];
    // How much of the way is its own at each station.
    let mut owns = vec![0.0_f64; count];
    let (goes_out, over) = ((GOES_OUT.0 / spacing) as usize, (GOES_OUT.1 / spacing) as usize + 1);
    for entry in entries {
        for k in entry.begins..entry.apex + 1 {
            parts[k % count] = inside(entry.is_left);
        }
        for k in entry.leaves..entry.apex + goes_out + over {
            let to_begin = (entry.begins as f64 - k as f64) / (entry.begins - entry.leaves).max(1) as f64;
            let from_end = (k as f64 - (entry.apex + goes_out) as f64) / over as f64;
            let share = clamp(1.0 - to_begin.max(from_end), 0.0, 1.0);
            owns[k % count] = owns[k % count].max(share * share * (3.0 - 2.0 * share));
        }
    }
    let mut bases = Vec::with_capacity(count);
    let mut stations = Vec::with_capacity(count);
    for (i, station) in course.stations.iter().enumerate() {
        let (right, left) = edges[i];
        let (low, high) = (math::blend(right, left, parts[i].0), math::blend(right, left, parts[i].1));
        let base = clamp(line[i], low, high);
        bases.push(base);
        stations.push(Station {
            position: station.position + station.left * base,
            width_right: (base - low).max(0.0),
            width_left: (high - base).max(0.0),
            ..*station
        });
    }
    let own = driver::racing_line(&Course { length: course.length, stations }, 0.0);
    (0..count).map(|i| math::blend(line[i], own[i] + bases[i], owns[i])).collect()
}

/// Of the circle through three places in 1/m as seen from above, positive to the left.
pub(super) fn bend(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (x3, y3) = (c.x - a.x, c.y - a.y);
    let sides = ((x1 * x1 + y1 * y1) * (x2 * x2 + y2 * y2) * (x3 * x3 + y3 * y3)).sqrt();
    math::divide_or(2.0 * (x1 * y2 - y1 * x2), sides, 0.0)
}
