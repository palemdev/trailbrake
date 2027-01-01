//! The rear-view mirror: the world behind the car, with left and right swapped.

use tb_types::{Body, Draw, Light, Mirror, Road};

use super::camera::{self, Lens};
use super::light::{self, Underside};
use super::screens::Views;
use super::shadows::Shadows;
use super::site::Site;
use super::{body, others, rain, traces, Viewer};

/// The mirror at this place of the picture, and what it shows: the scenery and the others, but neither the car itself nor
/// the ghost. `shadows` are those of the picture itself, which then has the others and the scenery in it already.
pub(super) fn reflection<R: Road>(
    viewer: &Viewer,
    place: [u32; 4],
    car: &Body,
    share: f64,
    site: &Site<R>,
    shadows: &Shadows,
) -> (Mirror, Vec<Draw>) {
    let views = Views::one(
        camera::backward(&viewer.shapes.places, car, site),
        camera::mirror_lens((place[2], place[3])),
    );
    let Views { eye, lens, .. } = views;
    let standing = others::standing(&viewer.others, share, &views, None, viewer.day.lamps > 0.0);
    let mut draws = Vec::new();
    others::draws(&mut draws, &viewer.other_shapes, &standing, viewer.quality, viewer.has_tail_lamps(), eye.position);
    viewer.scenery_draws(&mut draws, &views, None);
    viewer.far_draws(&mut draws, eye.position);
    traces::marks(&mut draws, &viewer.marks, viewer.world.mark, &views);
    let mut puffs = traces::puffs(&viewer.puffs, viewer.world.puff, &views);
    others::see_through_draws(&mut draws, &viewer.other_shapes, &standing, viewer.has_tail_lamps(), eye.position, &mut puffs);
    traces::beyond(&mut puffs, 0.0, &mut draws);
    views.shared_out(&mut draws);

    let (middle, half) = body::underside_of(&viewer.car);
    let middle = car.position - eye.position + car.orientation.rotate(middle);
    let own = Underside { middle, orientation: car.orientation, half, strength: viewer.strength(), lamps: viewer.strength() };
    let undersides: [Underside; Light::CARS] = others::undersides(own, &viewer.car, &standing, viewer.quality, eye.position);
    let light = light::light(&viewer.day, &viewer.puddles, viewer.pools.as_ref(), eye.position, shadows, &undersides, false);
    // The sea's waves go on in the mirror. No drops are on it, so for them it doesn't rain there.
    let light = Light { rain: [-rain::clock(viewer.time), 0.0, 0.0, 0.0], ..light };
    // A camera that looks back has the car's left on the right of its image. In a mirror it is on the left.
    let swapped = Lens { across: -lens.across, ..lens };
    (Mirror { camera: camera::camera(&eye, &swapped, light), place }, draws)
}
