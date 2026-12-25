//! The track, with the line that the opponents drive.

use std::sync::Arc;

use driver::{braked_caps, Course, Limits, Mark, Origin, Plan, PractisedLine, Spot, Station};
use math::{clamp, Vec3};
use sim::Car;
use tb_text::TextError;
use track::{Centre, Track};

/// The ways to drive: 0 is the practised line, and the others are lanes from the right edge to the left one.
pub(super) const TARGETS: usize = 6;
/// Where the lanes are, by the half of the width that a car's middle has.
const LANES: [f64; TARGETS - 1] = [-1.0, -0.5, 0.0, 0.5, 1.0];
/// From the edge of the asphalt to a car's middle in m.
pub(super) const MARGIN: f64 = 1.25;

/// It takes some ms to make, and all races on this track can use it.
#[derive(Clone, Debug)]
pub struct Circuit {
    pub(super) track: Arc<Track>,
    /// The opponents' car.
    pub(super) car: Car,
    course: Course,
    pub(super) limits: Limits,
    line: PractisedLine,
    /// The offset of each target at each station.
    pub(super) targets: Vec<Vec<f64>>,
}

impl Circuit {
    /// `line` is the text of the practised line, and `origin` tells which track and car it has to be for.
    pub fn read(track: Arc<Track>, car: &Car, line: &str, origin: &Origin) -> Result<Circuit, TextError> {
        let course = course_of(&track);
        let line = PractisedLine::read(line, origin, &course)?;
        Ok(Circuit::with(track, car, course, line))
    }

    /// With a calculated line that nobody has practised, for tests on any track.
    pub fn unpractised(track: Arc<Track>, car: &Car) -> Circuit {
        let (course, limits) = (course_of(&track), Limits::of(car));
        let line = PractisedLine::of(&Plan::new(&course, &limits, &driver::Style::FAST));
        Circuit::with(track, car, course, line)
    }

    fn with(track: Arc<Track>, car: &Car, course: Course, line: PractisedLine) -> Circuit {
        let mut targets = vec![line.offsets.clone()];
        for lane in LANES {
            targets.push(course.stations.iter().map(|station| lane_at(station, lane)).collect());
        }
        Circuit { limits: Limits::of(car), car: car.clone(), track, course, line, targets }
    }

    pub fn track(&self) -> &Track {
        &self.track
    }

    /// The lap at a share of the grip that practice has found.
    pub(super) fn plan(&self, limits: &Limits, share: f64) -> Plan {
        self.line.plan(&self.course, limits, share)
    }

    /// How many stations there are, and how far apart they are in m along the centreline.
    pub(super) fn count(&self) -> usize {
        self.course.stations.len()
    }

    pub(super) fn spacing(&self) -> f64 {
        self.course.length / self.count() as f64
    }

    /// The last station before a distance along the track, which may be more than a lap or below 0.
    pub(super) fn station(&self, distance: f64) -> usize {
        ((distance.rem_euclid(self.course.length) / self.spacing()) as usize).min(self.count() - 1)
    }

    /// The place at a station that is so far to the left of the centreline.
    pub(super) fn point(&self, station: usize, offset: f64) -> Vec3 {
        let Station { position, left, .. } = self.course.stations[station];
        position + left * offset
    }

    /// The offsets between which a car's middle may be at a station.
    pub(super) fn room(&self, station: usize) -> (f64, f64) {
        (self.targets[1][station], self.targets[TARGETS - 1][station])
    }

    /// The share of the grip that there is beside the line. What practice has found holds only near it.
    pub(super) fn grip(&self, station: usize, offset: f64, share: f64) -> f64 {
        let learned = self.line.grips[station];
        let away = clamp((offset - self.line.offsets[station]).abs(), 0.0, 1.0);
        share * math::blend(learned, learned.min(1.0), away)
    }

    /// For each target, the greatest speed at each station from which all that follows can still be made.
    pub(super) fn caps(&self, share: f64) -> Vec<Vec<f64>> {
        let caps = |offsets: &Vec<f64>| {
            let plan = Plan::along(&self.course, &self.limits, offsets, 1.0);
            let spot = |(i, mark): (usize, &Mark)| {
                let grip = self.grip(i, mark.offset, share);
                Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip }
            };
            braked_caps(&self.limits, &plan.marks.iter().enumerate().map(spot).collect::<Vec<Spot>>())
        };
        self.targets.iter().map(caps).collect()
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

fn lane_at(station: &Station, lane: f64) -> f64 {
    let (low, high) = (MARGIN - station.width_right, station.width_left - MARGIN);
    // A road that is narrower than a car has only one lane.
    0.5 * (low + high) + 0.5 * lane * (high - low).max(0.0)
}

/// Of the circle through three places in 1/m as seen from above, positive to the left.
pub(super) fn bend(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - b.x, c.y - b.y);
    let (x3, y3) = (c.x - a.x, c.y - a.y);
    let sides = ((x1 * x1 + y1 * y1) * (x2 * x2 + y2 * y2) * (x3 * x3 + y3 * y3)).sqrt();
    math::divide_or(2.0 * (x1 * y2 - y1 * x2), sides, 0.0)
}
