//! What a car drives on.

use math::{Vec3, UP, ZERO};

use super::Weather;

/// How the simulation finds the ground and the walls. `track` answers for a real one, and `Plane` in tests.
///
/// The simulation calls this for each wheel in every tick, so it is generic over the road and never uses `dyn`. Equal
/// arguments have to give equal answers, for any point. `near` is where the caller found the road last. It is plain
/// data in the simulation's state, and an implementation searches around it first and then writes back what it found.
pub trait Road {
    /// The ground under a point, which is a wheel's centre. There is always some, also far beside the track.
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground;

    /// What a wheel rolls on, for those who hear and feel it. It costs a lookup like `ground`.
    fn under(&self, point: Vec3, near: &mut Segment) -> Under {
        Under { surface: self.ground(point, near).surface, rib_height: 0.0, ribs: ZERO, bumps: 0.0 }
    }

    /// The same for the whole road and the whole drive.
    fn weather(&self) -> Weather {
        Weather::Dry
    }

    /// The wall that a point is behind or in front of, or `None` if there is none within a few metres.
    fn barrier(&self, _point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        None
    }

    /// Where along the track a point is, or `None` if the road has no centreline.
    fn place(&self, _point: Vec3, _near: &mut Segment) -> Option<TrackPoint> {
        None
    }
}

/// A piece of the road, which numbers its pieces itself. It says which of two stretches a wheel is on where they run
/// close together or cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment(pub u32);

impl Segment {
    /// Before the first lookup, and after a jump. It asks for a search of the whole road.
    pub const UNKNOWN: Segment = Segment(u32::MAX);
}

/// The ground near a point, as a plane. Each wheel stands on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    /// Any point of the plane, in the world.
    pub point: Vec3,
    /// Of length 1, out of the ground. Its z is above 0.
    pub normal: Vec3,
    /// The same without the ribs of a kerb, for what is larger than they are, such as the car's body. Of length 1.
    pub base: Vec3,
    pub surface: Surface,
}

impl Ground {
    /// Without ribs.
    pub fn even(point: Vec3, normal: Vec3, surface: Surface) -> Ground {
        Ground { point, normal, base: normal, surface }
    }
}

/// What is under a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    pub surface: Surface,
    /// Of the ribs just here in m, from valley to top. 0 without any.
    pub rib_height: f64,
    /// The way across the ribs, level and as long as there are ribs in a metre. `ZERO` without any.
    pub ribs: Vec3,
    /// How strong the bumps of the asphalt are just here, from 0 for a smooth road to 1.
    pub bumps: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub kind: SurfaceKind,
    /// Multiplies the tyre's friction. 1 is dry asphalt, and it is above 0.
    pub grip: f64,
    /// Rolling resistance by load, on top of the tyre's own. 0 is a hard surface, and it is never negative.
    pub rolling_resistance: f64,
    /// The depth of the water on it in mm. 0 is a dry surface, and it is never negative.
    pub water: f64,
}

impl Surface {
    /// In the dry.
    pub const ASPHALT: Surface = Surface { kind: SurfaceKind::Asphalt, grip: 1.0, rolling_resistance: 0.0, water: 0.0 };
    pub const RUN_OFF: Surface = Surface { kind: SurfaceKind::RunOff, grip: 1.0, rolling_resistance: 0.0, water: 0.0 };
}

/// For the sound, the picture and the rules of the track. The physics goes by the numbers in `Surface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Asphalt,
    Kerb,
    Grass,
    Gravel,
    /// Asphalt beside the track. It drives like the track's, but a car that has all its wheels there has left it.
    RunOff,
}

/// The nearest point of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrier {
    /// On the wall's face, in the world.
    pub point: Vec3,
    /// Of length 1, out of the wall and towards the road.
    pub normal: Vec3,
    /// How far the point that was asked for is behind the face in m. It is below 0 in front of it.
    pub depth: f64,
}

/// A place in track coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackPoint {
    /// Along the centreline in m, from the start line in the direction of driving: 0 up to `TrackInfo::length`.
    pub distance: f64,
    /// From the centreline in m, positive to the left.
    pub offset: f64,
}

/// An endless plane through the origin, of one surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// It doesn't need to have length 1. Without a direction, the plane is level.
    pub normal: Vec3,
    pub surface: Surface,
}

impl Plane {
    /// Level and dry.
    pub const FLAT: Plane = Plane { normal: UP, surface: Surface::ASPHALT };
}

impl Road for Plane {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        // A normal that isn't finite has to reach the simulation, which stops with a fault.
        let normal = if self.normal.is_finite() { self.normal.normalized_or(UP) } else { self.normal };
        Ground::even(point - normal * point.dot(normal), normal, self.surface)
    }
}
