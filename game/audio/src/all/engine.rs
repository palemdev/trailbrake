//! The engine: gas goes through the valves of each cylinder and sets the air in the pipes swinging.
//!
//! Each cylinder is a volume whose pressure follows from its piston, from burning, and from what passes the valves.
//! Pressures are above the outside's, in atmospheres. A phase of 1 is a whole cycle, two turns of the crankshaft, and 0
//! is where the cylinder fires. That gives the sound its rhythm, its change with speed and load, and what differs from
//! one cylinder to the next. The pipes in `pipes` give it its colour.

use super::pipes::{Exhaust, Intake};
use super::scene::{Facts, Scene, MOST_CYLINDERS};
use super::tools::{eased, part, share_in, wave, Bands, Chance, Filter, Lag, Ramp, CHUNK};
use math::{clamp, smooth_step};
use std::f64::consts::PI;

/// When the valves open and close: 45 degrees before and 15 after the dead centres for the exhaust, and 15 before and 50
/// after for the intake, as in a sporty engine.
const EXHAUST_OPENS: f64 = 135.0 / 720.0;
const EXHAUST_CLOSES: f64 = 375.0 / 720.0;
const INTAKE_OPENS: f64 = 345.0 / 720.0;
const INTAKE_CLOSES: f64 = 590.0 / 720.0;
/// Burning takes 50 degrees.
const BURNING: f64 = 50.0 / 720.0;
/// What is left above the piston, by what the piston sweeps. The compression ratio is 11.
const CHAMBER: f64 = 0.1;
/// Cylinder volumes per second and atmosphere through an open valve. The pressure halves in half a millisecond.
const EXHAUST_FLOW: f64 = 1400.0;
const INTAKE_FLOW: f64 = 550.0;
/// By how much burning multiplies the pressure. It leaves 4 atmospheres when the exhaust valve opens at full load.
const HEAT: f64 = 3.4;
/// The pressure in the intake behind a closed throttle, and what an open one adds.
const VACUUM: f64 = 0.70;
const FILLING: f64 = 0.27;
/// How much a cylinder differs from the others, for as long as the engine lives: in strength, and in when it fires.
const STRENGTH: [f64; MOST_CYLINDERS] = [1.0, 0.91, 1.07, 0.96, 1.02, 0.95, 1.04, 0.98, 0.96, 1.03, 0.94, 1.01];
const LATENESS: [f64; MOST_CYLINDERS] = [0.0, 0.0016, -0.0012, 0.0008, -0.0006, 0.0013, -0.0015, 0.0004, 0.0011, -0.0009, 0.0006, -0.0003];

#[derive(Clone, Copy)]
struct Cylinder {
    /// In the cycle.
    phase: f64,
    /// Pressure times volume.
    charge: f64,
    /// What it held before it burnt, and by how much burning multiplies that.
    before: f64,
    heat: f64,
    is_burning: bool,
    /// The clatter of its valves and of its burning, which fades.
    tick: f64,
    index: usize,
}

/// What the engine does until the next control tick.
#[derive(Clone, Copy, Default)]
struct Work {
    /// Chance of a pop per sample, and its strength.
    pops: f64,
    pop: f64,
    /// How much the strength of a cylinder varies from cycle to cycle.
    unevenness: f64,
    is_fired: bool,
}

pub struct Engine {
    rate: f64,
    cylinders: [Cylinder; MOST_CYLINDERS],
    count: usize,
    facts: Facts,
    phase: f64,
    /// In cycles per sample.
    pace: Ramp,
    gas: Ramp,
    noise: Ramp,
    clatter: Ramp,
    loudness: Ramp,
    work: Work,
    /// Slow changes of an idling engine.
    drift: Lag,
    limiter: Limiter,
    /// Whether the limiter works, from 0 to 1.
    stutter: Lag,
    /// The gas as heard at the end of the exhaust.
    felt: Lag,
    throttle: Lag,
    /// Fuel that is left in the exhaust after lifting, which pops.
    unburnt: f64,
    last_gas: f64,
    /// A pop under way: how far it is, how fast it goes, and how strong it is.
    popping: (f64, f64, f64),
    exhaust: Exhaust,
    intake: Intake,
    block: [Filter; 3],
    hiss: Filter,
    starter: Starter,
}

impl Engine {
    pub fn new(facts: &Facts, rate: f64) -> Engine {
        let idle = Cylinder { phase: 0.0, charge: 0.4, before: 0.4, heat: 0.0, is_burning: false, tick: 0.0, index: 0 };
        let mut cylinders = [idle; MOST_CYLINDERS];
        for i in 0..facts.cylinders {
            cylinders[i].index = i;
            cylinders[i].phase = part(i as f64 / facts.cylinders as f64 + LATENESS[i] + 0.05);
        }
        Engine {
            rate,
            cylinders,
            count: facts.cylinders,
            facts: *facts,
            phase: 0.0,
            pace: Ramp::default(),
            gas: Ramp::default(),
            noise: Ramp::default(),
            clatter: Ramp::default(),
            loudness: Ramp::default(),
            work: Work::default(),
            drift: Lag::new(1.5, rate / CHUNK as f64),
            limiter: Limiter { left: 0.0, is_cut: false },
            stutter: Lag::new(8.0, rate / CHUNK as f64),
            felt: Lag::new(8.0, rate / CHUNK as f64),
            throttle: Lag::new(8.0, rate / CHUNK as f64),
            unburnt: 0.0,
            last_gas: 0.0,
            popping: (1.0, 0.0, 0.0),
            exhaust: Exhaust::new(facts.cylinders, rate),
            intake: Intake::new(facts.cylinders, rate),
            block: [Filter::new(820.0, 2.5, rate), Filter::new(1750.0, 3.0, rate), Filter::new(3300.0, 2.0, rate)],
            hiss: Filter::new(1500.0, 0.5, rate),
            starter: Starter { filter: Filter::new(900.0, 1.0, rate), gain: Ramp::default(), turns: 0.0, pace: Ramp::default() },
        }
    }

    /// Once per `CHUNK` samples.
    pub fn control(&mut self, scene: &Scene, is_stalled: bool, is_shifting: bool, chance: &mut Chance) {
        let time = CHUNK as f64 / self.rate;
        let idling = 1.0 - smooth_step(1.2, 2.2, scene.engine_speed / self.facts.idle_speed);
        let share = scene.engine_speed / self.facts.speed_limit;

        let is_limited = !is_stalled && !is_shifting && scene.throttle > 0.2 && scene.engine_speed > self.facts.speed_limit - 4.0;
        let (gas, wobble) = self.limiter.next(is_limited, scene.gas, time, chance);

        let drift = self.drift.next(chance.bell()) * (0.004 + 0.07 * idling);
        self.pace.aim(scene.engine_speed * (1.0 + drift + wobble) / (4.0 * PI) / self.rate);
        self.gas.aim(gas);

        // Lifting at speed leaves fuel in the exhaust for a second or so.
        let is_lifted = gas < 0.07 && share > 0.25;
        if is_lifted && self.last_gas > gas {
            self.unburnt = (self.unburnt + 2.0 * (self.last_gas - gas)).min(1.0);
        }
        self.last_gas = gas;
        self.unburnt *= 1.0 - share_in(time, 0.7);
        let overrun = if is_lifted { smooth_step(0.25, 0.5, share) } else { 0.0 };
        let cut = if self.limiter.is_cut { 0.5 } else { 0.0 };
        self.work = Work {
            pops: (overrun * (1.5 + 45.0 * self.unburnt) + 24.0 * cut) / self.rate,
            pop: 0.08 + 0.22 * self.unburnt.max(cut),
            unevenness: 0.025 + 0.13 * idling + 0.08 * (1.0 - eased(4.0 * gas)),
            is_fired: !is_stalled,
        };

        self.noise.aim(0.15 + 0.85 * gas);
        self.clatter.aim(if is_stalled { 0.0 } else { (0.35 + 0.65 * gas) * (0.6 + 0.4 * eased(share)) });
        // What a cylinder does takes time to come out of the pipes, so the loudness follows the gas with a delay.
        let felt = self.felt.next(gas);
        // The pulses alone would be hard to hear at idle, and get no louder near the limiter, where everything on an
        // engine shakes.
        let straining = 2.0 * smooth_step(0.55, 1.0, share) * felt;
        // A lone shot into quiet pipes is louder than one of many, so the limiter's have to be softer.
        let softened = 1.0 - 0.15 * self.stutter.next(if is_limited { 1.0 } else { 0.0 });
        self.loudness.aim((1.0 + 1.6 * idling) * (1.0 + straining) * softened);
        // The throttle stays open while the limiter cuts the fuel.
        self.intake.control(self.throttle.next(if is_limited { 1.0 } else { scene.gas }));
        self.starter.control(scene, is_stalled, self.rate);
    }

    /// The exhaust, the intake, and the engine's own noises.
    pub fn next(&mut self, chance: &mut Chance) -> f64 {
        let pace = self.pace.next();
        let gas = self.gas.next();
        let supply = VACUUM + FILLING * gas - 1.0;
        let white = chance.noise();
        let mut clatter = 0.0;
        for i in 0..self.count {
            let out = self.exhaust.arriving(i);
            let inward = self.intake.arriving(i);
            let cylinder = &mut self.cylinders[i];
            cylinder.phase += pace;
            if cylinder.phase >= 1.0 {
                cylinder.phase -= 1.0;
                cylinder.fire(gas, &self.work, chance);
            }
            let (flow_out, flow_in) = cylinder.next(1.0 / self.rate, out, inward, supply, self.exhaust.resistance, self.intake.resistance);
            self.exhaust.leave(i, flow_out);
            self.intake.leave(i, -flow_in);
            clatter += cylinder.tick;
            cylinder.tick *= self.exhaust.fading;
        }
        self.phase = self.cylinders[0].phase;

        if self.popping.0 >= 1.0 && chance.share() < self.work.pops {
            // 1.5 to 4 ms.
            let length = 0.0015 + 0.0025 * chance.share();
            self.popping = (0.0, 1.0 / (length * self.rate), self.work.pop * (0.25 + 0.75 * chance.share()));
        }
        let mut pop = 0.0;
        if self.popping.0 < 1.0 {
            let x = self.popping.0;
            pop = self.popping.2 * 16.0 * x * x * (1.0 - x) * (1.0 - x);
            self.popping.0 += self.popping.1;
        }
        let noise = self.noise.next();
        let exhaust = self.exhaust.next(pop, white, noise);
        let intake = self.intake.next(white, noise);

        let knock = clatter * (0.35 + 0.65 * white) * self.clatter.next();
        let [low, middle, high] = &mut self.block;
        let block = low.next(knock).band + 0.7 * middle.next(knock).band + 0.35 * high.next(knock).band;
        let Bands { band: hiss, .. } = self.hiss.next(white);
        let sum = exhaust + intake + 0.10 * block + 0.0006 * noise * hiss;
        self.loudness.next() * sum + self.starter.next(self.phase, white)
    }
}

impl Cylinder {
    /// At the upper dead centre.
    fn fire(&mut self, gas: f64, work: &Work, chance: &mut Chance) {
        let is_fired = work.is_fired && gas > 0.004;
        let strength = STRENGTH[self.index] * (1.0 + work.unevenness * chance.bell());
        self.before = self.charge;
        self.heat = if is_fired { HEAT * eased(gas / 0.08) * (0.5 + 0.5 * gas) * strength.max(0.0) } else { 0.0 };
        self.is_burning = true;
        self.tick += 0.3 + 0.7 * self.heat * self.before / HEAT;
    }

    /// What goes out through the exhaust valve and in through the intake valve in cylinder volumes per second, against
    /// the waves that arrive there. Either is below 0 if it goes the wrong way.
    fn next(&mut self, time: f64, out: f64, inward: f64, supply: f64, out_resistance: f64, in_resistance: f64) -> (f64, f64) {
        let phase = self.phase;
        if self.is_burning {
            let done = phase / BURNING;
            self.charge = self.before * (1.0 + self.heat * eased(done));
            self.is_burning = done < 1.0;
            return (0.0, 0.0);
        }
        if phase < EXHAUST_OPENS || phase > INTAKE_CLOSES {
            return (0.0, 0.0);
        }
        let volume = CHAMBER + 0.5 - 0.5 * wave(2.0 * phase + 0.25);
        let pressure = self.charge / volume - 1.0;
        let mut flow_out = 0.0;
        let mut flow_in = 0.0;
        // A wave that arrives at a pipe's end is thrown back there, so its pressure counts twice.
        if phase < EXHAUST_CLOSES {
            let open = EXHAUST_FLOW * lift(phase, EXHAUST_OPENS, EXHAUST_CLOSES);
            flow_out = open * (pressure - 2.0 * out) / (1.0 + open * out_resistance);
        }
        if phase > INTAKE_OPENS {
            let open = INTAKE_FLOW * lift(phase, INTAKE_OPENS, INTAKE_CLOSES);
            flow_in = open * (supply + 2.0 * inward - pressure) / (1.0 + open * in_resistance);
        }
        // Even at a low rate, no more goes out than is there.
        self.charge = clamp(self.charge + (flow_in - flow_out) * time, 0.2 * self.charge, 20.0);
        (flow_out, flow_in)
    }
}

/// How far a valve is open, up to 1.
fn lift(phase: f64, opens: f64, closes: f64) -> f64 {
    let x = (phase - opens) / (closes - opens);
    let hill = clamp(4.0 * x * (1.0 - x), 0.0, 1.0);
    hill * (2.0 - hill)
}

/// Cuts the fuel for a few cycles and gives it back for a few, some 14 times per second.
struct Limiter {
    /// Seconds until it changes its mind.
    left: f64,
    is_cut: bool,
}

impl Limiter {
    /// The gas that is burnt, and how much faster or slower the engine turns.
    fn next(&mut self, is_limited: bool, gas: f64, time: f64, chance: &mut Chance) -> (f64, f64) {
        if !is_limited {
            *self = Limiter { left: 0.0, is_cut: false };
            return (gas, 0.0);
        }
        self.left -= time;
        if self.left <= 0.0 {
            self.is_cut = !self.is_cut;
            let length = if self.is_cut { 0.042 } else { 0.030 };
            self.left = length * (1.0 + 0.12 * chance.next());
        }
        if self.is_cut { (0.0, -0.004) } else { (gas.max(0.7), 0.004) }
    }
}

/// An electric motor that turns the flywheel by its teeth.
struct Starter {
    filter: Filter,
    gain: Ramp,
    turns: f64,
    /// Teeth per sample.
    pace: Ramp,
}

impl Starter {
    const TEETH: f64 = 110.0;

    fn control(&mut self, scene: &Scene, is_stalled: bool, rate: f64) {
        let is_turning = is_stalled && scene.throttle > 0.05;
        let teeth = Starter::TEETH * scene.engine_speed / (2.0 * PI);
        self.gain.aim(if is_turning { 0.05 * smooth_step(1.0, 10.0, scene.engine_speed) } else { 0.0 });
        self.pace.aim(clamp(teeth, 0.0, 0.1 * rate) / rate);
    }

    /// `phase` is that of a cylinder. The motor strains against each compression.
    fn next(&mut self, phase: f64, white: f64) -> f64 {
        self.turns = part(self.turns + self.pace.next());
        let gain = self.gain.next();
        if self.gain.is_silent() {
            return 0.0;
        }
        let tone = wave(self.turns) + 0.5 * wave(2.0 * self.turns) + 0.4 * wave(3.0 * self.turns) + 0.5 * white;
        gain * (0.7 + 0.3 * wave(4.0 * phase)) * self.filter.next(tone).low
    }
}
