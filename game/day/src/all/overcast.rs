//! The light under clouds that cover the whole sky.

use math::blend;
use tb_types::Weather;

use super::light::Day;

/// What a cover of clouds makes of the light. The brightnesses are for the afternoon. Clouds take nearly all colour from the
/// light, and an eye gets used to the dark below them, so that a wet day is only a little darker than a dry one.
struct Cover {
    horizon: [f32; 3],
    middle: [f32; 3],
    zenith: [f32; 3],
    from_above: [f32; 3],
    from_below: [f32; 3],
    trees: [f32; 3],
    /// Of the brighter places in the clouds.
    wisps: [f32; 3],
    haze_density: f32,
    veil: f32,
    wetness: f32,
}

/// The rain has just stopped: a high and uneven cover, and a clear view.
const DAMP: Cover = Cover {
    horizon: [0.60, 0.63, 0.65],
    middle: [0.46, 0.50, 0.55],
    zenith: [0.36, 0.40, 0.45],
    from_above: [0.56, 0.60, 0.65],
    from_below: [0.110, 0.115, 0.095],
    trees: [0.045, 0.062, 0.042],
    wisps: [0.34, 0.33, 0.31],
    haze_density: 1.0 / 2200.0,
    veil: 0.35,
    wetness: 0.6,
};

const RAIN: Cover = Cover {
    horizon: [0.46, 0.485, 0.505],
    middle: [0.39, 0.415, 0.445],
    zenith: [0.31, 0.335, 0.365],
    from_above: [0.45, 0.48, 0.515],
    from_below: [0.090, 0.095, 0.082],
    trees: [0.050, 0.064, 0.050],
    wisps: [0.12, 0.12, 0.12],
    haze_density: 1.0 / 900.0,
    veil: 0.85,
    wetness: 1.0,
};

/// How much of the hour's own hue the clouds keep: a morning is a little blue below them.
const HUE: f64 = 0.25;

impl Day {
    /// `afternoon` is the dry one that the covers are for.
    pub(super) fn under(self, weather: Weather, afternoon: &Day) -> Day {
        let cover = match weather {
            Weather::Dry => return self,
            Weather::Damp => DAMP,
            Weather::Rain => RAIN,
        };
        // As bright as the hour is against the afternoon, by its whole sky.
        let share = |part: usize| self.from_above[part] as f64 / afternoon.from_above[part] as f64;
        let even = (share(0) + share(1) + share(2)) / 3.0;
        let by = [blend(even, share(0), HUE), blend(even, share(1), HUE), blend(even, share(2), HUE)];
        let lit = |[red, green, blue]: [f32; 3]| [red * by[0] as f32, green * by[1] as f32, blue * by[2] as f32];
        Day {
            sun: self.sun,
            sun_colour: [0.0; 3],
            horizon: lit(cover.horizon),
            middle: lit(cover.middle),
            zenith: lit(cover.zenith),
            glow: [0.0; 3],
            from_above: lit(cover.from_above),
            from_below: lit(cover.from_below),
            trees: lit(cover.trees),
            land: lit([1.0; 3]),
            clouds: lit(cover.wisps),
            haze_density: cover.haze_density,
            veil: cover.veil,
            wetness: cover.wetness,
            lamps: self.lamps,
            stars: 0.0,
            shine: self.shine,
        }
    }
}
