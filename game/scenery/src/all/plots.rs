//! What has a place on the ground for itself: landmarks, the cathedral and houses. No two of them cut into each other, and
//! no tree grows through one.

use super::scene::Scene;
use super::{country, harbour, town};
use math::{Vec3, vec3};
use track::parts::Parts;

/// A rectangle on the ground.
#[derive(Clone, Copy)]
pub(super) struct Plot {
    pub middle: Vec3,
    /// Half of its sides, level and at right angles to each other.
    pub sides: [Vec3; 2],
}

impl Plot {
    /// How far two of them go into each other in m, and below 0 how far apart they are at least.
    pub fn overlap(&self, other: &Plot) -> f64 {
        let way = other.middle - self.middle;
        let mut least = f64::INFINITY;
        for side in self.sides.iter().chain(&other.sides) {
            let axis = side.normalized_or(vec3(1.0, 0.0, 0.0));
            let mut reach = -flat(way, axis).abs();
            for half in self.sides.iter().chain(&other.sides) {
                reach += flat(*half, axis).abs();
            }
            least = least.min(reach);
        }
        least
    }

    /// With this much more around it.
    fn holds(&self, x: f64, y: f64, more: f64) -> bool {
        let (place, half) = self.place(x, y);
        place[0].abs() < half[0] + more && place[1].abs() < half[1] + more
    }

    /// Where a place is from its middle along both sides, and half of how long these are.
    pub fn place(&self, x: f64, y: f64) -> ([f64; 2], [f64; 2]) {
        let way = vec3(x - self.middle.x, y - self.middle.y, 0.0);
        (self.sides.map(|side| flat(way, side.normalized_or(vec3(1.0, 0.0, 0.0)))), self.sides.map(|side| flat(side, side).sqrt()))
    }

    /// Its middle, its corners and the middles of its sides.
    pub fn spots(&self) -> impl Iterator<Item = Vec3> {
        let Plot { middle, sides: [along, across] } = *self;
        (0..9).map(move |i| middle + along * ((i % 3) as f64 - 1.0) + across * ((i / 3) as f64 - 1.0))
    }

    /// How far a place is from it, and 0 on it.
    pub fn away(&self, x: f64, y: f64) -> f64 {
        let (place, half) = self.place(x, y);
        (place[0].abs() - half[0]).max(0.0).hypot((place[1].abs() - half[1]).max(0.0))
    }
}

/// Without their heights.
fn flat(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y
}

/// The landmarks on land and the chapels, which were there before the houses.
pub(super) fn landmarks(track: &Parts, scene: &Scene) -> Vec<Plot> {
    let mut plots = harbour::plots(track, scene);
    plots.extend(country::chapel_plots(track, scene));
    plots
}

/// Those with something on them that no tree goes through, and the lawns.
pub(super) fn all(track: &Parts, scene: &Scene) -> [Vec<Plot>; 2] {
    let mut plots = landmarks(track, scene);
    let lots = town::lots(track, scene);
    plots.extend(lots.iter().filter(|lot| !lot.is_garden()).map(|lot| lot.plot));
    [plots, lots.iter().filter(|lot| lot.is_garden()).map(|lot| lot.plot).collect()]
}

pub(super) fn is_free(plots: &[Plot], x: f64, y: f64, more: f64) -> bool {
    !plots.iter().any(|plot| plot.holds(x, y, more))
}
