//! A car that is put on the road, and one that needs it.

use math::{Quat, Vec3, UP};
use tb_types::{Road, Segment};

use super::{Car, State};

/// cos 60 degrees. No road is banked that much, and no car that leans so far comes back by itself.
const UPRIGHT: f64 = 0.5;

/// Whether the car lies on its side or its roof, or is about to. That is no fault, and it slides and rests there, but
/// only `standing` gets it back onto its wheels.
pub fn has_rolled_over(state: &State) -> bool {
    state.chassis.orientation.rotate(UP).z < UPRIGHT
}

/// At rest and square on the ground near `point`, facing the way that `facing` does as seen from above it. The engine
/// idles in first gear, the tyres are new, and the tick is 0. `car` has to be valid.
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
