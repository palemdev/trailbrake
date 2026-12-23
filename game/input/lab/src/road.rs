//! Roads to test on. The real tracks have more to them, and `sim/track` tests those.

use math::{clamp, vec3, Vec3, UP};
use tb_types::{Ground, Road, Segment, Surface, SurfaceKind};

/// What grass, gravel and a painted kerb do to a tyre, as in the dry. These are the track's own numbers.
pub const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.4, rolling_resistance: 0.06 };
pub const GRAVEL: Surface = Surface { kind: SurfaceKind::Gravel, grip: 0.6, rolling_resistance: 0.23 };
pub const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0 };

/// How wide the slope is that leads up to the strip, in m.
const SLOPE: f64 = 0.15;
const BEGINS: f64 = 50.0;

/// Level ground, with something else on the left of a line along x.
#[derive(Clone, Copy)]
pub struct TestRoad {
    pub surface: Surface,
    /// Where the strip on the left begins in m, how high it is, and what it is made of.
    pub strip: Option<(f64, f64, Surface)>,
    /// How steeply it goes up along x, as a rise by a way. It gets there over `BEGINS` metres from 0 on.
    pub climb: f64,
}

impl TestRoad {
    pub const FLAT: TestRoad = TestRoad { surface: Surface::ASPHALT, strip: None, climb: 0.0 };

    pub fn of(surface: Surface) -> TestRoad {
        TestRoad { surface, strip: None, climb: 0.0 }
    }

    pub fn uphill(climb: f64) -> TestRoad {
        TestRoad { climb, ..TestRoad::FLAT }
    }

    /// Asphalt with a strip that begins at `edge`.
    pub fn beside(edge: f64, height: f64, surface: Surface) -> TestRoad {
        TestRoad { surface: Surface::ASPHALT, strip: Some((edge, height, surface)), climb: 0.0 }
    }
}

impl Road for TestRoad {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let along = point.x.max(0.0);
        let begun = along.min(BEGINS);
        let rise = self.climb * (0.5 * begun * begun / BEGINS + (along - begun));
        let tilt = vec3(-self.climb * begun / BEGINS, 0.0, 1.0).normalized_or(UP);
        let level = Ground { point: vec3(point.x, point.y, rise), normal: tilt, surface: self.surface };
        let Some((edge, height, surface)) = self.strip else { return level };
        // A point that isn't a number stays one, so that the simulation notices it.
        if !(point.y > edge) {
            return level;
        }
        let share = clamp((point.y - edge) / SLOPE, 0.0, 1.0);
        let normal = if share < 1.0 { vec3(0.0, -height / SLOPE, 1.0).normalized_or(UP) } else { UP };
        Ground { point: vec3(point.x, point.y, share * height), normal, surface }
    }
}
