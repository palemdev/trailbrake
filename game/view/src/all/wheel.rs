//! A wheel whose turning can be seen: it has five spokes, one of them bright, and marks on its tread.

use math::{Quat, FORWARD, UP};
use tb_types::{AxleInfo, Shape};

use super::mesh::{angles_of, slice, Builder, Colour};

const SIDES: usize = 40;
const SPOKES: usize = 5;

const TYRE: Colour = [0.030, 0.030, 0.033];
const TREAD: Colour = [0.045, 0.045, 0.048];
const MARK: Colour = [0.16, 0.16, 0.16];
const RIM: Colour = [0.50, 0.51, 0.53];
const INSIDE: Colour = [0.02, 0.02, 0.022];
const BRIGHT: Colour = [0.95, 0.95, 0.95];
const LETTERS: Colour = [0.55, 0.55, 0.52];

pub(super) fn shape(axle: &AxleInfo) -> Shape {
    let (radius, half_width) = (axle.wheel_radius, 0.5 * axle.wheel_width);
    let mut builder = Builder::new();
    // The pieces are round about z, and this turns z to y and leaves x.
    let to_axle = Quat::about(FORWARD, -0.5 * std::f64::consts::PI);
    let shoulder = 0.95 * radius;
    let bead = 0.70 * radius;
    for side in 0..SIDES {
        let angles = angles_of(side, SIDES);
        builder.turn = to_axle;
        // Eight marks across the tread.
        let tread = if side % 5 == 0 { MARK } else { TREAD };
        builder.sector((radius, -0.85 * half_width), (radius, 0.85 * half_width), angles, tread);
        // Both faces are the same, so that one mesh fits either side of the car.
        for face in [1.0, -1.0] {
            builder.turn = to_axle.times(face_turn(face));
            builder.sector((radius, 0.85 * half_width), (shoulder, half_width), angles, TYRE);
            // Letters on two parts of the side wall.
            let wall = if side % 20 < 4 { LETTERS } else { TYRE };
            builder.sector((shoulder, half_width), (0.90 * radius, half_width), angles, TYRE);
            builder.sector((0.90 * radius, half_width), (0.82 * radius, half_width), angles, wall);
            builder.sector((0.82 * radius, half_width), (bead, half_width), angles, TYRE);
            builder.sector((bead, half_width), (0.65 * radius, half_width - 0.01), angles, RIM);
            builder.sector((0.65 * radius, half_width - 0.01), (0.63 * radius, 0.03), angles, INSIDE);
            builder.sector((0.63 * radius, 0.03), (0.0, 0.03), angles, INSIDE);
        }
    }
    for face in [1.0, -1.0] {
        for i in 0..SPOKES {
            // The spokes of both faces are at the same places.
            let angle = angles_of(i, SPOKES).0 * face;
            builder.turn = to_axle.times(face_turn(face)).times(Quat::about(UP, angle));
            let colour = if i == 0 { BRIGHT } else { RIM };
            let hub = slice(0.02, 0.04, half_width - 0.02, 0.035);
            builder.solid(0.0, hub, slice(0.645 * radius, 0.04, half_width - 0.012, 0.022), colour);
        }
        builder.turn = to_axle.times(face_turn(face));
        builder.round(&[(0.05, 0.03), (0.045, half_width - 0.008), (0.0, half_width - 0.008)], 10, RIM);
    }
    builder.finish()
}

/// Half a turn about x for the second face, which swaps the two ends of the axle.
fn face_turn(face: f64) -> Quat {
    Quat::about(FORWARD, if face > 0.0 { 0.0 } else { std::f64::consts::PI })
}
