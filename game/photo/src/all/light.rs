//! The light that goes with the photographed sky.

use tb_types::{Light, Quality, Weather};

/// `tools/photo/sky.py` prints these when it makes the sky: they are in proportion to it.
const SUN: [f32; 3] = [3.265, 3.291, 2.995];
const FROM_ABOVE: [f32; 3] = [0.686, 0.791, 1.146];
const FROM_BELOW: [f32; 3] = [0.318, 0.361, 0.183];
/// What the hills and forests at the horizon are times. They are painted for the tones of the other qualities.
const LAND: [f32; 3] = [0.95, 0.95, 0.90];
/// Of the target pictures: a third of the light from 3400 m away gets through.
const HAZE: f32 = 1.0 / 3400.0;

/// The photograph was taken on a dry afternoon. At any other hour the sky is the one that the game paints.
pub fn has_light(quality: Quality, hour: f64, afternoon: f64, weather: Weather) -> bool {
    quality == Quality::Photo && (hour - afternoon).abs() < 0.01 && !weather.is_wet()
}

/// How much of the road each of the eight sheets of its wear shows, in m, on a track of this length. They follow each other round
/// the lap a whole number of times, so that nobody sees where it begins. On the first track that is eleven times, and exactly `USUAL`:
/// its pictures stay as they were released.
pub fn wear(length: f64) -> f64 {
    const SHEETS: f64 = 8.0;
    const USUAL: f64 = 49.728;
    let found = length / (SHEETS * (length / (SHEETS * USUAL)).round().max(1.0));
    // That moves the road's wear by less than 3 cm where the lap begins.
    if (found - USUAL).abs() < 3e-4 { USUAL } else { found }
}

/// The same light with the photograph's sun and sky.
pub fn light(light: Light) -> Light {
    Light { sun_colour: SUN, from_above: FROM_ABOVE, from_below: FROM_BELOW, land: LAND, haze_density: HAZE, photo: 1.0, ..light }
}
