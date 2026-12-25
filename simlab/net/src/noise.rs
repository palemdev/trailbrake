//! Random numbers that are the same in each run, and hands that are restless by them.

pub struct Noise(u64);

impl Noise {
    pub fn new(seed: u64) -> Noise {
        Noise((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// From 0 to just below 1.
    pub fn share(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// From -1 to 1.
    pub fn both_ways(&mut self) -> f64 {
        2.0 * self.share() - 1.0
    }
}

/// What is added to the steering. It wobbles by up to a share of the lock, and now and then jerks by five times as much.
pub struct Hands {
    noise: Noise,
    restless: f64,
    aim: f64,
    jerk: f64,
    jerk_left: u32,
    until_next: u32,
    now: f64,
}

impl Hands {
    pub fn new(seed: u64, restless: f64) -> Hands {
        Hands { noise: Noise::new(seed), restless, aim: 0.0, jerk: 0.0, jerk_left: 0, until_next: 0, now: 0.0 }
    }

    /// For the next tick.
    pub fn next(&mut self) -> f64 {
        if self.until_next == 0 {
            (self.aim, self.until_next) = (self.restless * self.noise.both_ways(), 40);
        }
        self.until_next -= 1;
        if self.jerk_left == 0 && self.noise.share() < 0.0008 {
            (self.jerk, self.jerk_left) = (5.0 * self.restless * self.noise.both_ways(), 100);
        }
        self.jerk_left = self.jerk_left.max(1) - 1;
        self.now += 0.05 * (self.aim + if self.jerk_left > 0 { self.jerk } else { 0.0 } - self.now);
        self.now
    }
}
