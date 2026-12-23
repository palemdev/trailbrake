//! What the tyres do on the ground: they hum, scrub, sing and squeal, rattle over kerbs, and rush through grass and
//! gravel.
//!
//! A tyre begins to scrub at half of its grip and to sing at four fifths. It is loudest beyond the limit. The front
//! tyres have a higher voice than the rear ones, so that one hears which end slides.

use super::scene::{Scene, Tyre};
use super::tools::{part, wave, Chance, Filter, Lag, Ramp, CHUNK};
use math::{clamp, smooth_step};

/// Of the singing of a wheel in Hz, when it slides a little. Tyres squeal between 500 and 1500 Hz, and the low end of that
/// is the easiest to bear for a whole drive.
const VOICES: [f64; 4] = [640.0, 650.0, 510.0, 518.0];
/// How loud they sing. In a hard drive some tyre slides for a fifth of the time, so this stays below an engine that
/// pulls, and the scrub, which is a softer noise, tells the rest.
const SONG: f64 = 0.034;
/// Between the ridges of a kerb in m.
const RIDGES: f64 = 0.45;

struct Singer {
    turns: f64,
    pace: Ramp,
    gain: Ramp,
    /// How much of a locked wheel's harshness there is.
    rough: Ramp,
    /// The tread's grip is never even, so the pitch and the strength waver.
    waver: Lag,
    flutter: Lag,
    ridge: f64,
    ridge_pace: Ramp,
    ridge_gain: Ramp,
}

pub struct Tyres {
    rate: f64,
    singers: [Singer; 4],
    scrub: Bed,
    harsh: Bed,
    road: Bed,
    grass: Bed,
    gravel: Bed,
    rumble: Bed,
    /// Of stones per sample.
    stones: f64,
    stone: f64,
    stone_fading: f64,
    stone_filter: Filter,
    kerb_low: Filter,
    kerb_high: Filter,
    tone: Filter,
}

/// Noise through a filter, with a gain.
struct Bed {
    filter: Filter,
    gain: Ramp,
}

impl Bed {
    fn new(frequency: f64, sharpness: f64, rate: f64) -> Bed {
        Bed { filter: Filter::new(frequency, sharpness, rate), gain: Ramp::default() }
    }

    fn next(&mut self, white: f64) -> f64 {
        self.gain.next() * self.filter.next(white).band
    }
}

/// Noises of several wheels add up by their power.
fn together(tyres: &[Tyre; 4], part: impl Fn(&Tyre) -> f64) -> f64 {
    let mut sum = 0.0;
    for tyre in tyres {
        let x = part(tyre);
        sum += x * x;
    }
    sum.sqrt()
}

/// From 0 to 1.3, most of it beyond the limit, so that a fast corner is quiet and a slide isn't.
fn scrubbing(tyre: &Tyre) -> f64 {
    let hard = tyre.asphalt + 0.7 * tyre.kerb;
    let near = 0.55 * smooth_step(0.4, 1.0, tyre.grip_used);
    let beyond = 0.75 * smooth_step(0.95, 1.7, tyre.grip_used);
    hard * tyre.load.sqrt() * smooth_step(0.2, 2.5, tyre.slip_speed) * (near + beyond)
}

/// From 0 to about 1: a soft tone from four fifths of the grip on, and all of it at half as much again as there is.
fn singing(tyre: &Tyre) -> f64 {
    let near = 0.12 * smooth_step(0.8, 0.97, tyre.grip_used);
    let beyond = 0.88 * smooth_step(0.92, 1.7, tyre.grip_used);
    let hard = tyre.asphalt + 0.4 * tyre.kerb;
    hard * (near + beyond) * smooth_step(0.6, 2.5, tyre.slip_speed) * clamp(tyre.load, 0.0, 1.8).sqrt()
}

impl Tyres {
    pub fn new(rate: f64) -> Tyres {
        let singer = |i: usize| Singer {
            turns: 0.23 * i as f64,
            pace: Ramp::default(),
            gain: Ramp::default(),
            rough: Ramp::default(),
            waver: Lag::new(9.0, rate / CHUNK as f64),
            flutter: Lag::new(45.0, rate),
            ridge: 0.31 * i as f64,
            ridge_pace: Ramp::default(),
            ridge_gain: Ramp::default(),
        };
        Tyres {
            rate,
            singers: [singer(0), singer(1), singer(2), singer(3)],
            scrub: Bed::new(620.0, 0.9, rate),
            harsh: Bed::new(1150.0, 0.8, rate),
            road: Bed::new(260.0, 0.5, rate),
            grass: Bed::new(900.0, 0.4, rate),
            gravel: Bed::new(1500.0, 0.5, rate),
            rumble: Bed::new(85.0, 0.8, rate),
            stones: 0.0,
            stone: 0.0,
            stone_fading: (-1.0 / (0.0014 * rate)).exp(),
            stone_filter: Filter::new(2300.0, 1.5, rate),
            kerb_low: Filter::new(110.0, 1.2, rate),
            kerb_high: Filter::new(480.0, 1.0, rate),
            tone: Filter::new(1700.0, 0.7, rate),
        }
    }

    pub fn control(&mut self, scene: &Scene, chance: &mut Chance) {
        let tyres = &scene.tyres;
        let speed = scene.speed;
        let rolling = clamp(speed / 60.0, 0.0, 1.2);

        self.scrub.gain.aim(0.14 * together(tyres, scrubbing));
        let sliding = together(tyres, |t| t.slip_speed.min(30.0) * t.load * (t.asphalt + t.kerb));
        self.scrub.filter.tune(480.0 + 10.0 * sliding.min(50.0), 0.9, self.rate);
        self.harsh.gain.aim(0.085 * together(tyres, |t| t.lock * (t.asphalt + 0.5 * t.kerb) * t.load.sqrt()));
        self.road.gain.aim(0.050 * rolling * together(tyres, |t| (t.asphalt + t.kerb) * t.load.sqrt()));
        self.grass.gain.aim(0.06 * (rolling + 0.02 * speed.min(5.0)) * together(tyres, |t| t.grass * t.load.sqrt()));
        self.gravel.gain.aim(0.10 * (rolling + 0.03 * speed.min(5.0)) * together(tyres, |t| t.gravel * t.load.sqrt()));
        self.rumble.gain.aim(0.42 * rolling.sqrt() * smooth_step(0.0, 3.0, speed) * together(tyres, |t| (0.8 * t.grass + t.gravel) * t.load.sqrt()));
        // Up to 250 stones per second and wheel hit the body.
        self.stones = 250.0 * rolling * together(tyres, |t| t.gravel * t.load.min(1.0)) / self.rate;

        for i in 0..4 {
            let tyre = &tyres[i];
            let singer = &mut self.singers[i];
            // It gets lower the further it slides, and more so when it locks.
            let far = clamp(tyre.grip_used - 1.0, 0.0, 2.0);
            let pitch = VOICES[i] * (1.06 - 0.07 * far - 0.18 * tyre.lock) * (1.0 + 0.06 * singer.waver.next(chance.bell()));
            singer.pace.aim(pitch / self.rate);
            singer.gain.aim(SONG * singing(tyre) * (1.0 - 0.45 * tyre.lock));
            singer.rough.aim(0.4 + 0.6 * tyre.lock);
            singer.ridge_pace.aim(speed / RIDGES / self.rate);
            singer.ridge_gain.aim(tyre.kerb * tyre.load.min(1.5) * smooth_step(0.5, 6.0, speed) * (0.6 + 0.4 * rolling));
        }
    }

    pub fn next(&mut self, chance: &mut Chance) -> f64 {
        let white = chance.noise();
        let other = chance.noise();
        let mut song = 0.0;
        let mut ridges = 0.0;
        for singer in &mut self.singers {
            singer.turns = part(singer.turns + singer.pace.next());
            let gain = singer.gain.next();
            let rough = singer.rough.next();
            if !singer.gain.is_silent() {
                let flutter = singer.flutter.next(other * 14.0);
                let turns = singer.turns;
                // The rubber sticks and lets go, which gives it overtones. Many of them make it screech.
                let tone = wave(turns) + 0.28 * wave(2.0 * turns + 0.1) + 0.09 * wave(3.0 * turns + 0.2);
                song += gain * tone * (1.0 + clamp(flutter * rough, -0.9, 1.5));
            }
            let pace = singer.ridge_pace.next();
            let ridge_gain = singer.ridge_gain.next();
            if !singer.ridge_gain.is_silent() {
                singer.ridge = part(singer.ridge + pace);
                // A blow that takes a third of the way to the next ridge.
                let x = 3.0 * singer.ridge;
                if x < 1.0 {
                    let hill = 4.0 * x * (1.0 - x);
                    ridges += ridge_gain * hill * hill * (1.0 + 0.5 * white);
                }
            }
        }
        if chance.share() < self.stones {
            self.stone += 0.3 + 0.7 * chance.share();
        }
        let hit = self.stone * other;
        self.stone *= self.stone_fading;
        let kerb = 0.26 * self.kerb_low.next(ridges).band + 0.55 * self.kerb_high.next(ridges).band;
        self.tone.next(song).low
            + kerb
            + self.scrub.next(white)
            + self.harsh.next(other)
            + self.road.next(white)
            + self.grass.next(other)
            + self.gravel.next(white)
            + self.rumble.next(other)
            + 0.12 * self.stone_filter.next(hit).band
    }
}
