//! Puts a mesh together, in the world's axes, and moves it to an origin of its own in the end.

use super::super::Piece;
use math::{UP, Vec3, vec3};
use tb_types::{Shape, Vertex};

/// Linear, 0 to 1.
pub(super) type Colour = [f64; 3];

pub(super) struct Builder {
    points: Vec<Vec3>,
    /// Their positions are filled in at the end.
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl Builder {
    pub fn new() -> Builder {
        Builder { points: Vec::new(), vertices: Vec::new(), indices: Vec::new() }
    }

    pub fn vertex(&mut self, point: Vec3, normal: Vec3, colour: Colour) -> u32 {
        let index = self.points.len() as u32;
        self.points.push(point);
        self.vertices.push(Vertex {
            position: [0.0; 3],
            normal: [normal.x as f32, normal.y as f32, normal.z as f32],
            colour: [colour[0] as f32, colour[1] as f32, colour[2] as f32, 1.0],
        });
        index
    }

    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        for index in [a, b, c] {
            self.indices.push(index);
        }
    }

    /// How many there are so far.
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Four vertices, counterclockwise as seen from outside.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.triangle(a, b, c);
        self.triangle(a, c, d);
    }

    /// A flat face, counterclockwise as seen from outside.
    pub fn face(&mut self, corners: &[Vec3], colour: Colour) {
        if corners.len() < 3 {
            return;
        }
        let last = corners[corners.len() - 1];
        let normal = (corners[1] - corners[0]).cross(last - corners[0]).normalized_or(UP);
        let first = self.vertex(corners[0], normal, colour);
        for corner in &corners[1..] {
            self.vertex(*corner, normal, colour);
        }
        for i in 2..corners.len() as u32 {
            self.triangle(first, first + i - 1, first + i);
        }
    }

    /// A box without its bottom, from the middle of the bottom. `ahead` and `left` are half its length and width.
    pub fn block(&mut self, middle: Vec3, ahead: Vec3, left: Vec3, height: f64, colour: Colour) {
        let up = vec3(0.0, 0.0, height);
        let low = [middle + ahead + left, middle - ahead + left, middle - ahead - left, middle + ahead - left];
        for i in 0..4 {
            let (a, b) = (low[i], low[(i + 1) % 4]);
            self.face(&[a, b, b + up, a + up], colour);
        }
        self.face(&[low[0] + up, low[1] + up, low[2] + up, low[3] + up], colour);
    }

    /// Adds it to `pieces`, unless it is empty.
    pub fn finish(mut self, pieces: &mut Vec<Piece>) {
        if self.indices.is_empty() {
            return;
        }
        let (mut low, mut high) = (self.points[0], self.points[0]);
        for point in &self.points {
            low = vec3(low.x.min(point.x), low.y.min(point.y), low.z.min(point.z));
            high = vec3(high.x.max(point.x), high.y.max(point.y), high.z.max(point.z));
        }
        let origin = (low + high) * 0.5;
        let mut radius: f64 = 0.0;
        for i in 0..self.points.len() {
            let from = self.points[i] - origin;
            radius = radius.max(from.length());
            self.vertices[i].position = [from.x as f32, from.y as f32, from.z as f32];
        }
        // For the rounding to `f32`.
        let radius = radius * (1.0 + 1e-6);
        pieces.push(Piece { origin, radius, shape: Shape { vertices: self.vertices, indices: self.indices } });
    }
}

pub(super) fn times(colour: Colour, by: f64) -> Colour {
    [colour[0] * by, colour[1] * by, colour[2] * by]
}

pub(super) fn mix(one: Colour, other: Colour, share: f64) -> Colour {
    [
        math::blend(one[0], other[0], share),
        math::blend(one[1], other[1], share),
        math::blend(one[2], other[2], share),
    ]
}

/// From 0 to 1, by two whole numbers and a third one that tells uses apart. It looks random, and is always the same.
pub(super) fn chance(a: i64, b: i64, use_of: u64) -> f64 {
    let mut x = (a as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (b as u64).wrapping_mul(0xc2b2ae3d27d4eb4f);
    x ^= use_of.wrapping_mul(0x165667b19e3779f9);
    x = (x ^ (x >> 31)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 12) as f64 / (1u64 << 52) as f64
}

/// Smooth hills and dales from 0 to 1 over the map, about `size` m wide.
pub(super) fn noise(x: f64, y: f64, size: f64, use_of: u64) -> f64 {
    let (x, y) = (x / size, y / size);
    let (left, low) = (x.floor(), y.floor());
    let (column, row) = (left as i64, low as i64);
    let across = math::smooth_step(0.0, 1.0, x - left);
    let along = math::smooth_step(0.0, 1.0, y - low);
    let near = math::blend(chance(column, row, use_of), chance(column + 1, row, use_of), across);
    let far = math::blend(chance(column, row + 1, use_of), chance(column + 1, row + 1, use_of), across);
    math::blend(near, far, along)
}
