//! The other cars of a race, which look alike but for their colour.

use math::clamp;
use tb_types::{CarInfo, Draw, Light, Mesh, Quality, Snapshot};

use super::car::{self, CarShapes, Drawn, Livery, Look};
use super::light::Underside;
use super::pose::Pose;
use super::screens::{Views, NOWHERE};
use super::shadows::Shadows;
use super::{body, pose_between, Vec3, WHITE};

/// No point of a car is further from its centre of mass than this, in m. The touring car's heavy engine is far in front, so the
/// ends of its wing are 2.96 m away.
pub(super) const RADIUS: f64 = 3.1;
/// Beyond this distance in m, a car has no cabin, steering wheel and calipers, as the usual cameras see it.
const FAR: f64 = 40.0;
/// `Lens::upward` of the usual cameras is at most this. A longer lens shows as much from further away.
const USUAL: f64 = 2.2;
/// The same in the mirror, where everything is less than half as large.
const FAR_IN_MIRROR: f64 = 15.0;
/// The last dark place below a car is as strong as the others if the next car is this much further away, in m.
const FADES: f64 = 2.0;

/// No headlamps light anything further away than this, in m, as in light.glsl.
const LIT: f64 = 240.0;
/// The last car whose headlamps count has all of their light if the next one is this much further away, in m.
const DIMS: f64 = 10.0;

/// How many cars light the world, with the player's.
fn lit_cars(quality: Quality) -> usize {
    match quality {
        Quality::Low => 1,
        Quality::Medium => 2,
        Quality::High | Quality::Photo => Light::CARS,
    }
}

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
    pub livery: Livery,
}

/// One of them in a picture.
pub(super) struct Standing<'a> {
    pose: Pose,
    latest: &'a Snapshot,
    solid: f64,
    livery: Livery,
    /// Of `Draw`, for a solid one, with the marks of `Views::hidden`.
    flags: u32,
    /// From the camera.
    pub(super) distance: f64,
    /// So small in the picture that nobody misses its details.
    is_far: bool,
}

/// Those that show or throw a shadow, from the furthest to the nearest. In a mirror there are no `shadows`, since those are
/// thrown already. With `has_lamps`, whoever is behind the camera and may light what it sees is there too.
pub(super) fn standing<'a>(
    others: &'a [Other],
    share: f64,
    views: &Views,
    shadows: Option<&Shadows>,
    has_lamps: bool,
) -> Vec<Standing<'a>> {
    let (eye, lens) = (&views.eye, &views.lens);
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
        let hidden = views.hidden(place - eye.position, RADIUS);
        let distance = (place - eye.position).length();
        // No lamps of one that is see-through count.
        let lights = has_lamps && !(*solid < 1.0) && distance < LIT;
        if hidden == NOWHERE && flags == 0 && !lights {
            continue;
        }
        flags |= hidden;
        let far = if shadows.is_some() { FAR * (lens.upward / USUAL).max(1.0) } else { FAR_IN_MIRROR };
        let is_far = distance > far;
        standing.push(Standing { latest, solid: clamp(*solid, 0.0, 1.0), livery: *livery, flags, distance, is_far, pose });
    }
    standing.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    standing
}

/// The dark places below the player's car and the nearest others, and whose headlamps light the world. `car` is the player's,
/// since all are of one kind.
///
/// Whoever is about to lose the last place to another car has a weak one, so that none ever vanishes at once.
pub(super) fn undersides(own: Underside, car: &CarInfo, others: &[Standing], quality: Quality, eye: Vec3) -> [Underside; Light::CARS] {
    let mut undersides = [Underside { strength: 0.0, lamps: 0.0, ..own }; Light::CARS];
    undersides[0] = own;
    let (middle, half) = body::underside_of(car);
    // They go from the furthest to the nearest.
    let lit = lit_cars(quality);
    let mut nearest = others.iter().rev().filter(|other| other.solid == 1.0);
    // How much of the last one's lamps counts, so that none goes out at once.
    let mut ends = nearest.clone().skip(lit.max(2) - 2).map(|other| other.distance);
    let dimmed = match (ends.next(), ends.next()) {
        (Some(last), Some(next)) => clamp((next - last) / DIMS, 0.0, 1.0),
        _ => 1.0,
    };
    for (number, underside) in undersides.iter_mut().enumerate().skip(1) {
        let Some(Standing { pose, .. }) = nearest.next() else { return undersides };
        let orientation = pose.body.orientation;
        let lamps = if number + 1 < lit { 1.0 } else if number + 1 == lit { dimmed } else { 0.0 };
        *underside = Underside { middle: pose.body.position - eye + orientation.rotate(middle), orientation, half, strength: 1.0, lamps };
    }
    if let Some(next) = nearest.next() {
        let last = &mut undersides[Light::CARS - 1];
        last.strength = clamp((next.distance - last.middle.length()) / FADES, 0.0, 1.0);
    }
    undersides
}

/// The solid ones, without their glass. At the low quality, only their bodies throw shadows, which hide those of the small
/// parts almost everywhere. Those are what a field of cars costs most in the shadow maps.
pub(super) fn draws(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, others: &[Standing], quality: Quality, has_tail_lamps: bool, eye: Vec3) {
    let mut cars = Vec::with_capacity(others.len());
    // They go from the furthest to the nearest, but what is near hides the rest.
    for other in others.iter().rev().filter(|other| other.solid == 1.0) {
        let Standing { flags, livery, is_far, .. } = *other;
        let small = if quality == Quality::Low { flags & NOWHERE } else { flags };
        let look = Look { flags, small, driver: small, tint: WHITE, livery, is_far, rim: None, has_tail_lamps };
        cars.push(Drawn { pose: &other.pose, latest: other.latest, look });
    }
    car::draws(draws, shapes, &cars, eye);
}

/// The red lights at the backs of the solid ones, each with its distance.
pub(super) fn rain_lamps(lamps: &mut Vec<(f64, Draw)>, mesh: Mesh, place: Vec3, others: &[Standing], eye: Vec3) {
    let seen = others.iter().filter(|other| other.solid == 1.0 && other.flags & NOWHERE != NOWHERE);
    lamps.extend(seen.filter_map(|other| super::rain::lamp(mesh, &other.pose.body, place, other.flags & NOWHERE, eye)));
}

/// The glass of the solid ones, and the whole of the rest, between those of the `puffs` that are further and nearer.
pub(super) fn see_through_draws(draws: &mut Vec<Draw>, shapes: &CarShapes<Mesh>, others: &[Standing], has_tail_lamps: bool, eye: Vec3, puffs: &mut Vec<(f64, Draw)>) {
    for other in others {
        super::traces::beyond(puffs, other.distance, draws);
        if other.solid < 1.0 {
            let tint = [1.0, 1.0, 1.0, other.solid as f32];
            let Standing { livery, is_far, .. } = *other;
            let flags = Draw::GHOST | other.flags & NOWHERE;
            let look = Look { flags, small: flags, driver: flags, tint, livery, is_far, rim: None, has_tail_lamps };
            car::draws(draws, shapes, &[Drawn { pose: &other.pose, latest: other.latest, look }], eye);
        } else if other.flags & NOWHERE != NOWHERE {
            car::glass(draws, shapes, &other.pose, other.flags & NOWHERE, eye);
        }
    }
}
