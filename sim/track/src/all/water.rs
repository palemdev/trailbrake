//! Where water stands, and what a wet track's kerbs and grass are like.

use super::range::{Range, Touching};
use tb_types::{Surface, SurfaceKind, Weather};

/// Where the road holds more water than elsewhere, such as in a dip or where its banking changes sides. It is an ellipse
/// that is deepest in its middle and runs out evenly towards its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    /// All of its length.
    pub range: Range,
    /// Of its middle from the centreline in m, along the surface.
    pub offset: f64,
    /// Across the road in m.
    pub width: f64,
    /// In its middle in mm, on top of the water that is everywhere, when it rains.
    pub depth: f64,
}

/// The share of a pool that is left once the rain has stopped.
const LEFT_OF_POOLS: f64 = 0.4;
/// The share of their dry grip that kerbs and grass have in the damp and in the rain, besides what water does to a tyre on
/// asphalt. Estimates: paint closes the pores that let a tyre bite through the water, and wet grass gives about 0.2 g.
const KERB: (f64, f64) = (0.90, 0.80);
const GRASS: (f64, f64) = (0.70, 0.55);

#[derive(Clone, Debug)]
pub struct Wetness {
    pub weather: Weather,
    pub pools: Vec<Pool>,
    pools_at: Touching,
}

impl Pool {
    /// The share of its depth at a place, from 0 to 1. `past` is how far that is past the pool's start in m.
    fn share(&self, past: f64, offset: f64) -> f64 {
        let along = 2.0 * past / self.range.reach - 1.0;
        let aside = 2.0 * (offset - self.offset) / self.width;
        let left = (1.0 - along * along - aside * aside).max(0.0);
        left * left
    }
}

impl Wetness {
    pub fn new(pools: Vec<Pool>, count: usize, step: f64) -> Wetness {
        let ranges: Vec<Range> = pools.iter().map(|pool| pool.range).collect();
        Wetness { weather: Weather::Dry, pools_at: Touching::new(&ranges, 0.0, count, step), pools }
    }

    /// `dry` as it is in this weather, in a segment at this distance. `whole` is the track's length.
    #[inline]
    pub fn on(&self, dry: Surface, segment: usize, distance: f64, offset: f64, whole: f64) -> Surface {
        let of = |(damp, rain): (f64, f64)| if self.weather == Weather::Rain { rain } else { damp };
        match (self.weather, dry.kind) {
            // Water runs off through the stones.
            (Weather::Dry, _) | (_, SurfaceKind::Gravel) => dry,
            // It lies between the blades, so no tyre floats on it.
            (_, SurfaceKind::Grass) => Surface { grip: dry.grip * of(GRASS), ..dry },
            (_, SurfaceKind::Kerb) => {
                Surface { grip: dry.grip * of(KERB), water: self.depth(segment, distance, offset, whole), ..dry }
            }
            (_, SurfaceKind::Asphalt | SurfaceKind::RunOff) => {
                Surface { water: self.depth(segment, distance, offset, whole), ..dry }
            }
        }
    }

    /// Of the water in mm on hard ground.
    pub fn depth(&self, segment: usize, distance: f64, offset: f64, whole: f64) -> f64 {
        let mut deepest: f64 = 0.0;
        for &number in self.pools_at.at(segment) {
            let pool = &self.pools[number as usize];
            let past = pool.range.past(distance, whole);
            if past <= pool.range.reach {
                deepest = deepest.max(pool.depth * pool.share(past, offset));
            }
        }
        self.weather.water() + left(self.weather) * deepest
    }

    /// Where water stands in this weather, with the depth that it has then.
    pub fn pools_in(&self, weather: Weather) -> Vec<Pool> {
        if !weather.is_wet() {
            return Vec::new();
        }
        self.pools.iter().map(|pool| Pool { depth: left(weather) * pool.depth, ..*pool }).collect()
    }
}

/// The share of a pool that there is in this weather.
fn left(weather: Weather) -> f64 {
    match weather {
        Weather::Dry => 0.0,
        Weather::Damp => LEFT_OF_POOLS,
        Weather::Rain => 1.0,
    }
}
