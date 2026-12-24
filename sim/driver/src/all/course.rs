//! The track as the planner sees it: its centreline at even distances.

use math::{Vec3, FORWARD, LEFT, ZERO};

/// The centreline at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// Along the centreline in m.
    pub distance: f64,
    pub position: Vec3,
    /// Of length 1, the way that one drives and along the surface to the left.
    pub forward: Vec3,
    pub left: Vec3,
    /// From the centreline to the edges of the asphalt in m.
    pub width_left: f64,
    pub width_right: f64,
}

/// Once round a closed track.
#[derive(Clone, Debug)]
pub struct Course {
    pub length: f64,
    /// At even distances from the start line on. There are `STRIDE` of them or a multiple of it.
    pub stations: Vec<Station>,
}

/// The line is found with every so many stations first, and then with ever more of them.
pub(super) const STRIDE: usize = 64;
/// About how far two stations are apart in m.
const SPACING: f64 = 3.5;
/// A longer track than this gets no more stations.
const MOST_STRIDES: f64 = 200.0;

impl Course {
    /// `station` gives the centreline at a distance from the start line.
    pub fn new(length: f64, station: impl Fn(f64) -> Station) -> Course {
        let length = if length.is_finite() { length.max(1.0) } else { 1.0 };
        let strides = math::clamp((length / (SPACING * STRIDE as f64)).round(), 1.0, MOST_STRIDES) as usize;
        let count = strides * STRIDE;
        let mut stations = Vec::with_capacity(count);
        for i in 0..count {
            stations.push(sound(station(length * i as f64 / count as f64)));
        }
        Course { length, stations }
    }
}

/// So that no number from the track can spoil the plan.
fn sound(station: Station) -> Station {
    let position = if station.position.is_finite() { station.position } else { ZERO };
    Station {
        distance: math::clamp_finite(station.distance, 0.0, 1e7),
        position,
        forward: station.forward.normalized_or(FORWARD),
        left: station.left.normalized_or(LEFT),
        width_left: math::clamp_finite(station.width_left, 0.0, 100.0),
        width_right: math::clamp_finite(station.width_right, 0.0, 100.0),
    }
}
