//! The sound of a car, made as it is played.
//!
//! `Voice` turns snapshots into samples. The engine is a small model of cylinders and pipes, and the rest is filtered
//! noise and a few tones. `Others` adds the engines of the cars around it in a race, and `Tone` a short tone when
//! the display has something new. `Pace` says how many samples to make per frame, so that the device never runs dry and the
//! sound isn't late. `lab` renders drives into files, with tools that measure them.

mod around;
mod engine;
mod example;
mod mix;
mod others;
mod pace;
mod pipes;
mod scene;
#[cfg(test)]
mod tests;
mod tone;
mod tools;
mod turbo;
mod tyres;

pub use example::example;
pub use others::{Other, Others};
pub use pace::Pace;
pub use tone::Tone;

use around::Around;
use engine::Engine;
use mix::Mix;
use scene::{Facts, Scene};
use tb_types::{CarInfo, Snapshot};
use tools::{eased, share_in, Chance, CHUNK};
use turbo::Turbo;
use tyres::Tyres;

/// Seconds in which the sound comes and goes.
const COMING: f64 = 0.08;
const GOING: f64 = 0.05;
/// A snapshot's numbers go in a line to the next one's over a block, and this rounds the corners. It is applied twice.
const ROUNDING: f64 = 0.004;

/// How loud each part is. 1 is as it was meant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub engine: f64,
    pub tyres: f64,
    /// Wind, gears, and blows.
    pub around: f64,
}

/// What a car drives through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wet {
    /// The depth of the water on the road, in mm.
    pub water: f64,
    /// How hard it rains, from 0 to 1.
    pub rain: f64,
}

/// What comes with a snapshot and doesn't glide.
#[derive(Clone, Copy)]
struct Moment {
    epoch: u64,
    is_stalled: bool,
    is_shifting: bool,
    gear: i32,
    blow: Option<u64>,
}

pub struct Voice {
    rate: f64,
    facts: Facts,
    volumes: Volumes,
    wet: Wet,
    chance: Chance,
    engine: Engine,
    /// Only of a car that has one.
    turbo: Option<Turbo>,
    tyres: Tyres,
    around: Around,
    mix: Mix,
    /// The scene moves from `from` to `to`, and `share` of the way is done.
    from: Scene,
    to: Scene,
    share: f64,
    /// What the scene is when its corners are rounded once and twice.
    round: Scene,
    rounder: Scene,
    rounding: f64,
    /// Of the snapshot that is heard now, or `None` before the first one and once it has faded out.
    moment: Option<Moment>,
    /// From 0 for silence to 1.
    presence: f64,
    /// Samples to the next control tick.
    left: usize,
}

impl Voice {
    /// `rate` is in samples per second. One outside of 8000 to 384000 counts as the nearest of these.
    pub fn new(car: &CarInfo, rate: u32) -> Voice {
        let rate = rate.clamp(tools::LOWEST_RATE, tools::HIGHEST_RATE) as f64;
        let facts = Facts::new(car);
        Voice {
            rate,
            facts,
            volumes: Volumes { engine: 1.0, tyres: 1.0, around: 1.0 },
            wet: Wet { water: 0.0, rain: 0.0 },
            chance: Chance::new(0x9E37_79B9_7F4A_7C15, rate),
            engine: Engine::new(&facts, rate),
            turbo: facts.has_turbo.then(|| Turbo::new(&facts, rate)),
            tyres: Tyres::new(rate),
            around: Around::new(facts.is_racing, rate),
            mix: Mix::new(rate),
            from: Scene::default(),
            to: Scene::default(),
            share: 1.0,
            round: Scene::default(),
            rounder: Scene::default(),
            rounding: share_in(CHUNK as f64 / rate, ROUNDING),
            moment: None,
            presence: 0.0,
            left: 0,
        }
    }

    /// Each from 0 to 4. A number that isn't finite counts as 0.
    pub fn set_volumes(&mut self, volumes: Volumes) {
        let safe = |x: f64| math::clamp_finite(x, 0.0, 4.0);
        self.volumes = Volumes { engine: safe(volumes.engine), tyres: safe(volumes.tyres), around: safe(volumes.around) };
    }

    /// It counts from the next call of `play` on. The world is dry at first. A number that isn't finite counts as 0.
    pub fn set_wet(&mut self, wet: Wet) {
        self.wet = Wet { water: math::clamp_finite(wet.water, 0.0, 10.0), rain: math::clamp_finite(wet.rain, 0.0, 1.0) };
    }

    fn scene(&self, snapshot: &Snapshot) -> Scene {
        Scene { water: self.wet.water, rain: self.wet.rain, ..Scene::of(snapshot, &self.facts) }
    }

    /// Fills `samples` with the sound that comes next, from -1 to 1, for a car that is now as in `snapshot`. `None` fades
    /// to silence, for a pause, and so does a snapshot with a fault. A new epoch fades out and in again.
    ///
    /// The sound goes evenly from the last snapshot to this one while the block lasts, so a block should be as long as
    /// the time between the two. Numbers that aren't finite count as 0, and any others are held to what a car can do.
    pub fn play(&mut self, snapshot: Option<&Snapshot>, samples: &mut [f32]) {
        let heard = match snapshot {
            Some(snapshot) if snapshot.fault.is_none() => Some(snapshot),
            _ => None,
        };
        let is_same = match (&self.moment, heard) {
            (Some(moment), Some(snapshot)) => moment.epoch == snapshot.epoch,
            _ => false,
        };
        let mut samples = samples;
        if !is_same && self.moment.is_some() {
            // The old scene has to go first.
            let count = self.fade_out(samples);
            samples = &mut samples[count..];
        }
        if samples.is_empty() {
            return;
        }
        match heard {
            None => samples.fill(0.0),
            Some(snapshot) => {
                if self.moment.is_none() {
                    self.begin(snapshot);
                } else {
                    self.go_on(snapshot, samples.len() as f64 / self.rate);
                }
                let pace = 1.0 / samples.len() as f64;
                let coming = 1.0 / (COMING * self.rate);
                for sample in samples {
                    self.presence = (self.presence + coming).min(1.0);
                    self.share = (self.share + pace).min(1.0);
                    *sample = self.next() as f32;
                }
                self.from = self.to;
                self.share = 0.0;
            }
        }
    }

    /// Gives how many samples it took of these, which is all of them if it isn't silent yet.
    fn fade_out(&mut self, samples: &mut [f32]) -> usize {
        let going = 1.0 / (GOING * self.rate);
        for i in 0..samples.len() {
            self.presence -= going;
            if self.presence <= 0.0 {
                self.presence = 0.0;
                self.moment = None;
                return i;
            }
            samples[i] = self.next() as f32;
        }
        samples.len()
    }

    /// After silence. Nothing glides here from what was before.
    fn begin(&mut self, snapshot: &Snapshot) {
        let scene = self.scene(snapshot);
        self.from = scene;
        self.to = scene;
        self.round = scene;
        self.rounder = scene;
        if let Some(turbo) = &mut self.turbo {
            turbo.begin(&scene);
        }
        self.moment = Some(moment(snapshot));
    }

    /// `elapsed` is the time since the last snapshot in s.
    fn go_on(&mut self, snapshot: &Snapshot, elapsed: f64) {
        let now = moment(snapshot);
        if let Some(last) = self.moment {
            if now.gear != last.gear && now.gear != 0 {
                self.around.shift();
            }
            if let (true, Some(blow)) = (now.blow != last.blow, snapshot.last_blow) {
                self.around.hit(math::clamp_finite(blow.speed, 0.0, 100.0));
            }
        }
        self.moment = Some(now);
        self.to = self.scene(snapshot).after(&self.from, elapsed);
    }

    fn next(&mut self) -> f64 {
        if self.left == 0 {
            self.left = CHUNK;
            self.control();
        }
        self.left -= 1;
        let engine = self.engine.next(&mut self.chance);
        let turbo = self.turbo.as_mut().map_or(0.0, |turbo| turbo.next(&mut self.chance));
        let sum = self.volumes.engine * (self.mix.body(engine) + turbo)
            + self.volumes.tyres * self.tyres.next(&mut self.chance)
            + self.volumes.around * self.around.next(&mut self.chance);
        self.mix.out(sum) * eased(self.presence)
    }

    fn control(&mut self) {
        let goal = self.from.toward(&self.to, self.share);
        self.round = self.round.toward(&goal, self.rounding);
        self.rounder = self.rounder.toward(&self.round, self.rounding);
        let (is_stalled, is_shifting) = match &self.moment {
            Some(moment) => (moment.is_stalled, moment.is_shifting),
            None => (true, false),
        };
        self.engine.control(&self.rounder, is_stalled, is_shifting, &mut self.chance);
        if let Some(turbo) = &mut self.turbo {
            turbo.control(&self.rounder);
        }
        self.tyres.control(&self.rounder, &mut self.chance);
        self.around.control(&self.rounder, &mut self.chance);
    }
}

fn moment(snapshot: &Snapshot) -> Moment {
    Moment {
        epoch: snapshot.epoch,
        is_stalled: snapshot.is_stalled,
        is_shifting: snapshot.gear != snapshot.next_gear,
        gear: snapshot.gear,
        blow: snapshot.last_blow.map(|blow| blow.tick),
    }
}
