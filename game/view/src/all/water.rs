//! Pools on a wet road.

use math::Vec3;
use tb_types::Light;

/// Water that stands on the road, where the simulation has it too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    /// Its middle, in the world.
    pub middle: Vec3,
    /// How far along the road its middle is and how far to the left, and half its length and width, all in m.
    pub on_road: [f64; 4],
    /// In its middle in mm, above 0.
    pub depth: f64,
}

/// Those nearest to the eye, for `Light`. A road has one every few hundred metres, so whichever is left out is too far away to be seen.
pub(super) fn nearest(pools: &[Pool], eye: Vec3) -> ([[f32; 4]; Light::POOLS], [f32; Light::POOLS]) {
    let mut near: Vec<(f64, &Pool)> = pools.iter().map(|pool| ((pool.middle - eye).length(), pool)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut places, mut depths) = ([[0.0; 4]; Light::POOLS], [0.0; Light::POOLS]);
    for (((_, pool), place), depth) in near.iter().zip(&mut places).zip(&mut depths) {
        *place = pool.on_road.map(|part| part as f32);
        *depth = pool.depth as f32;
    }
    (places, depths)
}
