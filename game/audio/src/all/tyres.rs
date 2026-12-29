//! What the tyres do on the ground: they hum, scrub, sing and squeal, rattle over the ribs of kerbs, and rush through
//! grass and gravel. On a wet road they hiss, and hardly squeal.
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
/// So many ribs in a second blur into nothing but a push, and from so many on each one is a blow.
const RATTLING: (f64, f64) = (1.0, 13.0);
/// A kerb without ribs is cast in blocks this long in m, and ticks softly from one to the next.
const CAST: f64 = 1.2;
const TICK: f64 = 0.14;
/// Concrete is louder than asphalt.
const CONCRETE: f64 = 1.4;
/// The strongest bumps make the hum of the asphalt this much louder, and add some of the rumble of soft ground.
const ROUGHER: f64 = 0.8;
const BUMPING: f64 = 0.16;
/// How loud the water hisses that all four throw up at speed, and how loud a pool rushes against the car's floor.
const HISS: f64 = 0.13;
const SPLASH: f64 = 0.20;

struct Singer {
    turns: f64,
    pace: Ramp,
    gain: Ramp,
    /// How much of a locked wheel's harshness there is.
    rough: Ramp,
    /// The tread's grip is never even, so the pitch and the strength waver.
    waver: Lag,
    flutter: Lag,
    rib: Beat,
    joint: Beat,
}

/// Blows that follow each other.
struct Beat {
    /// Since the last one, from 0 to 1.
    share: f64,
    pace: Ramp,
    gain: Ramp,
}

impl Beat {
    fn new(share: f64) -> Beat {
        Beat { share, pace: Ramp::default(), gain: Ramp::default() }
    }

    /// `rate` is per sample.
    fn aim(&mut self, rate: f64, gain: f64) {
        self.pace.aim(rate);
        self.gain.aim(gain);
    }

    /// A blow takes `width` of the way to the next one.
    fn next(&mut self, width: f64) -> f64 {
        let pace = self.pace.next();
        let gain = self.gain.next();
        if self.gain.is_silent() {
            return 0.0;
        }
        self.share = part(self.share + pace);
        let x = self.share / width;
        if x >= 1.0 {
            return 0.0;
        }
        let hill = 4.0 * x * (1.0 - x);
        gain * hill * hill
    }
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
    hiss: Bed,
    splash: Bed,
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
            rib: Beat::new(0.31 * i as f64),
            joint: Beat::new(0.31 * i as f64),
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
            hiss: Bed::new(3200.0, 0.4, rate),
            splash: Bed::new(420.0, 0.5, rate),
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

        // Rubber on a film of water sticks less, so it lets go more softly. Nothing of this is there in the dry.
        let film = 1.0 - (-scene.water / 0.15).exp();
        let thrown = together(tyres, |t| (t.asphalt + t.kerb) * t.load.min(1.5).sqrt());
        self.hiss.gain.aim(HISS * (1.0 - (-scene.water / 0.35).exp()) * rolling * rolling.sqrt() * thrown);
        self.splash.gain.aim(SPLASH * smooth_step(0.6, 2.4, scene.water) * rolling * thrown);

        self.scrub.gain.aim(0.14 * (1.0 - 0.5 * film) * together(tyres, scrubbing));
        let sliding = together(tyres, |t| t.slip_speed.min(30.0) * t.load * (t.asphalt + t.kerb));
        self.scrub.filter.tune(480.0 + 10.0 * sliding.min(50.0), 0.9, self.rate);
        self.harsh.gain.aim(0.085 * (1.0 - 0.4 * film) * together(tyres, |t| t.lock * (t.asphalt + 0.5 * t.kerb) * t.load.sqrt()));
        self.road.gain.aim(0.050 * rolling * together(tyres, |t| (t.asphalt * (1.0 + ROUGHER * t.bumps) + CONCRETE * t.kerb) * t.load.sqrt()));
        self.grass.gain.aim(0.06 * (rolling + 0.02 * speed.min(5.0)) * together(tyres, |t| t.grass * t.load.sqrt()));
        self.gravel.gain.aim(0.10 * (rolling + 0.03 * speed.min(5.0)) * together(tyres, |t| t.gravel * t.load.sqrt()));
        self.rumble.gain.aim(0.42 * rolling.sqrt() * smooth_step(0.0, 3.0, speed) * together(tyres, |t| (0.8 * t.grass + t.gravel + BUMPING * t.asphalt * t.bumps) * t.load.sqrt()));
        // Up to 250 stones per second and wheel hit the body.
        self.stones = 250.0 * rolling * together(tyres, |t| t.gravel * t.load.min(1.0)) / self.rate;

        for i in 0..4 {
            let tyre = &tyres[i];
            let singer = &mut self.singers[i];
            // It gets lower the further it slides, and more so when it locks.
            let far = clamp(tyre.grip_used - 1.0, 0.0, 2.0);
            let pitch = VOICES[i] * (1.06 - 0.07 * far - 0.18 * tyre.lock) * (1.0 + 0.06 * singer.waver.next(chance.bell()));
            singer.pace.aim(pitch / self.rate);
            singer.gain.aim(SONG * (1.0 - 0.85 * film) * singing(tyre) * (1.0 - 0.45 * tyre.lock));
            singer.rough.aim(0.4 + 0.6 * tyre.lock);
            let faster = 0.6 + 0.4 * rolling;
            let rattling = smooth_step(RATTLING.0, RATTLING.1, tyre.rib_rate);
            singer.rib.aim(tyre.rib_rate / self.rate, tyre.ribs * tyre.load * rattling * faster);
            let smooth = (tyre.kerb - tyre.ribs).max(0.0);
            singer.joint.aim(speed / CAST / self.rate, TICK * smooth * tyre.load.min(1.5) * smooth_step(0.5, 6.0, speed) * faster);
        }
    }

    pub fn next(&mut self, chance: &mut Chance) -> f64 {
        let white = chance.noise();
        let other = chance.noise();
        let mut song = 0.0;
        let mut blows = 0.0;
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
            // Both blows take 15 cm.
            blows += (singer.rib.next(0.33) + singer.joint.next(0.125)) * (1.0 + 0.5 * white);
        }
        if chance.share() < self.stones {
            self.stone += 0.3 + 0.7 * chance.share();
        }
        let hit = self.stone * other;
        self.stone *= self.stone_fading;
        let kerb = 0.26 * self.kerb_low.next(blows).band + 0.55 * self.kerb_high.next(blows).band;
        self.tone.next(song).low
            + kerb
            + self.scrub.next(white)
            + self.harsh.next(other)
            + self.road.next(white)
            + self.grass.next(other)
            + self.gravel.next(white)
            + self.rumble.next(other)
            + self.hiss.next(white)
            + self.splash.next(other)
            + 0.12 * self.stone_filter.next(hit).band
    }
}
