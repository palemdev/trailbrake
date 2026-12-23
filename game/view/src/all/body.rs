//! The car without its wheels and its driver: a small open sports car.
//!
//! Lengths are in m. x is from the body's centre of mass, as the axles' positions are, and z is from the ground when
//! the car is at rest. The parts are placed by the axles, so that they fit another car too.

use math::{vec3, Quat, Vec3, FORWARD, LEFT, UP};
use tb_types::{CarInfo, Finish, Material, Shape};

use super::cabin;
use super::hull::{spread, Hull, Opening};
use super::mesh::{angles_of, slice, tapered, Builder, Side};
use super::sunlight;

const PAINT: Finish = Finish::new(Material::Paint, [0.80, 0.36, 0.015]);
const STRIPE: Finish = Finish::new(Material::Paint, [0.030, 0.030, 0.036]);
pub(super) const DARK: Finish = Finish::new(Material::Plastic, [0.030, 0.030, 0.034]);
const SEAM: Finish = Finish::new(Material::Plastic, [0.10, 0.045, 0.006]);
const METAL: Finish = Finish::new(Material::Metal, [0.42, 0.43, 0.46]);
const LAMP_RIM: Finish = Finish::new(Material::Plastic, [0.05, 0.05, 0.055]);
const LAMP_GLASS: Finish = Finish::new(Material::Paint, [0.55, 0.60, 0.66]);
const LAMP_HEART: Finish = Finish::new(Material::Metal, [1.5, 1.5, 1.4]);
const REAR_LAMP: Finish = Finish::new(Material::Paint, [0.42, 0.012, 0.010]);
const GLOW: Finish = Finish::new(Material::Glow, [1.0, 0.030, 0.018]);
const GLOW_HEART: Finish = Finish::new(Material::Glow, [1.0, 0.42, 0.30]);

/// Half the width of the driver's and the passenger's place from the car's middle.
pub(super) const SEAT: f64 = 0.33;

pub(super) fn builder(car: &CarInfo) -> Builder {
    let mut builder = Builder::new();
    builder.offset = vec3(0.0, 0.0, -car.mass_height);
    builder
}

pub(super) fn opening(car: &CarInfo) -> Opening {
    Opening { back: car.rear.position + 0.55, front: car.front.position - 0.60, half: 0.62 }
}

pub(super) fn shape(car: &CarInfo) -> Shape {
    let mut builder = builder(car);
    let hull = Hull::new(car);
    let opening = opening(car);
    hull.shell(&mut builder, &opening, PAINT);
    hull.cap(&mut builder, hull.nose(), PAINT);
    hull.cap(&mut builder, hull.tail(), DARK);
    markings(&mut builder, &hull, &opening);
    front_end(&mut builder, &hull, car);
    rear_end(&mut builder, &hull, car);
    underside(&mut builder, car);
    cabin::inside(&mut builder, &hull, &opening);
    for side in [-1.0, 1.0] {
        fairing(&mut builder, &hull, opening.back + 0.02, side * SEAT);
        mirror(&mut builder, opening.front - 0.16, side);
    }
    builder.finish()
}

/// Stripes, seams and lamps, which lie on the skin.
fn markings(builder: &mut Builder, hull: &Hull, opening: &Opening) {
    let stripe = |x: f64| (hull.at_width(x, 0.17), hull.at_width(x, 0.05));
    hull.patch(builder, &spread(opening.front + 0.01, hull.nose() - 0.004, 18), 2, 0.003, STRIPE, stripe);
    hull.patch(builder, &spread(hull.tail(), opening.back - 0.01, 8), 2, 0.003, STRIPE, stripe);
    // The doors.
    for x in [opening.front - 0.07, opening.back + 0.24] {
        hull.patch(builder, &[x - 0.004, x + 0.004], 10, 0.0015, SEAM, |x| (0.10, hull.at_width(x, opening.half(x)).min(0.52)));
    }
    // An intake ahead of the rear wheels.
    let intake = |x: f64| (0.17 + 0.9 * (x - opening.back + 0.11).abs(), 0.30);
    hull.patch(builder, &spread(opening.back - 0.11, opening.back + 0.03, 4), 3, 0.003, DARK, intake);
    // The headlamps are ovals on the slope of the fenders.
    let lamp = (hull.nose() - 0.27, 0.585);
    hull.oval(builder, lamp, (0.150, 0.085), 0.003, LAMP_RIM);
    hull.oval(builder, lamp, (0.128, 0.068), 0.006, LAMP_GLASS);
    hull.oval(builder, (lamp.0 + 0.01, lamp.1), (0.055, 0.040), 0.010, LAMP_HEART);
}

fn front_end(builder: &mut Builder, hull: &Hull, car: &CarInfo) {
    let (nose, half) = (hull.nose(), 0.5 * car.front.track);
    // The mouth, and a splitter below it.
    builder.solid(0.0, slice(nose - 0.10, 0.205, 0.315, 0.33), slice(nose + 0.004, 0.205, 0.315, 0.31), DARK);
    builder.solid(0.0, slice(nose - 0.36, 0.115, 0.135, half + 0.03), slice(nose - 0.08, 0.115, 0.135, half - 0.12), DARK);
    builder.solid(0.0, slice(nose - 0.08, 0.115, 0.135, half - 0.12), slice(nose + 0.05, 0.115, 0.135, half - 0.34), DARK);
}

fn rear_end(builder: &mut Builder, hull: &Hull, car: &CarInfo) {
    let (tail, half) = (hull.tail(), 0.5 * car.rear.track - 0.13);
    // A lip along the edge.
    builder.solid(0.0, slice(tail - 0.05, 0.735, 0.765, half - 0.02), tapered(tail + 0.20, 0.69, 0.725, half + 0.03, half), PAINT);
    builder.solid(0.0, slice(tail - 0.056, 0.722, 0.737, half - 0.02), slice(tail + 0.02, 0.70, 0.737, half - 0.02), STRIPE);
    for side in [-1.0, 1.0] {
        lamp(builder, tail - 0.006, side * LAMP_PLACE, 1.0, REAR_LAMP);
        // Two pipes, and the fins of a diffuser.
        builder.turn = Quat::about(LEFT, -0.5 * std::f64::consts::PI);
        let offset = builder.offset;
        builder.offset = offset + vec3(tail - 0.03, side * 0.075, 0.385);
        builder.round(&[(0.052, -0.10), (0.052, 0.03), (0.042, 0.03), (0.040, -0.06), (0.0, -0.06)], 14, METAL);
        builder.offset = offset;
        builder.turn = math::IDENTITY;
        for y in [0.20, 0.42] {
            builder.solid(side * y, slice(tail + 0.02, 0.205, 0.30, 0.007), slice(tail + 0.34, 0.125, 0.15, 0.007), DARK);
        }
    }
    builder.solid(0.0, slice(tail + 0.005, 0.29, 0.31, 0.62), slice(tail + 0.36, 0.13, 0.15, 0.55), DARK);
    // Around the lamps.
    builder.block(vec3(tail - 0.004, -(half + 0.02), 0.44), vec3(tail + 0.05, half + 0.02, 0.455), PAINT);
}

/// How far the middle of a rear lamp is from the car's.
const LAMP_PLACE: f64 = 0.46;
const LAMP_HEIGHT: f64 = 0.585;

/// A lying bar with round ends that looks to the back.
fn lamp(builder: &mut Builder, x: f64, y: f64, size: f64, finish: Finish) {
    let row = |far: f64| -> Vec<Vec3> {
        (0..25)
            .map(|i| {
                let angle = angles_of(i % 24, 24).0;
                let (sin, cos) = (angle.sin(), angle.cos());
                let straight = if cos > 1e-9 { 0.085 } else if cos < -1e-9 { -0.085 } else { 0.0 };
                vec3(x, y + far * (straight + 0.055 * size * cos), LAMP_HEIGHT + far * 0.055 * size * sin)
            })
            .collect()
    };
    builder.surface(&[row(0.0), row(1.0)], Side::AwayFrom(vec3(0.0, y, LAMP_HEIGHT)), finish);
}

/// What shines when the driver brakes, over the dark lamps.
pub(super) fn brake_lights(car: &CarInfo) -> Shape {
    let mut builder = builder(car);
    builder.is_lit = false;
    let tail = Hull::new(car).tail();
    for side in [-1.0, 1.0] {
        lamp(&mut builder, tail - 0.010, side * LAMP_PLACE, 1.12, GLOW);
        lamp(&mut builder, tail - 0.013, side * LAMP_PLACE, 0.45, GLOW_HEART);
    }
    // The third one is on the lip, where a camera above the car sees it too.
    builder.solid(0.0, slice(tail - 0.060, 0.742, 0.771, 0.24), slice(tail - 0.028, 0.742, 0.771, 0.24), GLOW);
    builder.finish()
}

fn underside(builder: &mut Builder, car: &CarInfo) {
    let (front, rear) = (car.front.position, car.rear.position);
    builder.solid(0.0, slice(rear - 0.45, 0.125, 0.16, 0.54), slice(front + 0.60, 0.125, 0.16, 0.46), DARK);
    // It reaches out to the sills between the wheels.
    builder.solid(0.0, slice(rear + 0.40, 0.118, 0.145, 0.80), slice(front - 0.40, 0.118, 0.145, 0.80), DARK);
}

/// Behind each seat, a hump that runs out over the tail, with a hoop in front of it.
fn fairing(builder: &mut Builder, hull: &Hull, front: f64, y: f64) {
    let long = 0.78;
    let mut rows = Vec::new();
    for x in spread(front, front - long, 12) {
        let far = (front - x) / long;
        let size = (1.0 - far * far).max(0.0);
        let (half, high) = (0.07 + 0.11 * size, 0.03 + 0.20 * size * size.sqrt());
        let base = hull.at(x.max(hull.tail()), hull.at_width(x, y.abs())).z - 0.03;
        rows.push(
            (0..13)
                .map(|i| {
                    let angle = std::f64::consts::PI * i as f64 / 12.0;
                    vec3(x, y + half * angle.cos(), base + high * angle.sin())
                })
                .collect::<Vec<Vec3>>(),
        );
    }
    let foot: Vec<Vec3> = rows[0].iter().map(|p| vec3(p.x, y, 0.78)).collect();
    builder.surface(&[rows[0].clone(), foot], Side::Towards(vec3(front + 1.0, y, 0.8)), DARK);
    builder.surface(&rows, Side::AwayFrom(vec3(front - 0.4, y, 0.6)), PAINT);
    let hoop: Vec<Vec3> = (0..13)
        .map(|i| {
            let angle = std::f64::consts::PI * i as f64 / 12.0;
            vec3(front + 0.03, y + 0.185 * angle.cos(), 0.80 + 0.39 * angle.sin().max(0.0).sqrt())
        })
        .collect();
    builder.tube(&hoop, 0.019, 8, METAL);
}

fn mirror(builder: &mut Builder, x: f64, side: f64) {
    let middle = vec3(x, side * 0.835, 0.815);
    let ring = |x: f64, size: f64| -> Vec<Vec3> {
        (0..13)
            .map(|i| {
                let angle = angles_of(i % 12, 12).0;
                middle + vec3(x, 0.082 * size * angle.cos(), 0.046 * size * angle.sin())
            })
            .collect()
    };
    let away = Side::AwayFrom(middle);
    builder.surface(&[ring(-0.03, 1.0), ring(0.02, 0.95), ring(0.06, 0.6), ring(0.075, 0.0)], away, PAINT);
    builder.surface(&[ring(-0.03, 1.0), ring(-0.03, 0.88), ring(-0.03, 0.0)], away, DARK);
    builder.surface(&[ring(-0.032, 0.86), ring(-0.032, 0.0)], away, LAMP_GLASS);
    builder.tube(&[vec3(x + 0.02, side * 0.73, 0.68), middle + vec3(0.02, 0.0, -0.02)], 0.012, 6, DARK);
}

/// Everything in one mesh, to be pressed flat onto the ground as a shadow.
pub(super) fn shadow(car: &CarInfo) -> Shape {
    let mut whole = shape(car);
    let driver = cabin::driver(car);
    let first = whole.vertices.len() as u32;
    whole.vertices.extend(driver.vertices);
    whole.indices.extend(driver.indices.iter().map(|index| index + first));
    whole
}

/// The shadow from the sky's light, of which little gets under the car: strong in the middle, and as strong as the
/// sun's at its edge. It lies as high as the sills, and goes to the ground along the sun's rays, so that its edge is
/// always within the car's shadow.
pub(super) fn gloom(car: &CarInfo) -> Shape {
    let mut builder = builder(car);
    let (back, front) = (car.rear.position - 0.55, car.front.position + 0.62);
    let rings: [(f64, f64); 4] = [(0.0, 0.16), (0.55, 0.20), (0.8, 0.45), (1.0, 1.0)];
    let mut before: Vec<u32> = Vec::new();
    for (size, light) in rings {
        // The vertices say how much of the light it takes.
        let finish = Finish::new(Material::Plain, [0.0; 3]).seeing(1.0 - light * (1.0 - sunlight(UP)));
        let mut row = Vec::new();
        for i in 0..32 {
            let angle = angles_of(i, 32).0;
            // Between an ellipse and its rectangle.
            let bulge = |c: f64| c.signum() * c.abs().sqrt();
            let along = 0.5 * (back + front) + 0.5 * (front - back) * size * bulge(angle.cos());
            row.push(builder.vertex(vec3(along, 0.70 * size * bulge(angle.sin()), 0.16), FORWARD, finish));
        }
        for i in 0..before.len() {
            let next = (i + 1) % before.len();
            builder.joined(before[i], row[i], row[next], before[next]);
        }
        before = row;
    }
    builder.finish()
}
