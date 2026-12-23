//! Roads that only tests need.

use math::{UP, Vec3, vec3};
use tb_types::{Ground, Road, Segment, Surface};

/// Level ground that is higher by `height` from `at` on along x, all at once.
#[derive(Clone, Copy)]
pub struct Kerb {
    pub at: f64,
    pub height: f64,
}

impl Road for Kerb {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let height = if point.x >= self.at { self.height } else { 0.0 };
        Ground { point: vec3(point.x, point.y, height), normal: UP, surface: Surface::ASPHALT }
    }
}
