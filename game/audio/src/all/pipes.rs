//! Pipes: waves run through them, are thrown back where the width changes, and leave at the open end.
//!
//! A pipe is a pair of delays, one for each way. Pressures are in atmospheres, and flows in cylinder volumes per second.

use super::scene::MOST_CYLINDERS;
use super::tools::{Delay, Filter, Lag, Ramp};
use std::f64::consts::PI;

/// In m/s: in the hot pipes near the engine, further back, at the tail, and of the cool air in the intake.
const HOT: f64 = 600.0;
const WARM: f64 = 520.0;
const TAIL: f64 = 450.0;
const COOL: f64 = 345.0;

/// The pressure in atmospheres that a flow of one cylinder volume per second makes in an endless pipe: the density by the
/// speed of sound by the area. For 0.5 l, that is 0.55 * 600 / 0.0013 * 0.0005 / 101325 behind the exhaust valves,
/// and 1.2 * 345 / 0.0016 * 0.0005 / 101325 before the intake's.
const EXHAUST_RESISTANCE: f64 = 0.00125;
const INTAKE_RESISTANCE: f64 = 0.00128;

struct Pipe {
    forward: Delay,
    back: Delay,
}

impl Pipe {
    fn new(length: f64, speed: f64, rate: f64) -> Pipe {
        Pipe { forward: Delay::new(length / speed, rate), back: Delay::new(length / speed, rate) }
    }
}

/// The share of the steepening that friction leaves.
const FRICTION: f64 = 0.25;

/// The crest of a strong wave runs faster than its foot, so its front gets steeper on the way. That is what makes an
/// exhaust rasp under load, and hum when there is little.
struct Steepening {
    last: f64,
    gain: f64,
}

impl Steepening {
    /// For a pipe of this length. By the theory of weak shocks, the pressure `p` runs ahead by 6/7 of `p` of the speed of
    /// sound. Friction takes back much of it.
    fn new(length: f64, speed: f64, rate: f64) -> Steepening {
        Steepening { last: 0.0, gain: FRICTION * 0.5 * 6.0 / 7.0 * length / speed * rate }
    }

    fn next(&mut self, x: f64) -> f64 {
        // The square, but never above 1. Beyond that the crest would overtake the foot.
        let square = x * x / (1.0 + x * x);
        let change = square - self.last;
        self.last = square;
        x + self.gain * change
    }
}

/// The primaries into one long pipe with a catalyst, a muffler and a tail.
pub struct Exhaust {
    pub resistance: f64,
    /// What a click of the valves loses per sample.
    pub fading: f64,
    count: usize,
    primaries: Vec<Pipe>,
    down: Delay,
    chamber: Pipe,
    tail: Pipe,
    collector_loss: Lag,
    steepening: Steepening,
    catalyst: Lag,
    wool: Lag,
    mouth: Lag,
    flow: Lag,
    hiss: Filter,
    last_flow: f64,
    slope: f64,
    air: [Lag; 2],
    deep: Filter,
}

/// Widths, by that of a primary.
const DOWN: f64 = 4.0;
const CHAMBER: f64 = 4.5;
const TAIL_WIDTH: f64 = 2.0;

impl Exhaust {
    pub fn new(cylinders: usize, rate: f64) -> Exhaust {
        // Not quite equal, as on most cars.
        const LENGTHS: [f64; MOST_CYLINDERS] = [0.57, 0.45, 0.50, 0.63, 0.53, 0.58, 0.49, 0.55, 0.60, 0.48, 0.52, 0.57];
        let mut primaries = Vec::new();
        for i in 0..cylinders {
            primaries.push(Pipe::new(LENGTHS[i % MOST_CYLINDERS], HOT, rate));
        }
        Exhaust {
            resistance: EXHAUST_RESISTANCE,
            fading: (-1.0 / (0.0012 * rate)).exp(),
            count: cylinders,
            primaries,
            down: Delay::new(0.9 / HOT + 1.5 / WARM, rate),
            chamber: Pipe::new(0.42, WARM, rate),
            tail: Pipe::new(0.25, TAIL, rate),
            collector_loss: Lag::new(7000.0, rate),
            steepening: Steepening::new(2.4, HOT, rate),
            catalyst: Lag::new(2800.0, rate),
            wool: Lag::new(2200.0, rate),
            mouth: Lag::new(1000.0, rate),
            flow: Lag::new(400.0, rate),
            hiss: Filter::new(900.0, 0.5, rate),
            last_flow: 0.0,
            // One at 500 Hz.
            slope: rate / (2.0 * PI * 500.0),
            air: [Lag::new(6000.0, rate), Lag::new(6000.0, rate)],
            deep: Filter::new(45.0, 0.7, rate),
        }
    }

    /// The wave that comes back to a cylinder's valve.
    pub fn arriving(&self, cylinder: usize) -> f64 {
        self.primaries[cylinder].back.first()
    }

    /// The wave that leaves the valve: what arrived, thrown back, and what the cylinder pushes out.
    pub fn leave(&mut self, cylinder: usize, flow: f64) {
        let pipe = &mut self.primaries[cylinder];
        let arrived = pipe.back.first();
        pipe.forward.push(0.97 * arrived + self.resistance * flow);
    }

    /// The sound outside. `pop` is a pressure that bursts in the collector. Call it after `leave` for each cylinder.
    pub fn next(&mut self, pop: f64, white: f64, noise: f64) -> f64 {
        // All pipes that meet have one pressure there, and what flows in flows out. The catalyst behind them, a block of
        // fine channels, throws back next to nothing, so no wave comes back up the long pipe.
        let mut sum = 0.0;
        for i in 0..self.count {
            sum += self.primaries[i].forward.first();
        }
        let meeting = 2.0 * sum / (self.count as f64 + DOWN) + pop;
        for i in 0..self.count {
            let pipe = &mut self.primaries[i];
            let back = meeting - pipe.forward.first();
            pipe.back.push(0.95 * back);
        }
        let into_down = self.collector_loss.next(meeting);
        let at_muffler = self.down.first();
        self.down.push(0.88 * self.catalyst.next(self.steepening.next(into_down)));

        // Into the muffler, through its wool, and into the tail.
        let from_chamber = self.chamber.back.first();
        let wide = (DOWN - CHAMBER) / (DOWN + CHAMBER);
        let into_chamber = (1.0 + wide) * at_muffler - wide * from_chamber;
        let at_tail = 0.9 * self.wool.next(self.chamber.forward.first());
        self.chamber.forward.push(into_chamber);
        let from_tail = self.tail.back.first();
        let narrow = (CHAMBER - TAIL_WIDTH) / (CHAMBER + TAIL_WIDTH);
        self.chamber.back.push(0.85 * (narrow * at_tail + (1.0 - narrow) * from_tail));
        let into_tail = (1.0 + narrow) * at_tail - narrow * from_tail;

        // The open end throws back what is longer than it is wide, upside down.
        let at_mouth = self.tail.forward.first();
        // Fast gas is turbulent.
        let rush = self.flow.next(at_mouth);
        let hiss = self.hiss.next(white).band * noise * (0.003 + 0.3 * rush * rush + 0.035 * rush.abs());
        self.tail.forward.push(into_tail);
        let thrown = -0.92 * self.mouth.next(at_mouth);
        self.tail.back.push(thrown);

        // What one hears far away is how fast the flow changes, and near by also the flow itself.
        let flow = at_mouth - thrown + hiss;
        let change = (flow - self.last_flow) * self.slope;
        self.last_flow = flow;
        let [first, second] = &mut self.air;
        let far = second.next(first.next(change));
        far + 0.8 * self.deep.next(flow).high
    }
}

/// A runner from each cylinder into a plenum, and a pipe from there through the throttle to the open air.
pub struct Intake {
    pub resistance: f64,
    count: usize,
    runners: Vec<Pipe>,
    snorkel: Pipe,
    plenum: Lag,
    mouth: Lag,
    throttle: Ramp,
    hiss: Filter,
    flow: Lag,
    last_flow: f64,
    slope: f64,
    air: Lag,
}

/// The width of the snorkel by that of a runner, when the throttle is open.
const SNORKEL: f64 = 1.6;

impl Intake {
    pub fn new(cylinders: usize, rate: f64) -> Intake {
        const LENGTHS: [f64; MOST_CYLINDERS] = [0.33, 0.31, 0.31, 0.33, 0.32, 0.30, 0.34, 0.32, 0.31, 0.33, 0.30, 0.34];
        let mut runners = Vec::new();
        for i in 0..cylinders {
            runners.push(Pipe::new(LENGTHS[i % MOST_CYLINDERS], COOL, rate));
        }
        Intake {
            resistance: INTAKE_RESISTANCE,
            count: cylinders,
            runners,
            snorkel: Pipe::new(0.42, COOL, rate),
            plenum: Lag::new(2200.0, rate),
            mouth: Lag::new(1800.0, rate),
            throttle: Ramp::default(),
            hiss: Filter::new(1100.0, 0.6, rate),
            flow: Lag::new(400.0, rate),
            last_flow: 0.0,
            slope: rate / (2.0 * PI * 500.0),
            air: Lag::new(4000.0, rate),
        }
    }

    pub fn control(&mut self, gas: f64) {
        self.throttle.aim(0.06 + 0.94 * gas);
    }

    pub fn arriving(&self, cylinder: usize) -> f64 {
        self.runners[cylinder].back.first()
    }

    /// `flow` is what the cylinder pushes out, which is below 0 while it draws air.
    pub fn leave(&mut self, cylinder: usize, flow: f64) {
        let pipe = &mut self.runners[cylinder];
        let arrived = pipe.back.first();
        pipe.forward.push(0.96 * arrived + self.resistance * flow);
    }

    pub fn next(&mut self, white: f64, noise: f64) -> f64 {
        let throttle = self.throttle.next();
        let width = SNORKEL * throttle;
        let from_snorkel = self.snorkel.back.first();
        let mut sum = width * from_snorkel;
        for i in 0..self.count {
            sum += self.runners[i].forward.first();
        }
        let meeting = self.plenum.next(2.0 * sum / (self.count as f64 + width));
        for i in 0..self.count {
            let pipe = &mut self.runners[i];
            let back = meeting - pipe.forward.first();
            pipe.back.push(0.92 * back);
        }
        let at_mouth = self.snorkel.forward.first();
        self.snorkel.forward.push(0.97 * (meeting - from_snorkel));
        let thrown = -0.9 * self.mouth.next(at_mouth);
        self.snorkel.back.push(thrown);
        let rush = self.flow.next(at_mouth);
        let hiss = self.hiss.next(white).band * noise * 0.06 * rush.abs();
        let flow = at_mouth - thrown + hiss;
        // The throttle's own movement isn't heard, so it comes after the difference.
        let change = throttle * (flow - self.last_flow) * self.slope;
        self.last_flow = flow;
        4.0 * self.air.next(change)
    }
}
