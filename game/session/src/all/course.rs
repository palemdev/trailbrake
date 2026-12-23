//! A road with what a session needs besides the ground: where a car begins, whether there are laps, and the way back
//! onto the road.

use math::{clamp, Vec3, FORWARD, ZERO};
use tb_types::{Plane, Road, TrackInfo, TrackPoint};
use track::Track;

/// The middle of a car that is put back is at least this far from the asphalt's edge in m, or in the middle of a road
/// that is too narrow for it.
const MARGIN: f64 = 1.5;

/// Where to put a car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// On the ground, in the world.
    pub point: Vec3,
    /// The way the car faces, as seen from above. It needn't have length 1.
    pub facing: Vec3,
}

pub trait Course: Road {
    fn start(&self) -> Stand;

    /// For the clock, or `None` on a road without laps.
    fn laps(&self) -> Option<&TrackInfo>;

    /// On the asphalt nearest to a place, facing along the track. `None` on a road without a centreline.
    fn beside(&self, place: &TrackPoint) -> Option<Stand>;
}

impl Course for Plane {
    fn start(&self) -> Stand {
        Stand { point: ZERO, facing: FORWARD }
    }

    fn laps(&self) -> Option<&TrackInfo> {
        None
    }

    fn beside(&self, _place: &TrackPoint) -> Option<Stand> {
        None
    }
}

impl Course for Track {
    fn start(&self) -> Stand {
        Stand { point: self.info().start, facing: self.info().start_facing }
    }

    fn laps(&self) -> Option<&TrackInfo> {
        Some(self.info())
    }

    fn beside(&self, place: &TrackPoint) -> Option<Stand> {
        let centre = self.centre(place.distance);
        let offset = kept_on(place.offset, centre.width_left, centre.width_right);
        Some(Stand { point: centre.position + centre.left * offset, facing: centre.forward })
    }
}

/// The offset nearest to `offset` that keeps a car on the asphalt.
pub(super) fn kept_on(offset: f64, left: f64, right: f64) -> f64 {
    let (least, most) = (MARGIN - right, left - MARGIN);
    if least < most { clamp(offset, least, most) } else { 0.5 * (left - right) }
}
