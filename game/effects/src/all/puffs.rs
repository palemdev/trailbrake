//! Pieces of smoke and dust, each of which grows, slows down, thins out and is gone.

use math::{clamp, smooth_step, vec3, Vec3};

/// There are never more. The oldest one goes first.
const MOST: usize = 480;
/// How soon the air has stopped a piece, in s.
const STOPS: f64 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Of rubber.
    Smoke,
    /// From grass and bare soil.
    Dust,
    /// From a gravel trap: paler, and more of it.
    Gravel,
}

/// A piece as it began.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub kind: Kind,
    /// On the ground, in the world.
    pub place: Vec3,
    pub velocity: Vec3,
    /// When, in s.
    pub born: f64,
    /// How thick it is at first, from 0 to 1.
    pub thick: f64,
    /// Differs from piece to piece, from 0 to 1.
    pub chance: f64,
}

/// A piece as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub kind: Kind,
    /// Of its middle, in the world.
    pub middle: Vec3,
    /// In m.
    pub radius: f64,
    pub thick: f64,
    /// Of the ground below where it began.
    pub ground: f64,
    pub chance: f64,
}

impl Kind {
    /// In s.
    fn life(self) -> f64 {
        match self {
            Kind::Smoke => 2.2,
            Kind::Dust => 1.6,
            Kind::Gravel => 2.4,
        }
    }

    /// Its radius at first and at its end, in m.
    fn radii(self) -> (f64, f64) {
        match self {
            Kind::Smoke => (0.28, 2.1),
            Kind::Dust => (0.30, 1.6),
            Kind::Gravel => (0.35, 2.3),
        }
    }
}

impl Puff {
    fn age(&self, now: f64) -> f64 {
        (now - self.born) / self.kind.life()
    }

    fn seen(&self, now: f64) -> Seen {
        let age = clamp(self.age(now), 0.0, 1.0);
        let seconds = age * self.kind.life();
        let (small, large) = self.kind.radii();
        // It bursts out and then spreads slowly.
        let radius = small + (large - small) * age.sqrt() * (0.8 + 0.4 * self.chance);
        let gone = self.velocity * (STOPS * (1.0 - (-seconds / STOPS).exp()));
        let rises = 0.35 * seconds * (0.5 + self.chance);
        Seen {
            kind: self.kind,
            middle: self.place + gone + vec3(0.0, 0.0, 0.55 * radius + rises),
            radius,
            thick: self.thick * smooth_step(0.0, 0.04, age) * (1.0 - age) * (1.0 - age),
            ground: self.place.z,
            chance: self.chance,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Puffs {
    all: Vec<Puff>,
    /// Where the next one goes once there are `MOST`.
    next: usize,
}

impl Puffs {
    pub fn new() -> Puffs {
        Puffs { all: Vec::new(), next: 0 }
    }

    pub fn clear(&mut self) {
        self.all.clear();
        self.next = 0;
    }

    pub fn add(&mut self, puff: Puff) {
        if !(puff.place.is_finite() && puff.velocity.is_finite()) {
            return;
        }
        if self.all.len() < MOST {
            self.all.push(puff);
        } else {
            self.next %= MOST;
            self.all[self.next] = puff;
            self.next += 1;
        }
    }

    pub fn forget(&mut self, now: f64) {
        let count = self.all.len();
        self.all.retain(|puff| puff.age(now) < 1.0);
        if self.all.len() < count {
            // They lie from the oldest to the newest again.
            self.all.sort_by(|a, b| a.born.total_cmp(&b.born));
            self.next = 0;
        }
    }

    pub fn seen(&self, now: f64) -> impl Iterator<Item = Seen> + '_ {
        self.all.iter().map(move |puff| puff.seen(now))
    }
}
