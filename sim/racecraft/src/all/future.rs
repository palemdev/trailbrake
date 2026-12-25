//! Where cars will be in the next seconds.

use math::{blend, clamp};
use race::Digest;
use tb_types::DT;

use super::circuit::Circuit;
use super::sights::Sight;
use super::{LENGTH, WIDTH};

/// How far a driver looks ahead, in steps of `STEP` s.
pub(super) const STEPS: usize = 30;
pub(super) const STEP: f64 = 0.2;
/// Whoever moves across the track goes on for so long, ever more slowly, in s.
const DRIFTS: f64 = 1.0;
/// Whoever brakes goes on with that for so long, in s.
const BRAKES: f64 = 1.0;
/// A car that slides across the road gets at least so much slower, in m/s^2.
const SLIDES: f64 = 5.0;
/// The time in which it comes back to the line, in s, and a speed in m/s below which it doesn't.
const COMES_BACK: f64 = 8.0;
const CRAWLS: f64 = 5.0;

/// What a car is up to: for each step the way along the track from where it was, and the offset, both in m.
///
/// An opponent tells the others what it has decided, as one sees from a car's nose and speed what its driver wants. For
/// everybody else it is a guess.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Future {
    /// When it began.
    pub(super) tick: u64,
    pub(super) way: [f64; STEPS + 1],
    pub(super) offset: [f64; STEPS + 1],
    /// Whether it is on the way from one place across the track to another.
    pub(super) is_moving: bool,
    /// Nobody has told it.
    pub(super) is_guess: bool,
    /// So many m more than usual it takes to each side, since it slides across the road.
    pub(super) wide: f64,
}

impl Future {
    pub(super) fn standing(tick: u64, offset: f64) -> Future {
        Future { tick, way: [0.0; STEPS + 1], offset: [offset; STEPS + 1], is_moving: false, is_guess: false, wide: 0.0 }
    }

    /// Of a car whose driver nobody knows. It takes the bends as the line does, bit by bit comes nearer to it, and gets
    /// no quicker than the road allows. If it brakes or moves across the track, it goes on with that for a moment.
    /// `caps` are the greatest speeds of the best driver on the line. Without them, every braking zone would come as a
    /// surprise.
    pub(super) fn guess(tick: u64, circuit: &Circuit, caps: &[f64], sight: &Sight) -> Future {
        let wide = if sight.slides { 0.5 * (LENGTH - WIDTH) } else { 0.0 };
        let mut future = Future { is_guess: true, wide, ..Future::standing(tick, sight.offset) };
        // Whoever slides does so until they stand.
        let (slows, brakes) = if sight.slides { (sight.slows.max(SLIDES), f64::MAX) } else { (sight.slows, BRAKES) };
        let (mut way, mut speed) = (0.0, sight.speed);
        let line = |way: f64| circuit.targets[0][circuit.station(sight.distance + way)];
        let beside = sight.offset - line(0.0);
        // One that stands, crawls or slides doesn't follow the line.
        let is_moving = sight.speed > CRAWLS && !sight.slides;
        let aside = if is_moving { sight.aside - (line(0.5 * speed) - line(0.0)) * 2.0 } else { sight.aside };
        for step in 1..STEPS + 1 {
            if (step - 1) as f64 * STEP < brakes && speed > 0.0 {
                speed = (speed - slows * STEP).max(0.0);
            }
            speed = speed.min(caps[circuit.station(sight.distance + way)].max(0.0));
            way += speed * STEP;
            future.way[step] = way;
            let time = step as f64 * STEP;
            let drifted = time.min(DRIFTS) * (1.0 - 0.5 * time.min(DRIFTS) / DRIFTS);
            let turned = if is_moving { line(way) + beside * (1.0 - time / COMES_BACK) } else { sight.offset };
            let (right, left) = circuit.room(circuit.station(sight.distance + way));
            future.offset[step] = clamp(turned + aside * drifted, right.min(sight.offset), left.max(sight.offset));
        }
        future
    }

    /// The way, the offset and the speed `time` s after the beginning.
    pub(super) fn at(&self, time: f64) -> (f64, f64, f64) {
        let at = clamp(time / STEP, 0.0, STEPS as f64);
        let low = (at as usize).min(STEPS - 1);
        let share = at - low as f64;
        let speed = (self.way[low + 1] - self.way[low]) / STEP;
        // Beyond the end it goes on like that.
        let more = (time - STEPS as f64 * STEP).max(0.0) * speed;
        (
            blend(self.way[low], self.way[low + 1], share) + more,
            blend(self.offset[low], self.offset[low + 1], share),
            speed,
        )
    }

    pub(super) fn add_to(&self, digest: &mut Digest) {
        digest.add(4 * self.tick + 2 * self.is_guess as u64 + self.is_moving as u64);
        self.way.iter().chain(&self.offset).chain([&self.wide]).for_each(|number| digest.add_float(*number));
    }
}

/// Another car, as a driver takes it to be.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rival<'a> {
    /// Its middle is so far ahead along the track in m, or behind if it is below 0.
    pub(super) gap: f64,
    /// Across the track in m, and along it in m/s.
    pub(super) offset: f64,
    pub(super) speed: f64,
    pub(super) future: &'a Future,
    /// Of `future`, in s.
    pub(super) age: f64,
}

impl Rival<'_> {
    pub(super) fn of<'a>(sight: &Sight, gap: f64, future: &'a Future, tick: u64) -> Rival<'a> {
        let age = tick.saturating_sub(future.tick) as f64 * DT;
        Rival { gap, offset: sight.offset, speed: sight.speed, future, age }
    }

    /// Its gap from where the driver is now, its offset and its speed in `time` s: by what it is up to, and in the
    /// beginning also by where it really is.
    pub(super) fn after(&self, time: f64) -> (f64, f64, f64) {
        let (then, then_offset, speed) = self.future.at(self.age + time);
        let (now, now_offset, _) = self.future.at(self.age);
        let fading = clamp(1.0 - time, 0.0, 1.0);
        (self.gap + then - now, then_offset + fading * (self.offset - now_offset), speed)
    }

    /// How far it moves to the left in the next `time` s.
    pub(super) fn drift(&self, time: f64) -> f64 {
        self.future.at(self.age + time).1 - self.future.at(self.age).1
    }
}
