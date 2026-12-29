//! Puddles on a wet road.

use math::{clamp, Vec3};
use tb_types::{Light, Snapshot, Weather};

/// Water that stands on the road, where the simulation has it too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puddle {
    /// Its middle, in the world.
    pub middle: Vec3,
    /// How far along the road its middle is and how far to the left, and half its length and width, all in m.
    pub on_road: [f64; 4],
    /// In its middle in mm, above 0.
    pub depth: f64,
}

/// Those nearest to the eye, for `Light`. A road has one every few hundred metres, so whichever is left out is too far away to be seen.
pub(super) fn nearest(puddles: &[Puddle], eye: Vec3) -> ([[f32; 4]; Light::PUDDLES], [f32; Light::PUDDLES]) {
    let mut near: Vec<(f64, &Puddle)> = puddles.iter().map(|puddle| ((puddle.middle - eye).length(), puddle)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut places, mut depths) = ([[0.0; 4]; Light::PUDDLES], [0.0; Light::PUDDLES]);
    for (((_, pool), place), depth) in near.iter().zip(&mut places).zip(&mut depths) {
        *place = pool.on_road.map(|part| part as f32);
        *depth = pool.depth as f32;
    }
    (places, depths)
}

/// The depth of the water below the middle of a car, in mm. `puddles` are those of this weather.
pub fn water_under(weather: Weather, puddles: &[Puddle], car: &Snapshot) -> f64 {
    let Some(place) = car.place.filter(|_| weather.is_wet()) else { return weather.water() };
    let mut deepest: f64 = 0.0;
    for puddle in puddles {
        let [distance, offset, long, wide] = puddle.on_road;
        let (along, aside) = ((place.distance - distance) / long, (place.offset - offset) / wide);
        let left = clamp(1.0 - along * along - aside * aside, 0.0, 1.0);
        deepest = deepest.max(puddle.depth * left * left);
    }
    weather.water() + deepest
}
