//! What a track is made of, for whoever draws it: the same functions that wheels stand on, and what is only looked at.
//! Nothing else should need these. The rest of the world asks a `Track`.

pub use super::land::Land;
pub use super::line::{Cubic, Frame, Line, SIGNS, side_of};
pub use super::range::Range;
pub use super::ribs::Ribs;
pub use super::surface::{Ground, KERB_RAMP, Kerb, Strip, wave};
pub use super::walls::{Wall, Walls};
pub use super::water::{Pool, Wetness};

/// A grandstand.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub range: Range,
    pub side: usize,
    /// From the centreline to its front.
    pub offset: f64,
    pub depth: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Forest {
    pub range: Range,
    pub side: usize,
    pub offset: f64,
    pub depth: f64,
    /// In trees per m^2.
    pub density: f64,
}

/// `Track::parts` gives them.
#[derive(Clone, Copy, Debug)]
pub struct Parts<'a> {
    /// As `Track::pole`.
    pub pole: usize,
    pub lay: &'a Ground,
    pub walls: &'a Walls,
    pub wetness: &'a Wetness,
    pub stands: &'a [Stand],
    pub forests: &'a [Forest],
}
