//! From the sum of all sounds to samples: the car's body around the driver, loudness, and the limiter.

use super::tools::Filter;
use math::clamp;

/// The limiter turns the sound down so that it stays about here, and bends what is still above.
const CEILING: f64 = 0.72;
const BENT: f64 = 0.8;
const ATTACK: f64 = 0.0008;
const RELEASE: f64 = 0.18;
/// Brings the engine at full load to about 18 dB below the loudest sound there can be.
pub const ENGINE: f64 = 0.21;

pub struct Mix {
    rumble: Filter,
    warmth: Filter,
    edge: Filter,
    dull: Filter,
    peak: f64,
    attack: f64,
    release: f64,
}

impl Mix {
    pub fn new(rate: f64) -> Mix {
        Mix {
            rumble: Filter::new(28.0, 0.7, rate),
            warmth: Filter::new(290.0, 0.9, rate),
            edge: Filter::new(560.0, 0.6, rate),
            dull: Filter::new(5200.0, 0.6, rate),
            peak: 0.0,
            attack: 1.0 - (-1.0 / (ATTACK * rate)).exp(),
            release: 1.0 - (-1.0 / (RELEASE * rate)).exp(),
        }
    }

    /// What reaches a driver of the engine's sound through the body.
    pub fn body(&mut self, engine: f64) -> f64 {
        let engine = ENGINE * engine;
        let warm = engine + 1.0 * self.warmth.next(engine).band;
        warm + 0.3 * self.edge.next(warm).band
    }

    /// Never beyond -1 to 1.
    pub fn out(&mut self, sum: f64) -> f64 {
        let x = self.dull.next(self.rumble.next(sum).high).low;
        let size = x.abs();
        let share = if size > self.peak { self.attack } else { self.release };
        self.peak += (size - self.peak) * share;
        let turned = if self.peak > CEILING { x * (CEILING / self.peak) } else { x };
        bent(turned)
    }
}

/// The same up to `BENT`, and then ever less, up to 1.
pub fn bent(x: f64) -> f64 {
    let over = x.abs() - BENT;
    if over <= 0.0 {
        return x;
    }
    let room = 1.0 - BENT;
    let y = BENT + room * over / (over + room);
    clamp(if x < 0.0 { -y } else { y }, -1.0, 1.0)
}
