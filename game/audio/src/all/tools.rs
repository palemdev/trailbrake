//! The small parts that everything else is made of: chance, filters, delays and glides.
//!
//! All state is `f64`, so that low filters are exact and nothing decays into denormal numbers within hours. The
//! generator below also puts a trace of noise into whatever would else fall silent.

use std::f64::consts::PI;

/// Reading a rate that no device has could make a filter unstable, so rates are held to this range.
pub const LOWEST_RATE: u32 = 8000;
pub const HIGHEST_RATE: u32 = 384_000;

/// The sine of `turns` whole turns, for any finite number that fits an `i64`. The error is below 0.0002.
pub fn wave(turns: f64) -> f64 {
    let rest = turns - turns.floor();
    // From -1 to 1 over the half turns around the peak and the trough.
    let x = if rest < 0.25 {
        4.0 * rest
    } else if rest < 0.75 {
        2.0 - 4.0 * rest
    } else {
        4.0 * rest - 4.0
    };
    let square = x * x;
    x * (1.570_794_9 - square * (0.645_892_9 - square * (0.079_434_3 - square * 0.004_337_1)))
}

/// `x` without its whole numbers, from 0 up to 1.
pub fn part(x: f64) -> f64 {
    x - x.floor()
}

/// From 0 to 1 as `x` goes from 0 to 1, level at both ends.
pub fn eased(x: f64) -> f64 {
    let x = math::clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The share of the way that a value goes in `time` seconds if it takes `constant` to go most of it.
pub fn share_in(time: f64, constant: f64) -> f64 {
    1.0 - (-time / constant).exp()
}

/// The same sequence on every run, so that a recording can be made again.
pub struct Chance {
    state: u64,
    noise: f64,
}

impl Chance {
    pub fn new(seed: u64, rate: f64) -> Chance {
        Chance { state: seed | 1, noise: (rate / 48000.0).sqrt() }
    }

    /// Evenly from -1 to 1.
    pub fn next(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state >> 11) as f64 * (1.0 / (1u64 << 52) as f64) - 1.0
    }

    /// White noise, as loud in each hertz at any rate. At 48000 per second it goes from -1 to 1.
    pub fn noise(&mut self) -> f64 {
        self.noise * self.next()
    }

    /// Evenly from 0 to 1.
    pub fn share(&mut self) -> f64 {
        0.5 + 0.5 * self.next()
    }

    /// Nearly normal, with a deviation of 1 and never beyond 3.
    pub fn bell(&mut self) -> f64 {
        self.next() + self.next() + self.next()
    }
}

/// Follows its input with a lag: a low-pass of 6 dB per octave.
#[derive(Clone, Copy)]
pub struct Lag {
    pub now: f64,
    share: f64,
}

impl Lag {
    /// `frequency` is where 3 dB are lost, in Hz.
    pub fn new(frequency: f64, rate: f64) -> Lag {
        Lag { now: 0.0, share: share_in(1.0 / rate, 1.0 / (2.0 * PI * frequency)) }
    }

    pub fn next(&mut self, x: f64) -> f64 {
        self.now += (x - self.now) * self.share;
        self.now
    }
}

/// The three outputs of a filter of the second order.
#[derive(Clone, Copy)]
pub struct Bands {
    pub low: f64,
    /// 1 at the filter's frequency, however narrow it is.
    pub band: f64,
    pub high: f64,
}

/// A state variable filter, which may be retuned at any time without a click.
#[derive(Clone, Copy)]
pub struct Filter {
    first: f64,
    second: f64,
    damping: f64,
    a: f64,
    b: f64,
    c: f64,
}

impl Filter {
    /// `sharpness` is the frequency by the width of the band: 0.7 has no peak, and 10 rings.
    pub fn new(frequency: f64, sharpness: f64, rate: f64) -> Filter {
        let mut filter = Filter { first: 0.0, second: 0.0, damping: 1.0, a: 0.0, b: 0.0, c: 0.0 };
        filter.tune(frequency, sharpness, rate);
        filter
    }

    pub fn tune(&mut self, frequency: f64, sharpness: f64, rate: f64) {
        let angle = PI * math::clamp(frequency / rate, 0.0001, 0.45);
        let g = angle.sin() / angle.cos();
        self.damping = 1.0 / sharpness.max(0.1);
        self.a = 1.0 / (1.0 + g * (g + self.damping));
        self.b = g * self.a;
        self.c = g * self.b;
    }

    pub fn next(&mut self, x: f64) -> Bands {
        let rest = x - self.second;
        let band = self.a * self.first + self.b * rest;
        let low = self.second + self.b * self.first + self.c * rest;
        self.first = 2.0 * band - self.first;
        self.second = 2.0 * low - self.second;
        Bands { low, band: self.damping * band, high: x - self.damping * band - low }
    }
}

/// Gives back what went in some samples ago.
pub struct Delay {
    line: Vec<f64>,
    at: usize,
}

impl Delay {
    /// To the nearest sample, and at least one.
    pub fn new(seconds: f64, rate: f64) -> Delay {
        let length = math::clamp(seconds * rate, 1.0, 100_000.0).round() as usize;
        Delay { line: vec![0.0; length], at: 0 }
    }

    /// What comes out now. `push` then takes its place.
    pub fn first(&self) -> f64 {
        self.line[self.at]
    }

    pub fn push(&mut self, x: f64) {
        self.line[self.at] = x;
        self.at += 1;
        if self.at >= self.line.len() {
            self.at = 0;
        }
    }
}

/// A gain that goes in a straight line from one control tick to the next.
#[derive(Clone, Copy, Default)]
pub struct Ramp {
    now: f64,
    step: f64,
}

impl Ramp {
    /// To be at `goal` after `CHUNK` calls of `next`.
    pub fn aim(&mut self, goal: f64) {
        // Far below hearing, and on its way to numbers that are slow to calculate with.
        let goal = if goal.abs() < 1e-7 { 0.0 } else { goal };
        self.step = (goal - self.now) * (1.0 / CHUNK as f64);
    }

    pub fn next(&mut self) -> f64 {
        self.now += self.step;
        self.now
    }

    /// Whether it is 0 and stays there until the next `aim`.
    pub fn is_silent(&self) -> bool {
        self.now.abs() < 1e-9 && self.step.abs() < 1e-12
    }
}

/// Samples from one control tick to the next. Filters are retuned and gains are aimed anew at each.
pub const CHUNK: usize = 32;
