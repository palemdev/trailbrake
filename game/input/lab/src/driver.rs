//! A driver with a thumb on a stick, or with fingers on keys. They see the car late, and move at a limited speed.

use crate::bench::{Bench, Look};
use input::{Filter, Motion};
use math::clamp;
use tb_types::{RawInput, Source, DT};

/// A thumb takes 80 ms from the centre to the edge.
const THUMB_STEP: f64 = DT / 0.08;
/// The driver decides anew after this many ticks.
const DECISION: u32 = 40;
/// Keys are left alone while the road wheels are this near to what the driver wants, in degrees.
const KEY_TOLERANCE: f64 = 0.3;

pub struct Driver {
    /// In ticks.
    reaction: usize,
    seen: Vec<Look>,
    goal: f64,
}

impl Driver {
    /// `reaction` is in s.
    pub fn new(reaction: f64) -> Driver {
        Driver { reaction: (reaction / DT) as usize, seen: Vec::new(), goal: 0.0 }
    }

    /// Takes in the car as it is, once per tick, and gives the car as this driver sees it by now.
    pub fn look(&mut self, bench: &Bench) -> Look {
        self.seen.push(bench.look());
        self.ago(self.reaction)
    }

    /// How fast the tail was moving out then, in degrees per s.
    pub fn tail_rate(&self) -> f64 {
        const SPAN: usize = 20;
        (self.ago(self.reaction).tail - self.ago(self.reaction + SPAN).tail) / (SPAN as f64 * DT)
    }

    fn ago(&self, ticks: usize) -> Look {
        self.seen[(self.seen.len() - 1).saturating_sub(ticks)]
    }

    /// Moves the hands so that the road wheels come to `angle`, in degrees.
    pub fn steer(&mut self, bench: &mut Bench, angle: f64) {
        if bench.ticks % DECISION == 0 {
            self.goal = match bench.raw.source {
                Source::Gamepad | Source::Mouse | Source::Wheel => place_for(bench, angle),
                Source::Keyboard => key_for(angle, bench.look().steering),
            };
        }
        bench.raw.steering = match bench.raw.source {
            Source::Gamepad | Source::Mouse | Source::Wheel => moved(bench.raw.steering, self.goal),
            Source::Keyboard => self.goal,
        };
    }

    pub fn throttle(&self, bench: &mut Bench, pedal: f64) {
        bench.raw.throttle = match bench.raw.source {
            Source::Gamepad | Source::Mouse | Source::Wheel => moved(bench.raw.throttle, pedal),
            // Taps, as many as it takes.
            Source::Keyboard => if pedal > bench.control.throttle { 1.0 } else { 0.0 },
        };
    }
}

pub fn moved(from: f64, to: f64) -> f64 {
    from + clamp(to - from, -THUMB_STEP, THUMB_STEP)
}

/// The key that brings the road wheels nearer. Letting go takes them to the centre.
fn key_for(angle: f64, now: f64) -> f64 {
    if angle > now + KEY_TOLERANCE && angle > 0.0 {
        1.0
    } else if angle < now - KEY_TOLERANCE && angle < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// The place of the stick or the mouse that ends at `angle` as the car moves now. A driver has learned it.
fn place_for(bench: &Bench, angle: f64) -> f64 {
    let (mut low, mut high) = (-1.0, 1.0);
    for _ in 0..8 {
        let middle = 0.5 * (low + high);
        if angle_at(bench, middle) < angle {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

fn angle_at(bench: &Bench, place: f64) -> f64 {
    let mut filter: Filter = bench.filter;
    let raw = RawInput { steering: place, source: bench.raw.source, stick: bench.raw.stick, ..RawInput::NONE };
    let motion = Motion::of(&bench.latest);
    let mut steering = 0.0;
    for _ in 0..12 {
        steering = filter.step(&raw, &motion, 0.1).steering;
    }
    steering * bench.lock()
}
