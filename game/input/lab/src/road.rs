//! Roads to test on. The real tracks have more to them, and `sim/track` tests those.

use math::{clamp, vec3, Vec3, FORWARD, UP, ZERO};
use std::sync::atomic::{AtomicU32, Ordering};
use tb_types::{Ground, Road, Segment, StickFeel, Surface, SurfaceKind, Under, Weather};

/// The weather of all drives, as its place in `Weather::ALL`.
pub static WEATHER: AtomicU32 = AtomicU32::new(0);

/// How the player has set the stick for all drives, as its place in `STICKS`.
pub static STICK: AtomicU32 = AtomicU32::new(0);

/// As usual, and the four corners of what one can choose in the settings.
pub const STICKS: [(&str, StickFeel); 5] = [
    ("usual", StickFeel::USUAL),
    ("fine-slow", StickFeel { linear: 0.2, speed: 0.5 }),
    ("fine-quick", StickFeel { linear: 0.2, speed: 1.5 }),
    ("direct-slow", StickFeel { linear: 0.7, speed: 0.5 }),
    ("direct-quick", StickFeel { linear: 0.7, speed: 1.5 }),
];

pub fn stick() -> StickFeel {
    STICKS[STICK.load(Ordering::Relaxed) as usize].1
}

pub fn is_usual_stick() -> bool {
    STICK.load(Ordering::Relaxed) == 0
}

pub fn weather() -> Weather {
    Weather::ALL[WEATHER.load(Ordering::Relaxed) as usize]
}

/// What the weather makes of the ground, as `sim/track` has it.
fn wet(dry: Surface) -> Surface {
    let of = |damp: f64, rain: f64| if weather() == Weather::Rain { rain } else { damp };
    match (weather(), dry.kind) {
        (Weather::Dry, _) | (_, SurfaceKind::Gravel) => dry,
        (_, SurfaceKind::Grass) => Surface { grip: dry.grip * of(0.70, 0.55), ..dry },
        (_, SurfaceKind::Kerb) => Surface { grip: dry.grip * of(0.90, 0.80), water: weather().water(), ..dry },
        (_, SurfaceKind::Asphalt | SurfaceKind::RunOff) => Surface { water: weather().water(), ..dry },
    }
}

/// What grass, gravel and a painted kerb do to a tyre, as in the dry. These are the track's own numbers.
pub const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.4, rolling_resistance: 0.06, water: 0.0 };
pub const GRAVEL: Surface = Surface { kind: SurfaceKind::Gravel, grip: 0.6, rolling_resistance: 0.23, water: 0.0 };
pub const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0, water: 0.0 };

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
    /// Of the strip in m. The car is told of them but doesn't feel them, which is enough for the motors.
    pub ribs: f64,
}

impl TestRoad {
    pub const FLAT: TestRoad = TestRoad { surface: Surface::ASPHALT, strip: None, climb: 0.0, ribs: 0.0 };

    pub fn of(surface: Surface) -> TestRoad {
        TestRoad { surface, strip: None, climb: 0.0, ribs: 0.0 }
    }

    pub fn uphill(climb: f64) -> TestRoad {
        TestRoad { climb, ..TestRoad::FLAT }
    }

    /// Asphalt with a strip that begins at `edge`.
    pub fn beside(edge: f64, height: f64, surface: Surface) -> TestRoad {
        TestRoad { surface: Surface::ASPHALT, strip: Some((edge, height, surface)), climb: 0.0, ribs: 0.0 }
    }
}

impl Road for TestRoad {
    fn weather(&self) -> Weather {
        weather()
    }

    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let along = point.x.max(0.0);
        let begun = along.min(BEGINS);
        let rise = self.climb * (0.5 * begun * begun / BEGINS + (along - begun));
        let tilt = vec3(-self.climb * begun / BEGINS, 0.0, 1.0).normalized_or(UP);
        let level = Ground::even(vec3(point.x, point.y, rise), tilt, wet(self.surface));
        let Some((edge, height, surface)) = self.strip else { return level };
        // A point that isn't a number stays one, so that the simulation notices it.
        if !(point.y > edge) {
            return level;
        }
        let share = clamp((point.y - edge) / SLOPE, 0.0, 1.0);
        let normal = if share < 1.0 { vec3(0.0, -height / SLOPE, 1.0).normalized_or(UP) } else { UP };
        Ground::even(vec3(point.x, point.y, share * height), normal, wet(surface))
    }

    fn under(&self, point: Vec3, near: &mut Segment) -> Under {
        let surface = self.ground(point, near).surface;
        let has_ribs = self.ribs > 0.0 && self.strip.is_some_and(|(edge, _, _)| point.y > edge);
        let (rib_height, ribs) = if has_ribs { (self.ribs, FORWARD * (1.0 / 0.45)) } else { (0.0, ZERO) };
        Under { surface, rib_height, ribs, bumps: 0.0 }
    }
}
