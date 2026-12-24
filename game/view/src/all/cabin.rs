//! What is inside the car: the cockpit, the steering wheel and the driver.

use math::{vec3, Quat, Vec3, LEFT, ZERO};
use tb_types::{CarInfo, Finish, Material, Shape};

use super::body::{builder, opening, DARK, SEAT};
use super::hull::{Hull, Opening};
use super::mesh::{angles_of, slice, tapered, Builder, Side};

const LINING: Finish = Finish::new(Material::Plain, [0.020, 0.020, 0.023]);
const DASHBOARD: Finish = Finish::new(Material::Plastic, [0.026, 0.026, 0.029]);
const CLOTH: Finish = Finish::new(Material::Plain, [0.055, 0.050, 0.050]);
const LEATHER: Finish = Finish::new(Material::Plastic, [0.022, 0.022, 0.024]);
const MARK: Finish = Finish::new(Material::Plain, [0.85, 0.55, 0.03]);
const SPOKE: Finish = Finish::new(Material::Steel, [0.12, 0.12, 0.13]);
const OVERALL: Finish = Finish::new(Material::Plain, [0.030, 0.055, 0.20]);
const HELMET: Finish = Finish::new(Material::Paint, [0.80, 0.80, 0.80]);
const VISOR: Finish = Finish::new(Material::Paint, [0.015, 0.020, 0.035]);

/// The middle of the driver's helmet, from the ground.
pub(super) const HEAD: Vec3 = Vec3 { x: -0.27, y: SEAT, z: 1.03 };
/// Between the driver's eyes.
pub(super) const EYES: Vec3 = Vec3 { x: -0.17, y: SEAT, z: 1.09 };
/// How far the steering wheel is from the front of the cockpit, and its height.
const WHEEL_BACK: f64 = 0.33;
const WHEEL_HEIGHT: f64 = 0.695;
const WHEEL_RADIUS: f64 = 0.165;
/// How far its top leans away from the driver.
const WHEEL_LEAN: f64 = 0.38;

/// The lining, the dashboard and the seats.
pub(super) fn inside(builder: &mut Builder, hull: &Hull, opening: &Opening) {
    // Round the opening, first along its left side.
    let mut edge = Vec::new();
    for x in opening.places() {
        edge.push(hull.at(x, hull.at_width(x, opening.half(x))));
    }
    let right: Vec<Vec3> = edge.iter().rev().map(|p| vec3(p.x, -p.y, p.z)).collect();
    edge.extend(right);
    let middle = vec3(0.5 * (opening.back + opening.front), 0.0, 0.5);
    let inward = |share: f64, drop: f64| -> Vec<Vec3> {
        edge.iter().map(|p| vec3(p.x + share * (middle.x - p.x), p.y * (1.0 - share), p.z - drop)).collect()
    };
    let foot: Vec<Vec3> = inward(0.05, 0.0).iter().map(|p| vec3(p.x, p.y, 0.17)).collect();
    // A padded rim, and the walls below it.
    let up = vec3(middle.x, 0.0, 30.0);
    builder.surface(&[edge.clone(), inward(0.018, -0.010), inward(0.04, -0.004)], Side::Towards(up), LINING);
    builder.surface(&[inward(0.04, -0.004), inward(0.05, 0.03), foot], Side::Towards(middle), LINING);
    builder.block(vec3(opening.back + 0.02, -0.58, 0.16), vec3(opening.front - 0.02, 0.58, 0.18), LINING);

    let dash = opening.front;
    // As wide as the opening, whose corners are round.
    let (back, middle, front) = (slice(dash - 0.17, 0.60, 0.665, 0.57), slice(dash - 0.07, 0.58, 0.695, 0.52), slice(dash - 0.015, 0.56, 0.715, 0.40));
    builder.solid(0.0, back, middle, DASHBOARD);
    builder.solid(0.0, middle, front, DASHBOARD);
    // The hood over the instruments.
    let hood = |x: f64, half: f64, high: f64| -> Vec<Vec3> {
        (0..11)
            .map(|i| {
                let angle = std::f64::consts::PI * i as f64 / 10.0;
                vec3(x, SEAT + half * angle.cos(), 0.655 + high * angle.sin())
            })
            .collect()
    };
    let below = Side::AwayFrom(vec3(dash - 0.1, SEAT, 0.6));
    builder.surface(&[hood(dash - 0.20, 0.155, 0.095), hood(dash - 0.02, 0.17, 0.095)], below, DASHBOARD);
    // Between the seats, with the gear lever.
    builder.solid(0.0, slice(opening.back + 0.04, 0.17, 0.40, 0.075), slice(dash - 0.15, 0.17, 0.44, 0.07), LINING);
    builder.tube(&[vec3(dash - 0.34, 0.0, 0.42), vec3(dash - 0.36, 0.0, 0.53)], 0.010, 6, SPOKE);
    builder.solid(0.0, slice(dash - 0.385, 0.525, 0.565, 0.020), slice(dash - 0.345, 0.525, 0.565, 0.020), DARK);
    for y in [-SEAT, SEAT] {
        builder.solid(y, tapered(-0.42, 0.18, 0.31, 0.20, 0.17), tapered(0.10, 0.18, 0.37, 0.21, 0.19), CLOTH);
        let back = |x: f64, z: f64, half: f64| -> Vec<Vec3> {
            // From the left edge over the middle, which is behind it, to the right one.
            [1.0, 0.8, 0.0, -0.8, -1.0].map(|side: f64| vec3(x + 0.05 * side * side, y + half * side, z)).to_vec()
        };
        let front = [back(-0.34, 0.28, 0.21), back(-0.44, 0.60, 0.22), back(-0.49, 0.80, 0.18), back(-0.50, 0.90, 0.12)];
        builder.surface(&front, Side::Towards(vec3(1.0, y, 0.6)), CLOTH);
    }
}

/// Where the steering wheel's middle is in the body, from its centre of mass.
pub(super) fn wheel_place(car: &CarInfo) -> Vec3 {
    vec3(opening(car).front - WHEEL_BACK, SEAT, WHEEL_HEIGHT - car.mass_height)
}

/// From a steering wheel that is round x to the car's.
pub(super) fn wheel_lean() -> Quat {
    Quat::about(LEFT, WHEEL_LEAN)
}

/// Around its middle.
pub(super) fn steering_wheel() -> Shape {
    let mut builder = Builder::new();
    // Before that, it is round x, which goes away from the driver, with its top at z.
    builder.turn = wheel_lean();
    const RING: usize = 32;
    let ring = |i: usize| -> Vec<Vec3> {
        let angle = angles_of(i % RING, RING).0;
        // Flat at the bottom.
        let far = if angle.cos() < -0.80 { WHEEL_RADIUS * 0.80 / -angle.cos() } else { WHEEL_RADIUS };
        let out = vec3(0.0, angle.sin(), angle.cos());
        (0..9)
            .map(|k| {
                let around = angles_of(k % 8, 8).0;
                out * (far + 0.0145 * around.cos()) + vec3(0.017 * around.sin(), 0.0, 0.0)
            })
            .collect()
    };
    for i in 0..RING {
        let is_top = i == 0 || i == RING - 1;
        let middle = ring(i)[0].blend(ring(i + 1)[0], 0.5) * 0.9;
        builder.surface(&[ring(i), ring(i + 1)], Side::AwayFrom(middle), if is_top { MARK } else { LEATHER });
    }
    for side in [-1.0, 1.0] {
        let (from, to) = (side * 0.03, side * (WHEEL_RADIUS - 0.008));
        builder.block(vec3(0.004, from.min(to), -0.018), vec3(0.012, from.max(to), 0.018), SPOKE);
    }
    builder.block(vec3(0.004, -0.018, -0.80 * WHEEL_RADIUS), vec3(0.012, 0.018, -0.03), SPOKE);
    // The boss, and the column behind it.
    builder.turn = wheel_lean().times(Quat::about(LEFT, 0.5 * std::f64::consts::PI));
    builder.round(&[(0.0, -0.014), (0.036, -0.010), (0.042, 0.004), (0.036, 0.020), (0.020, 0.030), (0.020, 0.16)], 16, LEATHER);
    builder.finish()
}

/// From the knees up. The arms reach for the steering wheel and don't follow it.
pub(super) fn driver(car: &CarInfo) -> Shape {
    let mut builder = builder(car);
    let section = |x: f64, z: f64, half: f64, deep: f64| -> Vec<Vec3> {
        (0..13)
            .map(|i| {
                let angle = angles_of(i % 12, 12).0;
                vec3(x + deep * angle.cos(), SEAT + half * angle.sin(), z)
            })
            .collect()
    };
    let torso = [
        section(-0.22, 0.34, 0.16, 0.12),
        section(-0.26, 0.55, 0.17, 0.12),
        section(-0.30, 0.75, 0.20, 0.11),
        section(-0.31, 0.83, 0.17, 0.09),
        section(-0.30, 0.90, 0.07, 0.07),
    ];
    builder.surface(&torso, Side::AwayFrom(vec3(-0.27, SEAT, 0.6)), OVERALL);
    let wheel = wheel_place(car) + vec3(0.0, 0.0, car.mass_height);
    for side in [-1.0, 1.0] {
        let hand = wheel + wheel_lean().rotate(vec3(-0.01, side * WHEEL_RADIUS, 0.02));
        let elbow = vec3(-0.08, SEAT + side * 0.235, 0.60);
        builder.tube(&[vec3(-0.29, SEAT + side * 0.18, 0.79), elbow, hand], 0.043, 8, OVERALL);
        builder.tube(&[hand - vec3(0.03, 0.0, 0.0), hand + vec3(0.03, 0.0, 0.01)], 0.035, 8, DARK);
        builder.tube(&[vec3(-0.20, SEAT + side * 0.09, 0.40), vec3(0.22, SEAT + side * 0.11, 0.48)], 0.07, 8, OVERALL);
    }
    // The helmet is an egg, and its visor a part of a slightly larger one.
    builder.offset += HEAD;
    let egg = |size: f64, from: (f64, f64), to: (f64, f64), parts: (usize, usize)| -> Vec<Vec<Vec3>> {
        (0..parts.0 + 1)
            .map(|i| {
                let up = from.0 + (to.0 - from.0) * i as f64 / parts.0 as f64;
                (0..parts.1 + 1)
                    .map(|k| {
                        let round = from.1 + (to.1 - from.1) * k as f64 / parts.1 as f64;
                        vec3(0.145 * up.cos() * round.cos(), 0.122 * up.cos() * round.sin(), 0.140 * up.sin()) * size
                    })
                    .collect()
            })
            .collect()
    };
    let half = std::f64::consts::PI;
    builder.surface(&egg(1.0, (-1.2, -half), (0.5 * half, half), (10, 18)), Side::AwayFrom(ZERO), HELMET);
    builder.surface(&egg(1.015, (-0.16, -1.15), (0.42, 1.15), (4, 10)), Side::AwayFrom(ZERO), VISOR);
    builder.finish()
}
