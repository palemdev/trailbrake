//! The light of the lamps beside a track, as one image from above. So all of them together cost a look into it.

use super::scene::Scene;
use super::{harbour, signs};
use track::parts::Parts;

/// Something that lights the ground below it.
pub(super) struct Lamp {
    /// Of the middle of its light, in the world.
    pub x: f64,
    pub y: f64,
    /// Above the ground, in m.
    pub height: f64,
    /// Of an old lamp of a street.
    pub power: f64,
}

/// The image that `Images::Pools` is for.
#[derive(Clone, Debug)]
pub struct Pools {
    /// Its least x and y in the world, and its width in m.
    pub corner: [f64; 2],
    pub width: f64,
    /// Of the light, where the image is white.
    pub colour: [f64; 3],
    /// In pixels.
    pub side: u32,
    /// For the backend, with the smaller sizes, which are black.
    pub bytes: Vec<u8>,
}

const SIDE: usize = 2048;
/// A lamp lights the ground up to so many times its height away.
const REACH: f64 = 5.0;
/// Straight below a street's lamp, a little more than a quarter of white.
const BRIGHT: f64 = 5.0;
const WARM: [f64; 3] = [1.0, 0.72, 0.42];
const WHITE: [f64; 3] = [1.0, 0.97, 0.90];

/// `None` if there are no lamps.
pub(super) fn pools(track: &Parts, scene: &Scene) -> Option<Pools> {
    let streets = harbour::lights(track, scene);
    let masts = signs::lights(track, scene);
    let colour = if streets.len() > masts.len() { WARM } else { WHITE };
    let mut lamps = streets;
    lamps.extend(masts);
    lit(&lamps, colour)
}

fn lit(lamps: &[Lamp], colour: [f64; 3]) -> Option<Pools> {
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for lamp in lamps {
        let reach = REACH * lamp.height;
        for (i, at) in [lamp.x, lamp.y].into_iter().enumerate() {
            low[i] = low[i].min(at - reach);
            high[i] = high[i].max(at + reach);
        }
    }
    let width = (high[0] - low[0]).max(high[1] - low[1]);
    if !(width > 0.0 && width.is_finite()) {
        return None;
    }
    let pixel = width / SIDE as f64;
    let mut light = vec![0.0f32; SIDE * SIDE];
    for lamp in lamps {
        let reach = REACH * lamp.height;
        let place = |at: f64, low: f64| (((at - low) / pixel).max(0.0) as usize).min(SIDE - 1);
        let (left, right) = (place(lamp.x - reach, low[0]), place(lamp.x + reach, low[0]));
        for row in place(lamp.y - reach, low[1])..=place(lamp.y + reach, low[1]) {
            let y = low[1] + (row as f64 + 0.5) * pixel - lamp.y;
            for column in left..=right {
                let x = low[0] + (column as f64 + 0.5) * pixel - lamp.x;
                let level = x * x + y * y;
                let away = level + lamp.height * lamp.height;
                let end = (1.0 - level / (reach * reach)).max(0.0);
                light[row * SIDE + column] += (BRIGHT * lamp.power * lamp.height / (away * away.sqrt()) * end) as f32;
            }
        }
    }
    // The root has finer steps in the dark.
    let mut bytes: Vec<u8> = light.iter().map(|part| (part.min(1.0).sqrt() * 255.0 + 0.5) as u8).collect();
    let mut smaller = SIDE / 2;
    while smaller > 0 {
        let blocks = smaller.div_ceil(4);
        bytes.resize(bytes.len() + 16 * blocks * blocks, 0);
        smaller /= 2;
    }
    Some(Pools { corner: low, width, colour, side: SIDE as u32, bytes })
}

#[cfg(test)]
pub(super) fn of_lamps(lamps: &[Lamp]) -> Option<Pools> {
    lit(lamps, WHITE)
}
