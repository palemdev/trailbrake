//! What is neither the engine nor the tyres: the wind, the rain, the gears, shifts, and blows.

use super::scene::Scene;
use super::tools::{part, wave, Chance, Filter, Lag, Ramp, CHUNK};
use math::{clamp, smooth_step};
use std::f64::consts::PI;

/// Of the ring gear on the driven axle, which meshes with the pinion.
const TEETH: f64 = 41.0;
/// Of the gear at the gearbox's entrance, which turns with the engine. One hears it only if its teeth are straight.
const FIRST_TEETH: f64 = 19.0;
/// How loud straight teeth are: those of the driven axle, and those at the entrance.
const STRAIGHT: (f64, f64) = (0.034, 0.018);
/// How loud steady rain is, and how many drops one hears by themselves on the car in a second while it stands.
const RAIN: f64 = 0.042;
const DROPS: f64 = 70.0;

pub struct Around {
    rate: f64,
    wind: Filter,
    whistle: Filter,
    wind_gain: Ramp,
    gust: Lag,
    whine: f64,
    whine_pace: Ramp,
    whine_gain: Ramp,
    /// The same of the gear at the gearbox's entrance.
    first: f64,
    first_pace: Ramp,
    first_gain: Ramp,
    /// Rain on the road all around, and the drops on the car, of which so many fall per sample.
    rain: Filter,
    rain_gain: Ramp,
    drops: f64,
    drop: f64,
    drop_fading: f64,
    drop_filter: Filter,
    is_racing: bool,
    clack: Hit,
    blow: Hit,
    crunch: Filter,
    /// Pieces that still fall and scrape after a blow.
    debris: f64,
    piece: f64,
    piece_fading: f64,
}

/// Something is struck: a dull thud of three tones, and a crack.
struct Hit {
    /// Of the thud and of the crack, both fading.
    thud: f64,
    crack: f64,
    thud_fading: f64,
    crack_fading: f64,
    /// How much of the hit has begun, since even a blow takes a millisecond.
    onset: f64,
    onset_share: f64,
    turns: [f64; 3],
    pace: [f64; 3],
}

impl Hit {
    fn new(tones: [f64; 3], thud: f64, crack: f64, rate: f64) -> Hit {
        Hit {
            thud: 0.0,
            crack: 0.0,
            thud_fading: (-1.0 / (thud * rate)).exp(),
            crack_fading: (-1.0 / (crack * rate)).exp(),
            onset: 0.0,
            onset_share: 1.0 - (-1.0 / (0.0008 * rate)).exp(),
            turns: [0.0; 3],
            pace: [tones[0] / rate, tones[1] / rate, tones[2] / rate],
        }
    }

    fn strike(&mut self, thud: f64, crack: f64) {
        self.thud = self.thud.max(thud);
        self.crack = self.crack.max(crack);
        self.onset = 0.0;
    }

    /// The thud and the strength of the crack.
    fn next(&mut self) -> (f64, f64) {
        if self.thud + self.crack < 1e-6 {
            self.thud = 0.0;
            self.crack = 0.0;
            return (0.0, 0.0);
        }
        self.onset += (1.0 - self.onset) * self.onset_share;
        self.thud *= self.thud_fading;
        self.crack *= self.crack_fading;
        let mut sum = 0.0;
        for i in 0..3 {
            // The pitch falls as the metal gives.
            self.turns[i] = part(self.turns[i] + self.pace[i] * (1.0 + 0.5 * self.thud.min(1.0)));
            sum += wave(self.turns[i]) * [0.6, 0.4, 0.25][i];
        }
        (self.onset * self.thud * sum, self.onset * self.crack)
    }
}

impl Around {
    pub fn new(is_racing: bool, rate: f64) -> Around {
        Around {
            rate,
            wind: Filter::new(400.0, 0.5, rate),
            whistle: Filter::new(1400.0, 0.7, rate),
            wind_gain: Ramp::default(),
            gust: Lag::new(0.6, rate / CHUNK as f64),
            whine: 0.0,
            whine_pace: Ramp::default(),
            whine_gain: Ramp::default(),
            first: 0.0,
            first_pace: Ramp::default(),
            first_gain: Ramp::default(),
            rain: Filter::new(4200.0, 0.35, rate),
            rain_gain: Ramp::default(),
            drops: 0.0,
            drop: 0.0,
            drop_fading: (-1.0 / (0.0011 * rate)).exp(),
            drop_filter: Filter::new(1500.0, 1.1, rate),
            is_racing,
            clack: Hit::new([92.0, 151.0, 263.0], 0.030, 0.006, rate),
            blow: Hit::new([58.0, 97.0, 171.0], 0.16, 0.09, rate),
            crunch: Filter::new(950.0, 0.6, rate),
            debris: 0.0,
            piece: 0.0,
            piece_fading: (-1.0 / (0.005 * rate)).exp(),
        }
    }

    pub fn control(&mut self, scene: &Scene, chance: &mut Chance) {
        let rush = clamp(scene.speed / 70.0, 0.0, 1.5);
        // About one deviation, by the lag's share of the noise's power.
        let gust = clamp(1.0 + 3.5 * self.gust.next(chance.bell()), 0.5, 1.6);
        self.wind_gain.aim(0.16 * rush * rush * gust);
        self.wind.tune(260.0 + 380.0 * rush, 0.5, self.rate);
        self.whistle.tune(900.0 + 900.0 * rush, 0.7, self.rate);

        // The car drives into the drops, so more of them hit it, up to the speed at which the wind covers them.
        self.rain_gain.aim(RAIN * scene.rain * (1.0 + 0.4 * rush));
        self.drops = DROPS * scene.rain * (1.0 + 2.0 * rush) / self.rate;

        let mesh = TEETH * scene.wheel_spin / (2.0 * PI);
        self.whine_pace.aim(clamp(mesh, 0.0, 0.1 * self.rate) / self.rate);
        // It would tire the ear at speed, where the wind covers it.
        let heard = smooth_step(150.0, 500.0, mesh) * (1.0 - 0.8 * smooth_step(900.0, 1800.0, mesh));
        self.whine_gain.aim(0.0045 * heard * (0.3 + 0.7 * scene.gas));
        if self.is_racing {
            // Straight teeth strike all at once, forwards under load and backwards while the engine brakes.
            let turning = FIRST_TEETH * scene.engine_speed / (2.0 * PI);
            self.first_pace.aim(clamp(turning, 0.0, 0.1 * self.rate) / self.rate);
            let load = 0.45 + 0.55 * scene.gas;
            self.whine_gain.aim(STRAIGHT.0 * smooth_step(80.0, 500.0, mesh) * load);
            self.first_gain.aim(STRAIGHT.1 * smooth_step(80.0, 500.0, mesh) * load);
        }
        self.debris *= 1.0 - super::tools::share_in(CHUNK as f64 / self.rate, 0.35);
    }

    /// The next gear went in.
    pub fn shift(&mut self) {
        self.clack.strike(0.07, 0.05);
    }

    /// The car hit a wall at this speed in m/s.
    pub fn hit(&mut self, speed: f64) {
        let hard = clamp(speed / 20.0, 0.0, 1.0).powf(0.7);
        self.blow.strike(0.85 * hard, 0.75 * hard * hard);
        self.debris = self.debris.max(hard * hard);
    }

    pub fn next(&mut self, chance: &mut Chance) -> f64 {
        let white = chance.noise();
        let gain = self.wind_gain.next();
        let wind = gain * (self.wind.next(white).band + 0.22 * self.whistle.next(white).band);
        self.whine = part(self.whine + self.whine_pace.next());
        let mut whine = self.whine_gain.next() * (wave(self.whine) + 0.3 * wave(2.0 * self.whine));
        if self.is_racing {
            self.first = part(self.first + self.first_pace.next());
            whine += self.first_gain.next() * (wave(self.first) + 0.25 * wave(2.0 * self.first));
        }

        let (thud, crack) = self.clack.next();
        let mut hits = thud + 0.6 * crack * white;
        let (thud, crack) = self.blow.next();
        if self.debris > 1e-3 && chance.share() < 90.0 * self.debris / self.rate {
            self.piece += self.debris * chance.share();
        }
        self.piece *= self.piece_fading;
        hits += thud + 1.6 * self.crunch.next(white * (crack + 0.35 * self.piece)).band;
        let mut rain = self.rain_gain.next() * self.rain.next(white).band;
        if self.drops > 0.0 {
            if chance.share() < self.drops {
                self.drop += 0.2 + 0.8 * chance.share() * chance.share();
            }
            rain += 0.16 * self.drop_filter.next(self.drop * white).band;
            self.drop *= self.drop_fading;
        }
        wind + rain + whine + hits
    }
}
