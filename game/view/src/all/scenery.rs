//! Which pieces of the scenery a picture shows.

use math::{vec3, Mat3, Mat4, Vec3, IDENTITY};
use tb_types::Draw;

use super::camera::{Eye, Lens};
use super::screens::{Views, NOWHERE};
use super::shadows::Shadows;
use super::{Placed, WHITE};

/// Nothing whose nearest point is further away is drawn, in m. It is larger than most tracks.
const SIGHT: f64 = 3000.0;
/// Nor anything that is smaller in the picture, in pixels.
const LEAST_PIXELS: f64 = 0.7;

/// Whether the camera can see something of a ball round `place`, which is relative to it. What is `away`, in m, says how small it
/// is in the picture.
pub(super) fn is_seen(eye: &Eye, lens: &Lens, place: Vec3, radius: f64, away: f64) -> bool {
    let (ahead, left, up) = (place.dot(eye.forward), place.dot(eye.left), place.dot(eye.up));
    // How far it is outside each side of the picture, whose sides go out from the camera.
    // `edge` is the side's place in halves of the picture, from what is straight ahead.
    let beyond = |offset: f64, spread: f64, edge: f64| (offset * spread - edge * ahead) / (edge * edge + spread * spread).sqrt();
    let distance = place.length();
    ahead > -radius
        && beyond(left, lens.across, 1.0 - lens.shift) < radius
        && beyond(-left, lens.across, 1.0 + lens.shift) < radius
        && beyond(up, lens.upward, 1.0 + lens.rise) < radius
        && beyond(-up, lens.upward, 1.0 - lens.rise) < radius
        && distance - radius < SIGHT
        && radius * lens.pixels > LEAST_PIXELS * away
}

/// What the cameras see, and what throws a shadow on that. In a mirror there are no `shadows`, since those are thrown already.
pub(super) fn draws(draws: &mut Vec<Draw>, pieces: &[Placed], views: &Views, shadows: Option<&Shadows>) {
    let axes = Mat3::of(IDENTITY, vec3(1.0, 1.0, 1.0));
    for piece in pieces {
        let place = piece.origin - views.eye.position;
        let mut flags = match shadows {
            Some(shadows) if piece.casts => shadows.flags(piece.origin, piece.radius),
            _ => 0,
        };
        let hidden = views.hidden(place, piece.radius);
        if hidden == NOWHERE && flags == 0 {
            continue;
        }
        flags |= hidden | piece.flags;
        draws.push(Draw { flags, ..Draw::new(piece.mesh, Mat4::of(&axes, place).to_f32(), WHITE) });
    }
}

/// Whether the scenery goes on up to the horizon by itself, as it does at the sea. Its widest piece says so.
pub(super) fn has_horizon(pieces: &[Placed]) -> bool {
    pieces.iter().any(|piece| piece.radius > OWN_HORIZON)
}

/// In m. The level land around a track without a sea ends nearer than this.
const OWN_HORIZON: f64 = 15_000.0;

/// The height of the land around the scenery: a little below its widest piece, which is the level land up to the horizon.
/// A valley is lower, but the land has a hole there.
pub(super) fn land_height(pieces: &[Placed]) -> f64 {
    match pieces.iter().max_by(|a, b| a.radius.total_cmp(&b.radius)) {
        Some(widest) => widest.origin.z - LAND_DEPTH,
        None => 0.0,
    }
}

/// In m.
const LAND_DEPTH: f64 = 3.0;
