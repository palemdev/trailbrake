//! Finds the corners of a plan, and says what the car did in each.

use driver::Plan;
use telemetry::{Channel, Corner, Sample};

/// A bend that takes more than this in m/s^2 at the plan's speed, and turns by more than this in rad, is a corner.
const LEAST_TURNING: f64 = 3.0;
const LEAST_ANGLE: f64 = 0.17;
/// Two bends to one side with less than this in m between them are one corner.
const SHORT: f64 = 15.0;
/// The middle of a corner is where the car is slower than this multiple of its least speed there.
const NEARLY_SLOWEST: f64 = 1.03;

/// A stretch of the plan. The numbers of its marks go on beyond the line, so that `from` is less than `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub from: usize,
    pub to: usize,
    /// The slowest mark.
    pub slowest: usize,
    pub is_left: bool,
    /// The least radius of the line in m.
    pub radius: f64,
}

/// In the order of driving from the start line on.
pub fn bends(plan: &Plan) -> Vec<Bend> {
    let count = plan.marks.len();
    let turning = |i: usize| {
        let mark = &plan.marks[i % count];
        mark.bend * mark.speed * mark.speed
    };
    // It begins on a straight, so that no corner is cut in two.
    let mut start = 0;
    for i in 0..count {
        if turning(i).abs() < turning(start).abs() {
            start = i;
        }
    }
    let mut found: Vec<Bend> = Vec::new();
    let mut i = start;
    while i < start + count {
        if turning(i).abs() < LEAST_TURNING {
            i += 1;
            continue;
        }
        let is_left = turning(i) > 0.0;
        let from = i;
        while i < start + count && turning(i).abs() >= LEAST_TURNING && (turning(i) > 0.0) == is_left {
            i += 1;
        }
        match found.last_mut() {
            Some(last) if last.is_left == is_left && length(plan, last.to, from) < SHORT => last.to = i,
            _ => found.push(Bend { from, to: i, slowest: from, is_left, radius: 0.0 }),
        }
    }
    let mut bends = Vec::new();
    for mut bend in found {
        let (mut angle, mut tightest) = (0.0, 0.0_f64);
        for i in bend.from..bend.to {
            let mark = &plan.marks[i % count];
            angle += mark.bend * mark.spacing;
            tightest = tightest.max(mark.bend.abs());
            if mark.speed < plan.marks[bend.slowest % count].speed {
                bend.slowest = i;
            }
        }
        bend.radius = math::divide_or(1.0, tightest, 0.0);
        if angle.abs() >= LEAST_ANGLE {
            bends.push(bend);
        }
    }
    bends.sort_by_key(|bend| bend.slowest % count);
    bends
}

fn length(plan: &Plan, from: usize, to: usize) -> f64 {
    let mut length = 0.0;
    for i in from..to {
        length += plan.marks[i % plan.marks.len()].spacing;
    }
    length
}

/// Their numbers, for the plots.
pub fn names(plan: &Plan, bends: &[Bend]) -> Vec<Corner> {
    let mut names = Vec::with_capacity(bends.len());
    for (i, bend) in bends.iter().enumerate() {
        let distance = plan.marks[bend.slowest % plan.marks.len()].distance;
        names.push(Corner { name: format!("{}", i + 1), distance });
    }
    names
}

/// The car in one part of a corner, on average.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// How much larger the front axle's slip angle is than the rear one's, in rad.
    pub understeer: f64,
    /// `grip_used` of both axles.
    pub front: f64,
    pub rear: f64,
    samples: u32,
}

/// What the car did in one corner.
#[derive(Clone, Debug)]
pub struct Cornered {
    /// Where it was slowest, how fast it was there in m/s, and in which gear.
    pub distance: f64,
    pub speed: f64,
    pub gear: f64,
    /// The plan's least speed.
    pub planned: f64,
    /// The most acceleration to the side in g.
    pub sideways: f64,
    /// Until it was nearly at its slowest, there, and after that.
    pub parts: [Part; 3],
}

/// `lap` has the samples of one whole lap.
pub fn cornered(plan: &Plan, bend: &Bend, lap: &[Sample]) -> Cornered {
    const NONE: Part = Part { understeer: 0.0, front: 0.0, rear: 0.0, samples: 0 };
    let count = plan.marks.len();
    let (from, to) = (plan.marks[bend.from % count].distance, plan.marks[bend.to % count].distance);
    let is_inside = |sample: &Sample| {
        let at = sample.get(Channel::Distance);
        if from <= to { at >= from && at <= to } else { at >= from || at <= to }
    };
    // The samples in the order of driving, also if the line is in the corner.
    let mut inside: Vec<&Sample> = Vec::new();
    for is_before in [true, false] {
        for sample in lap {
            let is_first = from <= to || sample.get(Channel::Distance) >= from;
            if is_inside(sample) && is_first == is_before {
                inside.push(sample);
            }
        }
    }
    let mut result = Cornered {
        distance: 0.0,
        speed: f64::INFINITY,
        gear: 0.0,
        planned: plan.marks[bend.slowest % count].speed,
        sideways: 0.0,
        parts: [NONE; 3],
    };
    for sample in &inside {
        let speed = sample.get(Channel::Speed);
        if speed < result.speed {
            result.speed = speed;
            result.distance = sample.get(Channel::Distance);
            result.gear = sample.get(Channel::Gear);
        }
        result.sideways = result.sideways.max(sample.get(Channel::Left).abs());
    }
    let mut part = 0;
    let slow = NEARLY_SLOWEST * result.speed;
    let mut last_slow = 0;
    for (i, sample) in inside.iter().enumerate() {
        if sample.get(Channel::Speed) <= slow {
            last_slow = i;
        }
    }
    for (i, sample) in inside.iter().enumerate() {
        if part == 0 && sample.get(Channel::Speed) <= slow {
            part = 1;
        }
        if i > last_slow {
            part = 2;
        }
        let own = &mut result.parts[part];
        own.understeer += sample.get(Channel::Understeer);
        own.front += sample.get(Channel::FrontGrip);
        own.rear += sample.get(Channel::RearGrip);
        own.samples += 1;
    }
    for part in &mut result.parts {
        let share = 1.0 / (part.samples.max(1) as f64);
        part.understeer *= share;
        part.front *= share;
        part.rear *= share;
    }
    result
}

impl Part {
    pub fn is_empty(&self) -> bool {
        self.samples == 0
    }
}
