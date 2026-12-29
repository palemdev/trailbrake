//! The light by how high the sun stands.
//!
//! The brightness that a camera or an eye would adapt to is in the numbers already, so nothing has to adapt.

use math::{clamp, Vec3};

use super::sun::sun_at;

/// For each metre: two thirds of the light are lost over 4 km.
const HAZE_DENSITY: f32 = 1.0 / 4000.0;

/// All colours are linear, and as in `tb_types::Light` unless they say otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    /// The direction to the sun.
    pub sun: Vec3,
    /// Of a white surface that faces the sun. Black once the sun is behind the trees at the horizon.
    pub sun_colour: [f32; 3],
    pub horizon: [f32; 3],
    pub middle: [f32; 3],
    pub zenith: [f32; 3],
    pub glow: [f32; 3],
    pub from_above: [f32; 3],
    pub from_below: [f32; 3],
    pub trees: [f32; 3],
    /// What hills and forests at the horizon are times, since they are painted for the afternoon.
    pub land: [f32; 3],
    /// The sun's light on clouds, which still have it when the ground doesn't.
    pub clouds: [f32; 3],
    /// As in `tb_types::Light`.
    pub haze_density: f32,
    pub veil: f32,
    pub wetness: f32,
    /// How bright headlamps and the lamps beside a track look, of what they do in the darkest night. An eye that has adapted
    /// to more light sees less of them.
    pub lamps: f32,
    /// From 0 to 1.
    pub stars: f32,
    /// How much of their light lanterns, gauges and tail lamps have, from 0 to 1. They are off by day.
    pub shine: f32,
}

impl Day {
    pub fn has_sun(&self) -> bool {
        self.sun_colour[1] > 0.0
    }
}

/// The colours of `Day`, in its order, and then `lamps`, `stars` and `shine`.
type Colours = [[f64; 3]; 11];

/// The light while the sun is so many degrees high.
struct Key {
    height: f64,
    colours: Colours,
}

const KEYS: [Key; 8] = [
    // Quite dark. What is left is far more than in reality, so that hills and trees stand out against the sky.
    Key {
        height: -18.0,
        colours: [
            [0.0, 0.0, 0.0],
            [0.026, 0.032, 0.052],
            [0.013, 0.019, 0.038],
            [0.006, 0.010, 0.024],
            [0.0, 0.0, 0.0],
            [0.027, 0.034, 0.056],
            [0.010, 0.012, 0.015],
            [0.003, 0.005, 0.006],
            [0.045, 0.050, 0.068],
            [0.030, 0.034, 0.046],
            [1.0, 1.0, 1.0],
        ],
    },
    Key {
        height: -9.0,
        colours: [
            [0.0, 0.0, 0.0],
            [0.062, 0.058, 0.080],
            [0.020, 0.031, 0.066],
            [0.008, 0.014, 0.038],
            [0.045, 0.018, 0.010],
            [0.032, 0.040, 0.066],
            [0.011, 0.012, 0.014],
            [0.003, 0.004, 0.004],
            [0.075, 0.075, 0.100],
            [0.030, 0.026, 0.036],
            [0.53, 0.35, 1.0],
        ],
    },
    Key {
        height: -3.0,
        colours: [
            [0.0, 0.0, 0.0],
            [0.300, 0.215, 0.185],
            [0.085, 0.115, 0.200],
            [0.028, 0.048, 0.115],
            [0.30, 0.11, 0.03],
            [0.085, 0.101, 0.142],
            [0.032, 0.031, 0.030],
            [0.008, 0.012, 0.011],
            [0.32, 0.26, 0.24],
            [0.30, 0.14, 0.10],
            [0.11, 0.0, 1.0],
        ],
    },
    // As if the sun were behind a forest. So no shadow gets endlessly long.
    Key {
        height: 1.5,
        colours: [
            [0.0, 0.0, 0.0],
            [0.50, 0.36, 0.27],
            [0.15, 0.20, 0.33],
            [0.045, 0.085, 0.21],
            [0.75, 0.30, 0.08],
            [0.115, 0.135, 0.185],
            [0.045, 0.043, 0.038],
            [0.015, 0.022, 0.016],
            [0.62, 0.50, 0.42],
            [0.75, 0.36, 0.20],
            [0.02, 0.0, 0.7],
        ],
    },
    Key {
        height: 6.0,
        colours: [
            [0.80, 0.44, 0.19],
            [0.60, 0.49, 0.38],
            [0.20, 0.30, 0.48],
            [0.058, 0.120, 0.31],
            [0.80, 0.38, 0.11],
            [0.155, 0.185, 0.245],
            [0.065, 0.062, 0.050],
            [0.022, 0.035, 0.022],
            [0.90, 0.72, 0.60],
            [0.95, 0.60, 0.34],
            [0.0, 0.0, 0.0],
        ],
    },
    Key {
        height: 15.0,
        colours: [
            [1.18, 0.88, 0.55],
            [0.60, 0.62, 0.62],
            [0.215, 0.37, 0.62],
            [0.066, 0.155, 0.40],
            [0.62, 0.38, 0.15],
            [0.200, 0.250, 0.330],
            [0.085, 0.088, 0.065],
            [0.027, 0.046, 0.027],
            [1.0, 0.90, 0.80],
            [1.18, 0.88, 0.55],
            [0.0, 0.0, 0.0],
        ],
    },
    // `AFTERNOON`. A white surface that lies flat then gets about 1 from the sun and the sky together, and what it gets from
    // above is the mean of the sky, a little less blue.
    Key {
        height: 39.52119636,
        colours: [
            [1.34, 1.22, 1.02],
            [0.56, 0.69, 0.82],
            [0.215, 0.42, 0.74],
            [0.070, 0.18, 0.47],
            [0.42, 0.30, 0.14],
            [0.235, 0.305, 0.41],
            [0.095, 0.105, 0.075],
            [0.030, 0.055, 0.030],
            [1.0, 1.0, 1.0],
            [1.34, 1.22, 1.02],
            [0.0, 0.0, 0.0],
        ],
    },
    Key {
        height: 60.0,
        colours: [
            [1.38, 1.29, 1.12],
            [0.55, 0.70, 0.84],
            [0.215, 0.43, 0.77],
            [0.070, 0.185, 0.49],
            [0.36, 0.28, 0.15],
            [0.240, 0.315, 0.43],
            [0.100, 0.112, 0.080],
            [0.030, 0.056, 0.031],
            [1.0, 1.0, 1.0],
            [1.38, 1.29, 1.12],
            [0.0, 0.0, 0.0],
        ],
    },
];

/// Between two brightnesses, evenly for an eye: by the same factor for each step. Next to black, by the same difference.
fn between(from: f64, to: f64, share: f64) -> f64 {
    if from > 0.0 && to > 0.0 { from * (share * (to / from).ln()).exp() } else { from + (to - from) * share }
}

/// The light at this hour in the dry, from 0 to 24. While the sun is lower than the first of `KEYS`, all but its direction is as there.
pub fn at(hour: f64) -> Day {
    let sun = sun_at(hour);
    let height = clamp(sun.z, -1.0, 1.0).asin().to_degrees();
    let mut colours = KEYS[0].colours;
    for pair in KEYS.windows(2) {
        let [low, high] = pair else { continue };
        if height > low.height {
            let share = clamp((height - low.height) / (high.height - low.height), 0.0, 1.0);
            for i in 0..colours.len() {
                for part in 0..3 {
                    colours[i][part] = between(low.colours[i][part], high.colours[i][part], share);
                }
            }
        }
    }
    let [sun_colour, horizon, middle, zenith, glow, from_above, from_below, trees, land, clouds, [lamps, stars, shine]] =
        colours.map(|colour| colour.map(|part| part as f32));
    Day {
        sun, sun_colour, horizon, middle, zenith, glow, from_above, from_below, trees, land, clouds, lamps, stars, shine,
        haze_density: HAZE_DENSITY, veil: 0.0, wetness: 0.0,
    }
}
