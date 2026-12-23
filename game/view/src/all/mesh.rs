//! Puts shapes together from flat and round pieces.

use s2_math::{vec3, Quat, Vec3, IDENTITY, ZERO};
use tb_backend::Vertex;

use super::Shape;

pub(super) type Colour = [f64; 3];

pub(super) struct Builder {
    shape: Shape,
    /// What is added next is turned by the first, and then moved by the second.
    pub turn: Quat,
    pub offset: Vec3,
}

/// A rectangle across the x axis, level at its top and bottom, which may differ in width.
#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub x: f64,
    pub low: f64,
    pub high: f64,
    /// Half its width at the bottom and at the top.
    pub half_low: f64,
    pub half_high: f64,
}

pub(super) fn slice(x: f64, low: f64, high: f64, half: f64) -> Slice {
    Slice { x, low, high, half_low: half, half_high: half }
}

pub(super) fn tapered(x: f64, low: f64, high: f64, half_low: f64, half_high: f64) -> Slice {
    Slice { x, low, high, half_low, half_high }
}

impl Builder {
    pub fn new() -> Builder {
        Builder { shape: Shape { vertices: Vec::new(), indices: Vec::new() }, turn: IDENTITY, offset: ZERO }
    }

    pub fn finish(self) -> Shape {
        self.shape
    }

    /// Gives its index.
    pub fn vertex(&mut self, position: Vec3, normal: Vec3, colour: Colour) -> u32 {
        let position = self.turn.rotate(position) + self.offset;
        let normal = self.turn.rotate(normal);
        let index = self.shape.vertices.len() as u32;
        self.shape.vertices.push(Vertex {
            position: [position.x as f32, position.y as f32, position.z as f32],
            normal: [normal.x as f32, normal.y as f32, normal.z as f32],
            colour: [colour[0] as f32, colour[1] as f32, colour[2] as f32, 1.0],
        });
        index
    }

    /// Two triangles, with the corners in order around it.
    pub fn joined(&mut self, a: u32, b: u32, c: u32, d: u32) {
        for index in [a, b, c, a, c, d] {
            self.shape.indices.push(index);
        }
    }

    /// A flat face of a solid that has `inside` in it, with the corners in order around it.
    fn face(&mut self, corners: [Vec3; 4], inside: Vec3, colour: Colour) {
        let [a, b, c, d] = corners;
        let across = (c - a).cross(d - b).normalized_or(vec3(0.0, 0.0, 1.0));
        let middle = (a + b + c + d) * 0.25;
        let is_outward = across.dot(middle - inside) >= 0.0;
        let normal = if is_outward { across } else { -across };
        let shade = shade(normal);
        let colour = [colour[0] * shade, colour[1] * shade, colour[2] * shade];
        let (i, j, k, l) = (
            self.vertex(a, normal, colour),
            self.vertex(b, normal, colour),
            self.vertex(c, normal, colour),
            self.vertex(d, normal, colour),
        );
        if is_outward { self.joined(i, j, k, l) } else { self.joined(i, l, k, j) }
    }

    /// What lies between two slices whose middles are at `y`.
    pub fn solid(&mut self, y: f64, back: Slice, front: Slice, colour: Colour) {
        let [a, b, c, d] = corners(y, back);
        let [e, f, g, h] = corners(y, front);
        let inside = (a + b + c + d + e + f + g + h) * 0.125;
        self.face([a, b, c, d], inside, colour);
        self.face([e, f, g, h], inside, colour);
        self.face([a, b, f, e], inside, colour);
        self.face([b, c, g, f], inside, colour);
        self.face([c, d, h, g], inside, colour);
        self.face([d, a, e, h], inside, colour);
    }

    /// The same on both sides of the car.
    pub fn pair(&mut self, y: f64, back: Slice, front: Slice, colour: Colour) {
        self.solid(y, back, front, colour);
        self.solid(-y, back, front, colour);
    }

    /// From one corner to the opposite one.
    pub fn block(&mut self, from: Vec3, to: Vec3, colour: Colour) {
        let half = 0.5 * (to.y - from.y);
        self.solid(0.5 * (from.y + to.y), slice(from.x, from.z, to.z, half), slice(to.x, from.z, to.z, half), colour);
    }

    /// A piece of a surface of revolution about z, between two points (radius, z) and two angles. Outside is to the
    /// right on the way from the first point to the second, if the radius goes right and z goes up.
    pub fn sector(&mut self, from: (f64, f64), to: (f64, f64), angles: (f64, f64), colour: Colour) {
        let slope = vec3(to.1 - from.1, 0.0, from.0 - to.0).normalized_or(vec3(1.0, 0.0, 0.0));
        let start = Quat::about(vec3(0.0, 0.0, 1.0), angles.0);
        let end = Quat::about(vec3(0.0, 0.0, 1.0), angles.1);
        let (low, high) = (vec3(from.0, 0.0, from.1), vec3(to.0, 0.0, to.1));
        let (i, j, k, l) = (
            self.vertex(start.rotate(low), start.rotate(slope), colour),
            self.vertex(end.rotate(low), end.rotate(slope), colour),
            self.vertex(end.rotate(high), end.rotate(slope), colour),
            self.vertex(start.rotate(high), start.rotate(slope), colour),
        );
        self.joined(i, j, k, l);
    }

    /// The whole way round, for each step from one point of `profile` to the next.
    pub fn round(&mut self, profile: &[(f64, f64)], sides: usize, colour: Colour) {
        for i in 1..profile.len() {
            for side in 0..sides {
                self.sector(profile[i - 1], profile[i], angles_of(side, sides), colour);
            }
        }
    }
}

/// Where one of `sides` equal parts of a circle begins and ends.
pub(super) fn angles_of(side: usize, sides: usize) -> (f64, f64) {
    let step = 2.0 * std::f64::consts::PI / sides as f64;
    (side as f64 * step, (side + 1) as f64 * step)
}

fn corners(y: f64, slice: Slice) -> [Vec3; 4] {
    [
        vec3(slice.x, y - slice.half_low, slice.low),
        vec3(slice.x, y + slice.half_low, slice.low),
        vec3(slice.x, y + slice.half_high, slice.high),
        vec3(slice.x, y - slice.half_high, slice.high),
    ]
}

/// Darkens faces that look down or to the back a little, so that edges show even where the sun doesn't reach.
fn shade(normal: Vec3) -> f64 {
    0.86 + 0.14 * normal.z + 0.05 * normal.x - 0.04 * normal.y.abs()
}
