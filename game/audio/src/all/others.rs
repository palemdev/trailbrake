//! The engines of the other cars in a race, over the sound of one's own car.
//!
//! Only the loudest few have a voice, since an engine is much work. A voice that goes over to another car fades out and
//! in again, and it only does so for one that is clearly louder. Else it would go back and forth between two cars.

use super::engine::Engine;
use super::mix::{bent, ENGINE};
use super::scene::{Facts, Scene};
use super::tools::{self, eased, share_in, Chance, Filter, CHUNK};
use super::{moment, Moment, COMING, GOING, ROUNDING};
use math::{blend, clamp, clamp_finite, divide_or, Vec3};
use tb_types::{CarInfo, Snapshot};

/// So many cars are heard at once.
pub const VOICES: usize = 3;
/// An engine this near or nearer is as loud as it gets, in m, and further away it is as quiet as sound becomes.
const NEAR: f64 = 4.0;
/// How loud that is, where one's own engine has 1.
const LOUDEST: f64 = 0.8;
/// Nobody hears one that is further away, in m.
const FAR: f64 = 200.0;
/// The air dulls what comes from further away. In Hz next to the car, and the distance in m that halves it.
const BRIGHT: f64 = 7000.0;
const DULLING: f64 = 60.0;
/// A voice goes over to a car that is this many times as loud as its own.
const LOUDER: f64 = 1.4;
/// In m/s.
const SOUND: f64 = 343.0;
/// No car comes or goes faster than this, in m/s.
const FASTEST: f64 = 100.0;

/// Another car, from the same time as one's own.
#[derive(Clone, Copy)]
pub struct Other<'a> {
    /// It stays the same as long as the car is there.
    pub number: usize,
    pub snapshot: &'a Snapshot,
    /// How much of it there is, from 0 to 1.
    pub solid: f64,
}

/// What reaches one's own car of another one.
#[derive(Clone, Copy, Default)]
struct Way {
    loudness: f64,
    /// What is above is dulled, in Hz.
    edge: f64,
    /// By how much the engine sounds faster, since the cars come together.
    haste: f64,
}

pub struct Others {
    rate: f64,
    facts: Facts,
    volume: f64,
    voices: [Distant; VOICES],
}

impl Others {
    /// All of them have the same `car`. `rate` is as for `Voice`.
    pub fn new(car: &CarInfo, rate: u32) -> Others {
        let rate = rate.clamp(tools::LOWEST_RATE, tools::HIGHEST_RATE) as f64;
        let facts = Facts::new(car);
        let voice = |seed: u64| Distant::new(&facts, seed, rate);
        Others { rate, facts, volume: 1.0, voices: [voice(0x1F83_D9AB), voice(0x5BE0_CD19), voice(0x9B05_688C)] }
    }

    /// Of the engines, from 0 to 4. A number that isn't finite counts as 0.
    pub fn set_volume(&mut self, volume: f64) {
        self.volume = clamp_finite(volume, 0.0, 4.0);
    }

    /// Whether this car has a voice.
    #[cfg(test)]
    pub(super) fn has(&self, number: usize) -> bool {
        self.voices.iter().any(|voice| voice.wanted == Some(number) && voice.who.is_some_and(|(who, _)| who == number))
    }

    /// Whether anything would come from `play` without a car.
    pub fn is_silent(&self) -> bool {
        self.voices.iter().all(|voice| voice.who.is_none())
    }

    /// Adds the others to `samples`, in which one's own car already is. `own` is where one hears them from, and `None`
    /// fades to silence, for a pause. The block should be as long as the time since the last one, as for `Voice`.
    pub fn play(&mut self, own: Option<&Snapshot>, others: &[Other], samples: &mut [f32]) {
        if samples.is_empty() {
            return;
        }
        let others = if own.is_some() { others } else { &[] };
        self.choose(own, others);
        for voice in &mut self.voices {
            let mut heard = None;
            if let (Some(own), Some(number)) = (own, voice.wanted) {
                heard = others.iter().find(|other| other.number == number).map(|other| (other, way(own, other)));
            }
            voice.play(heard, &self.facts, self.volume, self.rate, samples);
        }
    }

    /// Which car each voice is for.
    fn choose(&mut self, own: Option<&Snapshot>, others: &[Other]) {
        let loudness = |number: usize| match (own, others.iter().find(|other| other.number == number)) {
            (Some(own), Some(other)) => way(own, other).loudness,
            _ => 0.0,
        };
        for voice in &mut self.voices {
            if voice.wanted.is_some_and(|number| loudness(number) <= 0.0) {
                voice.wanted = None;
            }
        }
        for _ in 0..VOICES {
            // The loudest one without a voice, and the voice that has the least to say.
            let mut loudest = (0.0, None);
            for other in others {
                let now = loudness(other.number);
                if now > loudest.0 && !self.voices.iter().any(|voice| voice.wanted == Some(other.number)) {
                    loudest = (now, Some(other.number));
                }
            }
            let mut quietest = (f64::INFINITY, 0);
            for (i, voice) in self.voices.iter().enumerate() {
                let now = voice.wanted.map_or(0.0, loudness);
                if now < quietest.0 {
                    quietest = (now, i);
                }
            }
            if loudest.1.is_none() || loudest.0 <= LOUDER * quietest.0 {
                break;
            }
            self.voices[quietest.1].wanted = loudest.1;
        }
    }
}

fn way(own: &Snapshot, other: &Other) -> Way {
    let nothing = Way { loudness: 0.0, edge: BRIGHT, haste: 1.0 };
    if other.snapshot.fault.is_some() {
        return nothing;
    }
    let apart = own.body.position - other.snapshot.body.position;
    let distance = clamp_finite(apart.length(), 0.0, 1e9);
    if !(distance < FAR && apart.length().is_finite()) {
        return nothing;
    }
    let toward = |velocity: Vec3| clamp_finite(divide_or(velocity.dot(apart), distance, 0.0), -FASTEST, FASTEST);
    // It ends at `FAR`, although one could still hear a little.
    let end = 1.0 - distance / FAR;
    Way {
        loudness: LOUDEST * clamp_finite(other.solid, 0.0, 1.0) * NEAR / distance.max(NEAR) * end.min(0.25) * 4.0,
        edge: BRIGHT / (1.0 + distance / DULLING),
        haste: (SOUND - toward(own.body.velocity)) / (SOUND - toward(other.snapshot.body.velocity)),
    }
}

/// An engine that is outside.
struct Distant {
    chance: Chance,
    engine: Engine,
    warmth: Filter,
    air: Filter,
    /// The car that it is for, which it may still have to fade out for.
    wanted: Option<usize>,
    /// The one that is heard.
    who: Option<(usize, Moment)>,
    /// As in `Voice`.
    from: (Scene, Way),
    to: (Scene, Way),
    share: f64,
    round: (Scene, Way),
    rounder: (Scene, Way),
    rounding: f64,
    presence: f64,
    left: usize,
}

impl Distant {
    fn new(facts: &Facts, seed: u64, rate: f64) -> Distant {
        let nothing = (Scene::default(), Way::default());
        Distant {
            chance: Chance::new(seed, rate),
            engine: Engine::new(facts, rate),
            warmth: Filter::new(220.0, 0.8, rate),
            air: Filter::new(BRIGHT, 0.6, rate),
            wanted: None,
            who: None,
            from: nothing,
            to: nothing,
            share: 1.0,
            round: nothing,
            rounder: nothing,
            rounding: share_in(CHUNK as f64 / rate, ROUNDING),
            presence: 0.0,
            left: 0,
        }
    }

    fn play(&mut self, heard: Option<(&Other, Way)>, facts: &Facts, volume: f64, rate: f64, samples: &mut [f32]) {
        let is_same = match (&self.who, &heard) {
            (Some((number, moment)), Some((other, _))) => {
                *number == other.number && moment.epoch == other.snapshot.epoch
            }
            _ => false,
        };
        let mut start = 0;
        if !is_same && self.who.is_some() {
            let going = 1.0 / (GOING * rate);
            // It goes on as it was.
            (self.from, self.share) = (self.to, 1.0);
            while start < samples.len() && self.presence > 0.0 {
                self.presence = (self.presence - going).max(0.0);
                add(&mut samples[start], volume * self.next(rate));
                start += 1;
            }
            if self.presence > 0.0 {
                return;
            }
            self.who = None;
        }
        let Some((other, way)) = heard else { return };
        if start == samples.len() {
            return;
        }
        let samples = &mut samples[start..];
        let mut scene = Scene::of(other.snapshot, facts);
        scene.engine_speed *= way.haste;
        self.to = (scene, way);
        if self.who.is_none() {
            (self.from, self.round, self.rounder) = (self.to, self.to, self.to);
        }
        self.who = Some((other.number, moment(other.snapshot)));
        self.share = 0.0;
        let pace = 1.0 / samples.len() as f64;
        let coming = 1.0 / (COMING * rate);
        for sample in samples {
            self.presence = (self.presence + coming).min(1.0);
            self.share = (self.share + pace).min(1.0);
            add(sample, volume * self.next(rate));
        }
        self.from = self.to;
    }

    fn next(&mut self, rate: f64) -> f64 {
        if self.left == 0 {
            self.left = CHUNK;
            let goal = toward(&self.from, &self.to, self.share);
            self.round = toward(&self.round, &goal, self.rounding);
            self.rounder = toward(&self.rounder, &self.round, self.rounding);
            let (is_stalled, is_shifting) = match &self.who {
                Some((_, moment)) => (moment.is_stalled, moment.is_shifting),
                None => (true, false),
            };
            self.engine.control(&self.rounder.0, is_stalled, is_shifting, &mut self.chance);
            self.air.tune(self.rounder.1.edge, 0.6, rate);
        }
        self.left -= 1;
        let engine = ENGINE * self.engine.next(&mut self.chance);
        // Outside there is no body around one, only a little more of the exhaust.
        let sound = engine + 0.5 * self.warmth.next(engine).band;
        self.air.next(sound).low * self.rounder.1.loudness * eased(self.presence)
    }
}

fn toward(from: &(Scene, Way), to: &(Scene, Way), share: f64) -> (Scene, Way) {
    let way = Way {
        loudness: blend(from.1.loudness, to.1.loudness, share),
        edge: blend(from.1.edge, to.1.edge, share),
        haste: 1.0,
    };
    (from.0.toward(&to.0, share), way)
}

/// Bends the sum like one car's sound if it is too loud, and changes nothing if there is nothing to add.
fn add(sample: &mut f32, more: f64) {
    let own = *sample as f64;
    *sample = clamp(own + (bent(own + more) - bent(own)), -1.0, 1.0) as f32;
}
