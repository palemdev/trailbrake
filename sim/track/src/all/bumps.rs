//! Small bumps of the asphalt, which wheels feel and the car's body doesn't.
//!
//! They are waves of 0.5 to 20 m in all directions, with random phases and the spectrum of ISO 8608: a wave's share grows
//! with the square of its length. A tyre's footprint evens out what is shorter. The shape is a tile that repeats every
//! 64 m of the map, kept as a quadratic B-spline, so its slopes have no steps. How strong they are changes along the lap.

use super::line::Cubic;

/// Nodes along each side of the tile, and how far apart they are in m.
const COUNT: usize = 256;
const STEP: f64 = 0.25;
/// Waves in the tile.
const WAVES: usize = 400;
const LONGEST: f64 = 20.0;
const SHORTEST: f64 = 0.5;
/// By ISO 8608, at 0.1 waves in a metre, in 1e-6 m^3: the middle of class A, a very good road. It is the strength 1.
const ROUGHNESS: f64 = 16.0;
/// Beside the asphalt's edge they fade over this width in m, so that nothing jumps at kerbs and grass.
pub const FADE: f64 = 0.5;

#[derive(Clone, Debug)]
pub struct Bumps {
    nodes: Vec<f64>,
    /// The share of the height, for each segment of the centreline.
    pub strength: Vec<Cubic>,
}

/// The height at a place, and its slopes along the world's axes.
#[derive(Clone, Copy, Debug)]
pub struct Bump {
    pub height: f64,
    pub slope_x: f64,
    pub slope_y: f64,
}

impl Bumps {
    /// Each `pattern` has bumps of its own. 0 would have none.
    pub fn new(pattern: u64, strength: Vec<Cubic>) -> Bumps {
        let size = COUNT as f64 * STEP;
        let turn = std::f64::consts::TAU / COUNT as f64;
        let mut cosines = Vec::with_capacity(COUNT);
        for i in 0..COUNT {
            cosines.push(elementary::cos(i as f64 * turn));
        }
        let mut nodes = vec![0.0; COUNT * COUNT];
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(pattern);
        let mut chance = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        // Lengths lie evenly by their logarithm, each a little shorter than the one before.
        let ratio = root(LONGEST / SHORTEST, WAVES);
        let spread = ratio - 1.0;
        let mut length = LONGEST;
        for _ in 0..WAVES {
            let (sin, cos) = elementary::sin_cos(chance() * std::f64::consts::TAU);
            // Whole waves in the tile, so that it repeats without a seam.
            let (a, b) = ((cos * size / length).round(), (sin * size / length).round());
            let phase = (chance() * COUNT as f64) as i64;
            // A slice through waves in all directions then has G n^-2 with G = ROUGHNESS * 0.1^2.
            let variance = 0.5 * std::f64::consts::PI * ROUGHNESS * 1e-8 * length * spread;
            // The spline evens out short waves a little, and this makes up for it.
            let kept = |k: f64| 0.75 + 0.25 * elementary::cos(k * turn);
            let high = (2.0 * variance).sqrt() / (kept(a) * kept(b));
            for j in 0..COUNT {
                for i in 0..COUNT {
                    let at = (a as i64 * i as i64 + b as i64 * j as i64 + phase).rem_euclid(COUNT as i64) as usize;
                    nodes[j * COUNT + i] += high * cosines[at];
                }
            }
            length /= ratio;
        }
        Bumps { nodes, strength }
    }

    /// At a place of the map, in full strength.
    #[inline]
    pub fn at(&self, x: f64, y: f64) -> Bump {
        let (column, along) = split(x);
        let (row, across) = split(y);
        let (u, u_slope) = weights(along);
        let (v, v_slope) = weights(across);
        let (mut height, mut slope_x, mut slope_y) = (0.0, 0.0, 0.0);
        for j in 0..3 {
            let start = ((row + j) % COUNT) * COUNT;
            let (mut value, mut slope) = (0.0, 0.0);
            for i in 0..3 {
                let node = self.nodes[start + (column + i) % COUNT];
                value += u[i] * node;
                slope += u_slope[i] * node;
            }
            height += v[j] * value;
            slope_x += v[j] * slope;
            slope_y += v_slope[j] * value;
        }
        Bump { height, slope_x: slope_x / STEP, slope_y: slope_y / STEP }
    }
}

fn split(x: f64) -> (usize, f64) {
    let place = x / STEP;
    let whole = place.floor();
    let part = whole / COUNT as f64;
    (((part - part.floor()) * COUNT as f64).round() as usize % COUNT, place - whole)
}

/// Of the three nodes around a place, and how they change along it.
fn weights(t: f64) -> ([f64; 3], [f64; 3]) {
    ([0.5 * (1.0 - t) * (1.0 - t), 0.5 + t * (1.0 - t), 0.5 * t * t], [t - 1.0, 1.0 - 2.0 * t, t])
}

/// The number above 1 that gives `x` when multiplied `count` times.
fn root(x: f64, count: usize) -> f64 {
    let (mut low, mut high) = (1.0, 2.0);
    for _ in 0..60 {
        let middle: f64 = 0.5 * (low + high);
        let mut power = 1.0;
        for _ in 0..count {
            power *= middle;
            if power > x {
                break;
            }
        }
        if power < x { low = middle } else { high = middle }
    }
    0.5 * (low + high)
}
