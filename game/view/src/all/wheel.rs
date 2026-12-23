//! A wheel whose turning can be seen: it has five spokes, one of them bright, and marks on its tread.

use s2_math::{vec3, Quat};

use super::mesh::{angles_of, slice, Builder, Colour};
use super::Shape;

/// The car's data doesn't have the tyres' width.
const HALF_WIDTH: f64 = 0.10;
const SIDES: usize = 40;
const SPOKES: usize = 5;

const TYRE: Colour = [0.030, 0.030, 0.033];
const TREAD: Colour = [0.045, 0.045, 0.048];
const MARK: Colour = [0.16, 0.16, 0.16];
const RIM: Colour = [0.50, 0.51, 0.53];
const INSIDE: Colour = [0.02, 0.02, 0.022];
const BRIGHT: Colour = [0.95, 0.95, 0.95];
const LETTERS: Colour = [0.55, 0.55, 0.52];

pub(super) fn shape(radius: f64) -> Shape {
    let mut builder = Builder::new();
    // The pieces are round about z, and this turns z to y and leaves x.
    let to_axle = Quat::about(vec3(1.0, 0.0, 0.0), -0.5 * std::f64::consts::PI);
    let shoulder = 0.95 * radius;
    let bead = 0.70 * radius;
    for side in 0..SIDES {
        let angles = angles_of(side, SIDES);
        builder.turn = to_axle;
        // Eight marks across the tread.
        let tread = if side % 5 == 0 { MARK } else { TREAD };
        builder.sector((radius, -0.85 * HALF_WIDTH), (radius, 0.85 * HALF_WIDTH), angles, tread);
        // Both faces are the same, so that one mesh fits either side of the car.
        for face in [1.0, -1.0] {
            builder.turn = to_axle.times(face_turn(face));
            builder.sector((radius, 0.85 * HALF_WIDTH), (shoulder, HALF_WIDTH), angles, TYRE);
            // Letters on two parts of the side wall.
            let wall = if side % 20 < 4 { LETTERS } else { TYRE };
            builder.sector((shoulder, HALF_WIDTH), (0.90 * radius, HALF_WIDTH), angles, TYRE);
            builder.sector((0.90 * radius, HALF_WIDTH), (0.82 * radius, HALF_WIDTH), angles, wall);
            builder.sector((0.82 * radius, HALF_WIDTH), (bead, HALF_WIDTH), angles, TYRE);
            builder.sector((bead, HALF_WIDTH), (0.65 * radius, HALF_WIDTH - 0.01), angles, RIM);
            builder.sector((0.65 * radius, HALF_WIDTH - 0.01), (0.63 * radius, 0.03), angles, INSIDE);
            builder.sector((0.63 * radius, 0.03), (0.0, 0.03), angles, INSIDE);
        }
    }
    for face in [1.0, -1.0] {
        for i in 0..SPOKES {
            // The spokes of both faces are at the same places.
            let angle = angles_of(i, SPOKES).0 * face;
            builder.turn = to_axle.times(face_turn(face)).times(Quat::about(vec3(0.0, 0.0, 1.0), angle));
            let colour = if i == 0 { BRIGHT } else { RIM };
            let hub = slice(0.02, 0.04, HALF_WIDTH - 0.02, 0.035);
            builder.solid(0.0, hub, slice(0.645 * radius, 0.04, HALF_WIDTH - 0.012, 0.022), colour);
        }
        builder.turn = to_axle.times(face_turn(face));
        builder.round(&[(0.05, 0.03), (0.045, HALF_WIDTH - 0.008), (0.0, HALF_WIDTH - 0.008)], 10, RIM);
    }
    builder.finish()
}

/// Half a turn about x for the second face, which swaps the two ends of the axle.
fn face_turn(face: f64) -> Quat {
    Quat::about(vec3(1.0, 0.0, 0.0), if face > 0.0 { 0.0 } else { std::f64::consts::PI })
}
