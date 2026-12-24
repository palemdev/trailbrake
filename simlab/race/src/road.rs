//! The track and the practised line, as the racers know them.

use driver::{braked_caps, Course, Limits, Plan, Spot, Station};
use sim::Car;
use track::{Centre, Track};

/// The ways to drive: 0 is the racing line, and the others are lanes from the right edge to the left one.
pub const TARGETS: usize = 6;
/// Where the lanes are, by the half of the width that a car's middle has.
pub const LANES: [f64; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
/// From the edge of the asphalt to a car's middle in m.
const MARGIN: f64 = 1.25;

pub struct Circuit {
    pub track: Track,
    pub course: Course,
    pub limits: Limits,
    /// Between two stations along the centreline in m.
    pub spacing: f64,
    /// The offset of each target at each station.
    pub offsets: Vec<Vec<f64>>,
    /// The share of the grip that the practised line uses at each station.
    pub grips: Vec<f64>,
}

impl Circuit {
    pub fn new(car: &Car, track: Track, line: &str) -> Result<Circuit, String> {
        let limits = Limits::of(car);
        let course = Course::new(track.info().length, |distance| {
            let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
            Station { distance, position, forward, left, width_left, width_right }
        });
        let (mut own, mut grips) = (Vec::new(), Vec::new());
        for row in line.lines().filter(|row| !row.starts_with('#')) {
            let (offset, grip) = row.split_once(',').ok_or("a row of the line needs two numbers")?;
            own.push(offset.trim().parse::<f64>().map_err(|_| "a bad offset")?);
            grips.push(grip.trim().parse::<f64>().map_err(|_| "a bad grip")?);
        }
        if own.len() != course.stations.len() {
            return Err(format!("the line has {} places, and the track {}", own.len(), course.stations.len()));
        }
        let mut offsets = vec![own];
        for lane in LANES {
            offsets.push(course.stations.iter().map(|station| lane_at(station, lane)).collect());
        }
        let spacing = course.length / course.stations.len() as f64;
        Ok(Circuit { track, course, limits, spacing, offsets, grips })
    }

    pub fn count(&self) -> usize {
        self.grips.len()
    }

    /// The station before a distance along the track, which may be more than a lap or below 0.
    pub fn station(&self, distance: f64) -> usize {
        ((distance.rem_euclid(self.course.length) / self.spacing) as usize).min(self.count() - 1)
    }

    /// The share of the grip for a place beside the line. What was learned on the line holds only near it.
    pub fn grip(&self, station: usize, offset: f64, share: f64) -> f64 {
        let learned = self.grips[station];
        let away = math::clamp((offset - self.offsets[0][station]).abs(), 0.0, 1.0);
        share * math::blend(learned, learned.min(1.0), away)
    }

    pub fn plan(&self, target: usize, share: f64) -> Plan {
        let mut plan = Plan::along(&self.course, &self.limits, &self.offsets[target], 1.0);
        for (i, mark) in plan.marks.iter_mut().enumerate() {
            mark.grip = self.grip(i, mark.offset, share);
        }
        plan.pace(&self.limits);
        plan
    }

    /// For each target, the greatest speed at each station from which all that follows can still be made.
    pub fn caps(&self, share: f64) -> Vec<Vec<f64>> {
        let caps = |target| {
            let plan = self.plan(target, share);
            let spot = |mark: &driver::Mark| Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip: mark.grip };
            braked_caps(&self.limits, &plan.marks.iter().map(spot).collect::<Vec<Spot>>())
        };
        (0..TARGETS).map(caps).collect()
    }
}

fn lane_at(station: &Station, lane: f64) -> f64 {
    let (low, high) = (MARGIN - station.width_right, station.width_left - MARGIN);
    0.5 * (low + high) + 0.5 * lane * (high - low)
}
