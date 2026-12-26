//! Which pieces of the scenery a picture shows.

use math::{vec3, Mat3, Mat4, Vec3, IDENTITY};
use tb_types::Draw;

use super::camera::{Eye, Lens};
use super::shadows::Shadows;
use super::{Placed, WHITE};

/// Nothing whose nearest point is further away is drawn, in m. It is larger than most tracks.
const SIGHT: f64 = 3000.0;
/// Nor anything that is smaller in the picture, in pixels.
const LEAST_PIXELS: f64 = 0.7;

/// What the camera can see of a ball round `place`, which is relative to it.
pub(super) fn is_seen(eye: &Eye, lens: &Lens, place: Vec3, radius: f64) -> bool {
    let (ahead, left, up) = (place.dot(eye.forward), place.dot(eye.left), place.dot(eye.up));
    // How far it is outside each side of the picture, whose sides go out from the camera.
    let beyond = |offset: f64, spread: f64| (offset.abs() * spread - ahead) / (1.0 + spread * spread).sqrt();
    let distance = place.length();
    ahead > -radius
        && beyond(left, lens.across) < radius
        && beyond(up, lens.upward) < radius
        && distance - radius < SIGHT
        && radius * lens.pixels > LEAST_PIXELS * distance
}

/// What the camera sees, and what throws a shadow on that. In a mirror there are no `shadows`, since those are thrown already.
pub(super) fn draws(draws: &mut Vec<Draw>, pieces: &[Placed], eye: &Eye, lens: &Lens, shadows: Option<&Shadows>) {
    let axes = Mat3::of(IDENTITY, vec3(1.0, 1.0, 1.0));
    for piece in pieces {
        let place = piece.origin - eye.position;
        let mut flags = match shadows {
            Some(shadows) if piece.casts => shadows.flags(piece.origin, piece.radius),
            _ => 0,
        };
        if !is_seen(eye, lens, place, piece.radius) {
            if flags == 0 {
                continue;
            }
            flags |= Draw::UNSEEN;
        }
        draws.push(Draw { flags, ..Draw::new(piece.mesh, Mat4::of(&axes, place).to_f32(), WHITE) });
    }
}

/// The height of the land around the scenery: below all of it, so that it never comes through.
pub(super) fn land_height(pieces: &[Placed]) -> f64 {
    let mut lowest = f64::MAX;
    for piece in pieces {
        lowest = lowest.min(piece.origin.z);
    }
    if lowest < f64::MAX { lowest - LAND_DEPTH } else { 0.0 }
}

/// How far a piece's ground may be below its origin, in m.
const LAND_DEPTH: f64 = 3.0;
