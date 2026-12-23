//! The car without its wheels: a small open sports car.
//!
//! Lengths are in m. x is from the body's centre of mass, as the axles' positions are, and z is from the ground when
//! the car is at rest. The parts are placed by the axles, so that they fit another car too.

use s2_chassis::ChassisParams;
use s2_math::{vec3, Vec3};

use super::mesh::{slice, tapered, Builder, Colour};
use super::Shape;

/// The middle of the driver's helmet.
pub(super) const HEAD: Vec3 = Vec3 { x: -0.30, y: 0.33, z: 1.05 };

const PAINT: Colour = [0.80, 0.42, 0.02];
const STRIPE: Colour = [0.05, 0.05, 0.06];
const DARK: Colour = [0.045, 0.045, 0.05];
const SEAT: Colour = [0.10, 0.09, 0.09];
const METAL: Colour = [0.45, 0.46, 0.48];
const FRONT_LAMP: Colour = [1.4, 1.4, 1.25];
const REAR_LAMP: Colour = [1.3, 0.02, 0.01];
const HELMET: Colour = [0.85, 0.85, 0.85];
const VISOR: Colour = [0.02, 0.03, 0.05];

/// Half of what is left between the front wheels for the body when they are at full lock.
const NOSE_HALF: f64 = 0.44;
/// The same at the rear, where the wheels don't turn.
const TAIL_HALF: f64 = 0.56;

pub(super) fn shape(params: &ChassisParams) -> Shape {
    let mut builder = Builder::new();
    builder.offset = vec3(0.0, 0.0, -params.mass_height);
    let front = params.front.position;
    let rear = params.rear.position;
    front_end(&mut builder, front, params.front.track * 0.5 + 0.12);
    fenders(&mut builder, front, params.front.track * 0.5 + 0.05, NOSE_HALF - 0.02, params.front.tyre_radius);
    fenders(&mut builder, rear, params.rear.track * 0.5 + 0.13, TAIL_HALF - 0.02, params.rear.tyre_radius);
    middle(&mut builder, front, rear);
    driver(&mut builder);
    rear_end(&mut builder, rear, params.rear.track * 0.5 + 0.12);
    builder.finish()
}

/// `half` is half the car's width.
fn front_end(builder: &mut Builder, axle: f64, half: f64) {
    // The bonnet falls towards the nose.
    let cowl = tapered(axle - 0.52, 0.14, 0.80, NOSE_HALF, NOSE_HALF - 0.04);
    let crest = tapered(axle + 0.10, 0.14, 0.68, NOSE_HALF, NOSE_HALF - 0.06);
    let tip = tapered(axle + 0.74, 0.16, 0.44, NOSE_HALF - 0.04, NOSE_HALF - 0.12);
    builder.solid(0.0, cowl, crest, PAINT);
    builder.solid(0.0, crest, tip, PAINT);
    // A stripe along the middle.
    builder.solid(0.0, slice(cowl.x, 0.70, 0.806, 0.09), slice(crest.x, 0.60, 0.686, 0.09), STRIPE);
    builder.solid(0.0, slice(crest.x, 0.60, 0.686, 0.09), slice(tip.x + 0.004, 0.36, 0.446, 0.09), STRIPE);
    // The bumper goes across, in front of the wheels, with a splitter below it.
    builder.solid(0.0, tapered(axle + 0.43, 0.17, 0.46, half, half - 0.06), tapered(axle + 0.80, 0.17, 0.36, half - 0.22, half - 0.26), PAINT);
    builder.solid(0.0, slice(axle + 0.43, 0.11, 0.165, half), slice(axle + 0.87, 0.11, 0.14, half - 0.18), DARK);
    builder.block(vec3(axle + 0.70, -0.30, 0.20), vec3(axle + 0.812, 0.30, 0.31), DARK);
    for side in [-1.0, 1.0] {
        let y = side * (half - 0.23);
        builder.block(vec3(axle + 0.55, y - 0.10, 0.30), vec3(axle + 0.72, y + 0.10, 0.435), FRONT_LAMP);
    }
}

/// Two thin arches over an axle's wheels, open at the sides. They clear the tyres in full bump. The front ones are
/// narrow, so that steered wheels show.
fn fenders(builder: &mut Builder, axle: f64, outer: f64, inner: f64, radius: f64) {
    let (y, half) = (0.5 * (outer + inner), 0.5 * (outer - inner));
    let top = 2.0 * radius + 0.13;
    let plate = |x: f64, high: f64| slice(axle + x, high - 0.045, high, half);
    let arch = [plate(-1.38 * radius, 1.55 * radius), plate(-0.7 * radius, top), plate(0.6 * radius, top), plate(1.42 * radius, 1.5 * radius)];
    for i in 1..arch.len() {
        builder.pair(y, arch[i - 1], arch[i], PAINT);
    }
}

/// The floor, the sides, the dashboard and the seats.
fn middle(builder: &mut Builder, front: f64, rear: f64) {
    let (dash, back) = (front - 0.52, rear + 0.50);
    builder.solid(0.0, slice(back, 0.12, 0.20, 0.72), slice(dash, 0.12, 0.20, 0.72), DARK);
    // The sides are lower beside the driver.
    builder.pair(0.67, tapered(back, 0.13, 0.76, 0.11, 0.07), tapered(-0.05, 0.13, 0.62, 0.11, 0.07), PAINT);
    builder.pair(0.67, tapered(-0.05, 0.13, 0.62, 0.11, 0.07), tapered(dash, 0.13, 0.74, 0.11, 0.07), PAINT);
    // Between the cockpit and the front wheels.
    builder.solid(0.0, tapered(dash, 0.13, 0.80, 0.78, 0.70), tapered(dash + 0.10, 0.13, 0.785, 0.70, 0.62), PAINT);
    builder.solid(0.0, slice(dash - 0.13, 0.66, 0.77, 0.58), slice(dash - 0.004, 0.60, 0.815, 0.60), DARK);
    builder.block(vec3(dash - 0.03, -0.59, 0.20), vec3(dash - 0.004, 0.59, 0.70), DARK);
    // The hump over the driver's instruments.
    builder.solid(HEAD.y, tapered(dash - 0.17, 0.74, 0.845, 0.17, 0.12), tapered(dash + 0.02, 0.74, 0.835, 0.17, 0.12), DARK);
    // A low screen's frame.
    builder.solid(0.0, slice(dash - 0.07, 0.888, 0.90, 0.58), slice(dash - 0.058, 0.888, 0.90, 0.58), METAL);
    builder.pair(0.57, slice(dash - 0.07, 0.885, 0.90, 0.01), slice(dash + 0.05, 0.785, 0.80, 0.01), METAL);
    for side in [-1.0, 1.0] {
        let y = side * HEAD.y;
        builder.block(vec3(-0.42, y - 0.21, 0.20), vec3(0.10, y + 0.21, 0.34), SEAT);
        builder.solid(y, slice(-0.60, 0.20, 0.88, 0.20), slice(-0.42, 0.20, 0.84, 0.22), SEAT);
        // The mirrors.
        let mirror = side * 0.81;
        builder.block(vec3(dash - 0.04, mirror - 0.06, 0.80), vec3(dash + 0.02, mirror + 0.06, 0.875), PAINT);
        builder.block(vec3(dash - 0.044, mirror - 0.053, 0.807), vec3(dash - 0.03, mirror + 0.053, 0.868), METAL);
        builder.block(vec3(dash - 0.04, side * 0.72 - 0.02, 0.72), vec3(dash - 0.01, side * 0.72 + 0.02, 0.82), DARK);
    }
    // The roll hoop is behind the heads.
    let hoop = -0.66;
    builder.pair(0.52, slice(hoop - 0.03, 0.60, 1.18, 0.03), slice(hoop + 0.03, 0.60, 1.18, 0.03), METAL);
    builder.block(vec3(hoop - 0.03, -0.55, 1.18), vec3(hoop + 0.03, 0.55, 1.24), METAL);
}

fn driver(builder: &mut Builder) {
    let y = HEAD.y;
    builder.solid(y, tapered(-0.42, 0.34, 0.84, 0.16, 0.21), tapered(-0.16, 0.34, 0.80, 0.16, 0.18), [0.06, 0.10, 0.30]);
    let offset = builder.offset;
    builder.offset = offset + HEAD;
    builder.round(&[(0.0, -0.14), (0.10, -0.13), (0.14, -0.04), (0.14, 0.04), (0.09, 0.12), (0.0, 0.145)], 12, HELMET);
    builder.block(vec3(0.05, -0.10, -0.03), vec3(0.143, 0.10, 0.05), VISOR);
    builder.offset = offset;
}

fn rear_end(builder: &mut Builder, axle: f64, half: f64) {
    let bulkhead = tapered(axle + 0.50, 0.14, 0.84, TAIL_HALF, TAIL_HALF - 0.06);
    let crest = tapered(axle - 0.10, 0.14, 0.80, TAIL_HALF, TAIL_HALF - 0.08);
    let end = tapered(axle - 0.60, 0.24, 0.72, TAIL_HALF, TAIL_HALF - 0.08);
    // The cockpit's back wall, as wide as its sides.
    builder.solid(0.0, tapered(axle + 0.42, 0.13, 0.76, 0.70, 0.66), tapered(axle + 0.50, 0.13, 0.76, 0.78, 0.74), PAINT);
    builder.solid(0.0, crest, bulkhead, PAINT);
    builder.solid(0.0, end, crest, PAINT);
    builder.solid(0.0, slice(crest.x, 0.70, 0.806, 0.09), slice(bulkhead.x, 0.70, 0.846, 0.09), STRIPE);
    builder.solid(0.0, slice(end.x - 0.004, 0.60, 0.726, 0.09), slice(crest.x, 0.70, 0.806, 0.09), STRIPE);
    // The tail goes across behind the wheels, but only above their middle, so that they show from behind. Its back is
    // dark, so that the lamps stand out.
    builder.solid(0.0, tapered(axle - 0.68, 0.44, 0.69, half - 0.06, half - 0.10), tapered(axle - 0.42, 0.44, 0.67, half, half - 0.04), PAINT);
    builder.block(vec3(axle - 0.692, -(half - 0.12), 0.465), vec3(axle - 0.60, half - 0.12, 0.655), DARK);
    builder.solid(0.0, slice(axle - 0.64, 0.18, 0.44, TAIL_HALF), slice(axle - 0.40, 0.14, 0.44, TAIL_HALF), DARK);
    for side in [-1.0, 1.0] {
        let y = side * (half - 0.28);
        builder.block(vec3(axle - 0.71, y - 0.13, 0.50), vec3(axle - 0.65, y + 0.13, 0.62), REAR_LAMP);
        builder.block(vec3(axle - 0.73, side * 0.22 - 0.045, 0.25), vec3(axle - 0.62, side * 0.22 + 0.045, 0.33), METAL);
        builder.block(vec3(axle - 0.60, side * 0.45 - 0.012, 0.70), vec3(axle - 0.50, side * 0.45 + 0.012, 0.90), DARK);
    }
    // A small wing.
    builder.solid(0.0, slice(axle - 0.74, 0.925, 0.945, half - 0.12), slice(axle - 0.46, 0.89, 0.915, half - 0.12), STRIPE);
}
