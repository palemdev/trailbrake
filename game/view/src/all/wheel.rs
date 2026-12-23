//! A wheel whose turning can be seen: it has five pairs of spokes, one of them bright, marks on its tread, and slots in
//! its brake disc.

use math::{vec3, Quat, Vec3, FORWARD, UP};
use tb_types::{AxleInfo, Finish, Material, Shape};

use super::mesh::{angles_of, slice, Builder, Side};

const SIDES: usize = 40;
const SPOKES: usize = 5;

const TYRE: Finish = Finish::new(Material::Rubber, [0.030, 0.030, 0.033]);
const TREAD: Finish = Finish::new(Material::Rubber, [0.045, 0.045, 0.048]);
const MARK: Finish = Finish::new(Material::Rubber, [0.11, 0.11, 0.11]);
const RIM: Finish = Finish::new(Material::Metal, [0.40, 0.41, 0.44]);
const LIP: Finish = Finish::new(Material::Metal, [0.60, 0.61, 0.64]);
const BARREL: Finish = Finish::new(Material::Steel, [0.07, 0.07, 0.078]);
const BRIGHT: Finish = Finish::new(Material::Paint, [0.95, 0.95, 0.95]);
const LETTERS: Finish = Finish::new(Material::Rubber, [0.42, 0.42, 0.40]);
const DISC: Finish = Finish::new(Material::Metal, [0.30, 0.29, 0.28]);
const SLOT: Finish = Finish::new(Material::Steel, [0.10, 0.10, 0.10]);
const HAT: Finish = Finish::new(Material::Steel, [0.05, 0.05, 0.055]);
const CALIPER: Finish = Finish::new(Material::Paint, [0.70, 0.03, 0.02]);

/// How far the brake disc's faces are from the wheel's middle.
const DISC_HALF: f64 = 0.014;
/// The disc's radius by the tyre's.
const DISC_SIZE: f64 = 0.50;

pub(super) fn shape(axle: &AxleInfo) -> Shape {
    let (radius, half_width) = (axle.wheel_radius, 0.5 * axle.wheel_width);
    let mut builder = Builder::new();
    // The pieces are round about z, and this turns z to y and leaves x.
    let to_axle = Quat::about(FORWARD, -0.5 * std::f64::consts::PI);
    let shoulder = 0.955 * radius;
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
            builder.sector((shoulder, half_width), (0.88 * radius, half_width), angles, TYRE);
            builder.sector((0.88 * radius, half_width), (0.80 * radius, half_width - 0.002), angles, wall);
            builder.sector((0.80 * radius, half_width - 0.002), (bead, half_width - 0.006), angles, TYRE);
            builder.sector((bead, half_width - 0.006), (0.655 * radius, half_width - 0.012), angles, LIP);
            builder.sector((0.655 * radius, half_width - 0.012), (0.63 * radius, DISC_HALF), angles, BARREL);
            let disc = if side % 8 == 0 { SLOT } else { DISC };
            builder.sector((DISC_SIZE * radius, DISC_HALF), (0.27 * radius, DISC_HALF), angles, disc);
            builder.sector((0.27 * radius, DISC_HALF), (0.0, DISC_HALF), angles, HAT);
        }
    }
    for face in [1.0, -1.0] {
        for i in 0..SPOKES {
            let finish = if i == 0 { BRIGHT } else { RIM };
            for lean in [-0.17, 0.17] {
                // The spokes of both faces are at the same places.
                let angle = (angles_of(i, SPOKES).0 + lean) * face;
                builder.turn = to_axle.times(face_turn(face)).times(Quat::about(UP, angle));
                let hub = slice(0.030, 0.052, half_width - 0.022, 0.015);
                builder.solid(0.0, hub, slice(0.645 * radius, half_width - 0.045, half_width - 0.013, 0.011), finish);
            }
        }
        builder.turn = to_axle.times(face_turn(face));
        builder.round(&[(0.050, DISC_HALF), (0.046, half_width - 0.018), (0.030, half_width - 0.012), (0.0, half_width - 0.012)], 15, RIM);
    }
    builder.finish()
}

/// Sits over the brake disc, behind the axle. It steers and leans with the wheel and doesn't turn.
pub(super) fn caliper(axle: &AxleInfo) -> Shape {
    let mut builder = Builder::new();
    let row = |y: f64| -> Vec<Vec3> {
        let point = |far: f64, angle: f64| vec3(-far * axle.wheel_radius * angle.cos(), y, far * axle.wheel_radius * angle.sin());
        let mut row: Vec<Vec3> = (0..6).map(|i| point(0.30, 0.75 - 0.18 * i as f64)).collect();
        row.extend((0..6).map(|i| point(0.545, -0.15 + 0.18 * i as f64)));
        row.push(point(0.30, 0.75));
        row
    };
    let middle = vec3(-0.42 * axle.wheel_radius, 0.0, 0.10 * axle.wheel_radius);
    let half = (0.5 * axle.wheel_width - 0.062).max(0.03);
    builder.surface(&[row(-half), row(half)], Side::AwayFrom(middle), CALIPER);
    for y in [-half, half] {
        let line = row(y);
        let back: Vec<Vec3> = line[6..12].iter().rev().copied().collect();
        builder.surface(&[line[0..6].to_vec(), back], Side::AwayFrom(middle), CALIPER);
    }
    builder.finish()
}

/// A round bar, for the shadow.
pub(super) fn outline(axle: &AxleInfo) -> Shape {
    let mut builder = Builder::new();
    builder.turn = Quat::about(FORWARD, -0.5 * std::f64::consts::PI);
    let (radius, half) = (axle.wheel_radius, 0.5 * axle.wheel_width);
    builder.round(&[(0.0, -half), (0.96 * radius, -half), (radius, -0.8 * half), (radius, 0.8 * half), (0.96 * radius, half), (0.0, half)], 24, TYRE);
    builder.finish()
}

/// Half a turn about x for the second face, which swaps the two ends of the axle.
fn face_turn(face: f64) -> Quat {
    Quat::about(FORWARD, if face > 0.0 { 0.0 } else { std::f64::consts::PI })
}
