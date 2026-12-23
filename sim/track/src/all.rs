//! A closed track: read from a file, driven on, and drawn. STUB: signatures are fixed.

use math::Vec3;
use tb_text::TextError;
use tb_types::{Barrier, Ground, Road, Segment, Shape, TrackInfo, TrackPoint};

/// A valid track, with what the lookups need.
#[derive(Clone, Debug)]
pub struct Track {
    info: TrackInfo,
}

/// The centreline at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Centre {
    pub position: Vec3,
    /// Of length 1, the way that one drives.
    pub forward: Vec3,
    /// Of length 1, along the surface.
    pub left: Vec3,
    /// In 1/m as seen from above, positive in a left turn.
    pub curvature: f64,
    /// From the centreline to the edges of the asphalt in m.
    pub width_left: f64,
    pub width_right: f64,
}

/// A part of the picture, small enough for `f32` and for leaving it out when nobody sees it.
#[derive(Clone, Debug)]
pub struct Piece {
    /// In the world. The shape's points are relative to it.
    pub origin: Vec3,
    /// No point of the shape is further from the origin than this, in m.
    pub radius: f64,
    pub shape: Shape,
}

/// Takes any text without panicking.
pub fn parse_track(_text: &str) -> Result<Track, TextError> {
    Err(TextError { line: 0, message: String::from("tracks can't be read yet") })
}

impl Track {
    pub fn info(&self) -> &TrackInfo {
        &self.info
    }

    /// `distance` may be any number, since the track is closed.
    pub fn centre(&self, _distance: f64) -> Centre {
        let ahead = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
        let left = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
        Centre { position: math::ZERO, forward: ahead, left, curvature: 0.0, width_left: 6.0, width_right: 6.0 }
    }

    /// Everything that stands still: asphalt with its lines, kerbs, grass, gravel, walls and what is beside the track.
    pub fn pieces(&self) -> Vec<Piece> {
        Vec::new()
    }
}

impl Road for Track {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        tb_types::Plane::FLAT.ground(point, near)
    }

    fn barrier(&self, _point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        None
    }

    fn place(&self, _point: Vec3, _near: &mut Segment) -> Option<TrackPoint> {
        None
    }
}
