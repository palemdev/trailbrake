//! A car that is put on the road.

use math::{Quat, Vec3, UP};
use tb_types::{Road, Segment};

use super::{Car, State};

/// At rest and square on the ground near `point`, facing the way that `facing` does as seen from above it. The engine
/// idles in first gear, and the tick is 0. `car` has to be valid.
pub fn standing<R: Road>(car: &Car, road: &R, point: Vec3, facing: Vec3) -> State {
    let mut near = Segment::UNKNOWN;
    let ground = road.ground(point, &mut near);
    let tilt = Quat::between(UP, ground.normal);
    let ahead = tilt.inverse().rotate(facing);
    let mut state = super::initial(car);
    state.chassis.position = ground.point + ground.normal * car.chassis.mass_height;
    state.chassis.orientation = tilt.times(Quat::about(UP, elementary::atan2(ahead.y, ahead.x)));
    state.segments = [near; 4];
    state
}
