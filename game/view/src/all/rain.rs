//! Falling rain round the camera, and the red light at the back of each car on a wet road.

use math::{smooth_step, vec3, Mat3, Mat4, Quat, Vec3, FORWARD, UP};
use tb_types::{Body, Draw, Finish, Material, Mesh, Shape};

use super::camera::Lens;

/// How fast a drop falls, in m/s. It is about that of the larger ones in steady rain.
const FALLING: f64 = 9.0;
/// The drops repeat along their way after what they fall in this time, in s.
const PERIOD: f64 = 1.0;
/// One sees a drop as a line, as long as its way in this time, in s.
const SHOWN: f64 = 0.02;
/// No drop comes nearer to the eye than the first of these, in m, whichever way it falls. That keeps the cabin of a closed car
/// dry, and nobody with a headset has one before the nose.
pub(super) const REACH: (f64, f64) = (1.75, 15.0);
const DROPS: u32 = 9000;
/// How much of what is behind it a drop hides while the camera stands still.
const THICK: f64 = 0.45;
/// From the picture's bottom to its top, in rad. Through a longer lens, the drops before it would be as thick as ropes.
const NARROW: (f64, f64) = (0.17, 0.42);
/// For the shader: what else `Material::Glow` shows as glass.
const RAIN: f32 = 4.0;
const LAMP: f32 = 5.0;

/// Lines round the z axis, on which the eye is. They go along it, each with its flat side to the axis. In that direction 1 is a
/// whole period, and in the others 1 m.
pub(super) fn shape() -> Shape {
    let mut shape = Shape { vertices: Vec::new(), indices: Vec::new() };
    // The same drops each time, and without a pattern.
    let mut seed: u32 = 12_345;
    let mut chance = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f64 / (1u32 << 24) as f64
    };
    for _ in 0..DROPS {
        let (angle, high) = (std::f64::consts::TAU * chance(), chance());
        let far = REACH.0 + (REACH.1 - REACH.0) * chance();
        let (out, side) = (vec3(angle.cos(), angle.sin(), 0.0), vec3(-angle.sin(), angle.cos(), 0.0));
        let half = 0.0030 + 0.0004 * far;
        let first = shape.vertices.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let place = out * far + side * (half * x) + vec3(0.0, 0.0, high + 0.5 * SHOWN / PERIOD * y);
            let mut vertex = Finish::new(Material::Glow, [1.0, 1.0, 1.0]).vertex(place, out);
            vertex.place = [x as f32, y as f32];
            shape.vertices.push(vertex);
        }
        shape.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    shape
}

/// The rain at this time in s, for a camera that moves at `velocity`. The drops come towards it as fast as it goes.
pub(super) fn draws(draws: &mut Vec<Draw>, mesh: Mesh, lens: &Lens, velocity: Vec3, time: f64) {
    let way = vec3(0.0, 0.0, -FALLING) - velocity;
    let speed = way.length();
    // The eye's own field means nothing in a headset.
    let field = 2.0 * (1.0 / lens.upward.max(1e-6)).atan();
    let thick = THICK * (FALLING / speed.max(FALLING)).powf(0.35) * smooth_step(NARROW.0, NARROW.1, field);
    if !(thick > 0.01 && speed.is_finite()) {
        return;
    }
    let turn = Quat::between(-UP, way.normalized_or(-UP));
    let axes = Mat3 { x: turn.rotate(FORWARD), y: turn.rotate((-UP).cross(FORWARD)), z: way * PERIOD };
    let share = (time / PERIOD).fract();
    // A whole period on both sides of the eye is always full.
    for back in [2.0, 1.0, 0.0] {
        let tint = [RAIN, 1.0, 1.0, thick as f32];
        draws.push(Draw { flags: Draw::GLASS, ..Draw::new(mesh, Mat4::of(&axes, axes.z * (share - back)).to_f32(), tint) });
    }
}

/// So far round the lamp one sees its light in the wet air, in m.
const HALO: f64 = 0.55;
/// It stands so far before the car's tail, or else half of the halo would be in the body.
const BEFORE: f64 = 0.20;

/// The light at the back of a car, with its distance from the camera, if one sees it from there. `place` is in the car's axes.
pub(super) fn lamp(mesh: Mesh, body: &Body, place: Vec3, hidden: u32, eye: Vec3) -> Option<(f64, Draw)> {
    let middle = body.position + body.orientation.rotate(place) - eye;
    let far = middle.length();
    let forward = middle.normalized_or(FORWARD);
    // It is flat and looks back.
    let bright = smooth_step(0.0, 0.35, forward.dot(body.orientation.rotate(FORWARD)));
    if bright <= 0.0 || far < 2.0 * BEFORE {
        return None;
    }
    let right = forward.cross(UP).normalized_or(FORWARD);
    let axes = Mat3 { x: right * HALO, y: right.cross(forward) * HALO, z: forward * HALO };
    let tint = [LAMP, 1.0, 1.0, bright as f32];
    Some((far - BEFORE, Draw { flags: Draw::GLASS | hidden, ..Draw::new(mesh, Mat4::of(&axes, middle - forward * BEFORE).to_f32(), tint) }))
}

/// Where the light belongs on a car with these shapes: in the middle of its tail, as high as its brake lamps.
pub(super) fn place_of_lamp<'a>(lamps: &Shape, body: impl Iterator<Item = &'a Shape>) -> Vec3 {
    let count = lamps.vertices.len().max(1) as f64;
    let height = lamps.vertices.iter().map(|vertex| vertex.position[2] as f64).sum::<f64>() / count;
    let mut tail = f64::MAX;
    for shape in body {
        for corners in shape.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| shape.vertices[corners[i] as usize].position.map(f64::from));
            // Where the line along the car through the middle at this height goes through the triangle.
            let part = |p: [f64; 3], q: [f64; 3]| p[1] * (q[2] - height) - q[1] * (p[2] - height);
            let (of_a, of_b, of_c) = (part(b, c), part(c, a), part(a, b));
            let whole = of_a + of_b + of_c;
            let is_inside = (of_a >= 0.0 && of_b >= 0.0 && of_c >= 0.0) || (of_a <= 0.0 && of_b <= 0.0 && of_c <= 0.0);
            if is_inside && whole.abs() > 1e-12 {
                tail = tail.min((of_a * a[0] + of_b * b[0] + of_c * c[0]) / whole);
            }
        }
    }
    if tail == f64::MAX {
        tail = lamps.vertices.iter().map(|vertex| vertex.position[0] as f64).fold(0.0, f64::min);
    }
    vec3(tail, 0.0, height)
}
