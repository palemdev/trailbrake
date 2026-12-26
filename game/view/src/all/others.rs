//! The other cars of a race, which look alike but for their colour.

use math::clamp;
use tb_types::{CarInfo, Draw, Light, Mesh, Snapshot};

use super::camera::{Eye, Lens};
use super::car::{self, CarShapes, Drawn, Look};
use super::light::Underside;
use super::pose::Pose;
use super::shadows::Shadows;
use super::{body, pose_between, scenery, Vec3, WHITE};

/// No point of a car is further from its centre of mass than this, in m.
const RADIUS: f64 = 2.6;
/// Beyond this distance in m, a car has no cabin, steering wheel and calipers.
const FAR: f64 = 40.0;
/// The same in the mirror, where everything is less than half as large.
const FAR_IN_MIRROR: f64 = 15.0;
/// The last dark place below a car is as strong as the others if the next car is this much further away, in m.
const FADES: f64 = 2.0;

/// Another car, at the same time as the player's.
#[derive(Clone, Debug)]
pub struct Other {
    /// The player's share lies between these, or the car is at `latest` if their epochs differ. The epochs have nothing to
    /// do with the player's.
    pub previous: Snapshot,
    pub latest: Snapshot,
    /// Whoever is at 1 is as solid as the player's car. Below that, one sees through the car, which then has no glass and
    /// throws no shadow. At 0 it isn't there.
    pub solid: f64,
    /// Of its paint, in linear light.
    pub livery: [f32; 3],
}

/// One of them in a picture.
pub(super) struct Standing<'a> {
    pose: Pose,
    latest: &'a Snapshot,
    solid: f64,
    livery: [f32; 3],
    /// Of `Draw`, for a solid one.
    flags: u32,
    /// From the camera.
    pub(super) distance: f64,
    is_far: bool,
}

/// Those that show or throw a shadow, from the furthest to the nearest. In a mirror there are no `shadows`, since those are
/// thrown already.
pub(super) fn standing<'a>(
    others: &'a [Other],
    share: f64,
    eye: &Eye,
    lens: &Lens,
    shadows: Option<&Shadows>,
) -> Vec<Standing<'a>> {
    let mut standing = Vec::with_capacity(others.len());
    for Other { previous, latest, solid, livery } in others {
        // Neither is a number that isn't one.
        if !(*solid > 0.0) {
            continue;
        }
        let pose = pose_between(previous, latest, share);
        let place = pose.body.position;
        // Unlike the player's, it may be far from the smallest shadow map, or beside it.
        let mut flags = match shadows {
            Some(shadows) if !(*solid < 1.0) => shadows.flags(place, RADIUS),
            _ => 0,
        };
        if !scenery::is_seen(eye, lens, place - eye.position, RADIUS) {
            if flags == 0 {
                continue;
            }
            flags |= Draw::UNSEEN;
        }
        let distance = (place - eye.position).length();
        let is_far = distance > if shadows.is_some() { FAR } else { FAR_IN_MIRROR };
        standing.push(Standing { latest, solid: clamp(*solid, 0.0, 1.0), livery: *livery, flags, distance, is_far, pose });
    }
    standing.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    standing
}

/// The dark places below the player's car and the nearest others. `car` is the player's, since all are of one kind.
///
/// Whoever is about to lose the last place to another car has a weak one, so that none ever vanishes at once.
pub(super) fn undersides(own: Underside, car: &CarInfo, others: &[Standing], eye: Vec3) -> [Underside; Light::CARS] {
    let mut undersides = [Underside { strength: 0.0, ..own }; Light::CARS];
    undersides[0] = own;
    let (middle, half) = body::underside_of(car);
    // They go from the furthest to the nearest.
    let mut nearest = others.iter().rev().filter(|other| other.solid == 1.0);
    for underside in &mut undersides[1..] {
        let Some(Standing { pose, .. }) = nearest.next() else { return undersides };
        let orientation = pose.body.orientation;
        *underside = Underside { middle: pose.body.position - eye + orientation.rotate(middle), orientation, half, strength: 1.0 };
    }
    if let Some(next) = nearest.next() {
        let last = &mut undersides[Light::CARS - 1];
        last.strength = clamp((next.distance - last.middle.length()) / FADES, 0.0, 1.0);
    }
    undersides
}

/// The solid ones, without their glass.
pub(super) fn draws(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, others: &[Standing], eye: Vec3) {
    let mut cars = Vec::with_capacity(others.len());
    for other in others.iter().filter(|other| other.solid == 1.0) {
        let Standing { flags, livery, is_far, .. } = *other;
        let look = Look { flags, driver: flags, tint: WHITE, livery, is_far, rim: None };
        cars.push(Drawn { pose: &other.pose, latest: other.latest, look });
    }
    car::draws(draws, shapes, &cars, eye);
}

/// The glass of the solid ones, and the whole of the rest.
pub(super) fn see_through_draws(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, others: &[Standing], eye: Vec3) {
    for other in others {
        if other.solid < 1.0 {
            let tint = [1.0, 1.0, 1.0, other.solid as f32];
            let Standing { livery, is_far, .. } = *other;
            let look = Look { flags: Draw::GHOST, driver: Draw::GHOST, tint, livery, is_far, rim: None };
            car::draws(draws, shapes, &[Drawn { pose: &other.pose, latest: other.latest, look }], eye);
        } else if other.flags & Draw::UNSEEN == 0 {
            car::glass(draws, shapes, &other.pose, eye);
        }
    }
}
