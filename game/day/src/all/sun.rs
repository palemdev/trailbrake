//! The sun's path.

use math::{clamp_finite, vec3, Vec3};

/// The hour that the tracks were painted for, and the usual one.
pub const AFTERNOON: f64 = 15.0;

/// Of the place, in rad.
const LATITUDE: f64 = 0.8377580409572781;
/// How far the sun is north of the equator on that day, in rad. With it, the sun is as high at `AFTERNOON` as the tracks
/// were painted for: 7 of 11.
const DECLINATION: f64 = 0.24021453088265077;
/// South, about the vertical from x and in rad, so that the sun is in the direction (-6, 6) at `AFTERNOON`.
const SOUTH: f64 = 3.454299890744198;

/// The direction to the sun at this hour, from 0 to 24. It has length 1, and is below the horizon at night. Any other hour
/// counts as the nearest of these.
pub fn sun_at(hour: f64) -> Vec3 {
    let turned = (clamp_finite(hour, 0.0, 24.0) - 12.0) * std::f64::consts::PI / 12.0;
    let up = LATITUDE.sin() * DECLINATION.sin() + LATITUDE.cos() * DECLINATION.cos() * turned.cos();
    let south = LATITUDE.sin() * DECLINATION.cos() * turned.cos() - LATITUDE.cos() * DECLINATION.sin();
    let west = DECLINATION.cos() * turned.sin();
    // From above, south to west is clockwise.
    let (sine, cosine) = (SOUTH.sin(), SOUTH.cos());
    vec3(south * cosine + west * sine, south * sine - west * cosine, up)
}
