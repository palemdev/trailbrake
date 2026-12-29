//! Which pieces of the scenery a picture shows.

use math::{vec3, Mat3, Mat4, Vec3, IDENTITY};
use tb_types::{Draw, Quality};

use super::camera::{Eye, Lens};
use super::screens::{Views, NOWHERE};
use super::shadows::Shadows;
use super::{Placed, WHITE};

/// Nothing whose nearest point is further away is drawn, in m. It is larger than most tracks.
const SIGHT: f64 = 3000.0;
/// Nor anything that is smaller in the picture, in pixels.
const LEAST_PIXELS: f64 = 0.7;

/// How far a place, which is relative to the camera, is outside each side of what it sees: behind it, and beyond the four sides
/// of the picture, which go out from the camera.
fn beyond(eye: &Eye, lens: &Lens, place: Vec3) -> [f64; 5] {
    let (ahead, left, up) = (place.dot(eye.forward), place.dot(eye.left), place.dot(eye.up));
    // `edge` is the side's place in halves of the picture, from what is straight ahead.
    let side = |offset: f64, spread: f64, edge: f64| (offset * spread - edge * ahead) / (edge * edge + spread * spread).sqrt();
    [
        -ahead,
        side(left, lens.across, 1.0 - lens.shift),
        side(-left, lens.across, 1.0 + lens.shift),
        side(up, lens.upward, 1.0 + lens.rise),
        side(-up, lens.upward, 1.0 - lens.rise),
    ]
}

/// Whether the camera may see something of a ball on its way from one place to another, both relative to the camera. If it
/// doesn't, all of the way is outside one side of the picture.
pub(super) fn is_way_seen(eye: &Eye, lens: &Lens, [from, to]: [Vec3; 2], radius: f64) -> bool {
    beyond(eye, lens, from).iter().zip(beyond(eye, lens, to)).all(|(from, to)| from.min(to) < radius)
}

/// Whether the camera can see something of a ball round `place`, which is relative to it. What is `away`, in m, says how small it
/// is in the picture.
pub(super) fn is_seen(eye: &Eye, lens: &Lens, place: Vec3, radius: f64, away: f64) -> bool {
    beyond(eye, lens, place).iter().all(|by| *by < radius)
        && place.length() - radius < SIGHT
        && radius * lens.pixels > LEAST_PIXELS * away
}

/// What the cameras see, and what throws a shadow on that. In a mirror there are no `shadows`, since those are thrown already.
pub(super) fn draws(draws: &mut Vec<Draw>, pieces: &[Placed], quality: Quality, views: &Views, shadows: Option<&Shadows>) {
    let axes = Mat3::of(IDENTITY, vec3(1.0, 1.0, 1.0));
    for piece in pieces {
        let place = piece.origin - views.eye.position;
        let mut flags = match shadows {
            Some(shadows) if piece.casts => shadows.flags(piece.origin, piece.radius),
            Some(shadows) if piece.flags == 0 && piece.radius < SIGHT => shadows.of_ground(piece.origin, piece.radius, piece.level, quality == Quality::Low),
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
