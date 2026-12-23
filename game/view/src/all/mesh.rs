//! Puts shapes together from flat, round and smooth pieces.

use math::{vec3, Quat, Vec3, FORWARD, IDENTITY, UP, ZERO};
use tb_types::{Shape, Vertex};

use super::AMBIENT;

pub(super) type Colour = [f64; 3];

pub(super) struct Builder {
    shape: Shape,
    /// What is added next is turned by the first, and then moved by the second.
    pub turn: Quat,
    pub offset: Vec3,
    /// Without light, what is added next always shows just its colour, whether the sun reaches it or not.
    pub is_lit: bool,
}

/// Which side of a surface is its outside.
#[derive(Clone, Copy)]
pub(super) enum Side {
    AwayFrom(Vec3),
    Towards(Vec3),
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
        Builder { shape: Shape { vertices: Vec::new(), indices: Vec::new() }, turn: IDENTITY, offset: ZERO, is_lit: true }
    }

    pub fn finish(self) -> Shape {
        self.shape
    }

    /// Gives its index.
    pub fn vertex(&mut self, position: Vec3, normal: Vec3, colour: Colour) -> u32 {
        let position = self.turn.rotate(position) + self.offset;
        // The shader gives a vertex without a normal the ambient light alone.
        let normal = if self.is_lit { self.turn.rotate(normal) } else { ZERO };
        let colour = if self.is_lit { colour } else { colour.map(|part| part / AMBIENT) };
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
        let across = (c - a).cross(d - b).normalized_or(UP);
        let middle = (a + b + c + d) * 0.25;
        let is_outward = across.dot(middle - inside) >= 0.0;
        let normal = if is_outward { across } else { -across };
        let colour = self.shaded(normal, colour);
        let (i, j, k, l) = (
            self.vertex(a, normal, colour),
            self.vertex(b, normal, colour),
            self.vertex(c, normal, colour),
            self.vertex(d, normal, colour),
        );
        if is_outward { self.joined(i, j, k, l) } else { self.joined(i, l, k, j) }
    }

    /// Darkens faces that look down or to the back a little, so that edges show even where the sun doesn't reach.
    fn shaded(&self, normal: Vec3, colour: Colour) -> Colour {
        let shade = if self.is_lit { 0.86 + 0.14 * normal.z + 0.05 * normal.x - 0.04 * normal.y.abs() } else { 1.0 };
        colour.map(|part| part * shade)
    }

    /// A smooth surface through rows of points, which all have the same length. It may close to a ring along the rows.
    pub fn surface(&mut self, rows: &[Vec<Vec3>], side: Side, colour: Colour) {
        let sign = if is_outward(rows, side) { 1.0 } else { -1.0 };
        let mut normals = normals(rows);
        for row in &mut normals {
            for normal in row {
                *normal = *normal * sign;
            }
        }
        self.surface_with(rows, &normals, colour);
    }

    /// The same with the normals known.
    pub fn surface_with(&mut self, rows: &[Vec<Vec3>], normals: &[Vec<Vec3>], colour: Colour) {
        let mut before: Vec<u32> = Vec::new();
        for (i, (points, across)) in rows.iter().zip(normals).enumerate() {
            let mut row = Vec::new();
            for (point, normal) in points.iter().zip(across) {
                let colour = self.shaded(*normal, colour);
                row.push(self.vertex(*point, *normal, colour));
            }
            for j in 1..row.len().min(before.len()) {
                let (a, b, c, d) = (before[j - 1], before[j], row[j], row[j - 1]);
                let is_outward = cell(rows, i, j).dot(across[j] + across[j - 1]) >= 0.0;
                if is_outward { self.joined(a, b, c, d) } else { self.joined(a, d, c, b) }
            }
            before = row;
        }
    }

    /// A round bar along points, open at its ends.
    pub fn tube(&mut self, points: &[Vec3], radius: f64, sides: usize, colour: Colour) {
        for i in 1..points.len() {
            let (from, to) = (points[i - 1], points[i]);
            let along = (to - from).normalized_or(FORWARD);
            let first = if along.z.abs() < 0.9 { UP.cross(along) } else { FORWARD.cross(along) }.normalized_or(FORWARD);
            let second = along.cross(first);
            // A little longer than the piece, so that no gaps show where it bends.
            let ends = [from - along * (0.3 * radius), to + along * (0.3 * radius)];
            let ring = |middle: Vec3| -> Vec<Vec3> {
                (0..sides + 1)
                    .map(|side| {
                        let angle = angles_of(side % sides.max(1), sides).0;
                        middle + first * (radius * angle.cos()) + second * (radius * angle.sin())
                    })
                    .collect()
            };
            self.surface(&[ring(ends[0]), ring(ends[1])], Side::AwayFrom((from + to) * 0.5), colour);
        }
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
        let slope = vec3(to.1 - from.1, 0.0, from.0 - to.0).normalized_or(FORWARD);
        let start = Quat::about(UP, angles.0);
        let end = Quat::about(UP, angles.1);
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

/// The sum over all cells, so that a surface that turns away here and there still counts as a whole.
fn is_outward(rows: &[Vec<Vec3>], side: Side) -> bool {
    let mut sum = 0.0;
    for i in 1..rows.len() {
        for j in 1..rows[i].len().min(rows[i - 1].len()) {
            let middle = (rows[i - 1][j - 1] + rows[i - 1][j] + rows[i][j] + rows[i][j - 1]) * 0.25;
            let out = match side {
                Side::AwayFrom(point) => middle - point,
                Side::Towards(point) => point - middle,
            };
            sum += cell(rows, i, j).dot(out);
        }
    }
    sum >= 0.0
}

/// Out of the cell before point `j` of row `i`, and longer for a larger one. Both are at least 1.
fn cell(rows: &[Vec<Vec3>], i: usize, j: usize) -> Vec3 {
    let (back, front) = (&rows[i - 1], &rows[i]);
    if j < back.len() && j < front.len() { (front[j] - back[j - 1]).cross(front[j - 1] - back[j]) } else { ZERO }
}

/// At each point, the mean of the cells around it.
fn normals(rows: &[Vec<Vec3>]) -> Vec<Vec<Vec3>> {
    let mut all = Vec::new();
    for i in 0..rows.len() {
        let count = rows[i].len();
        let is_ring = count > 2 && (rows[i][0] - rows[i][count - 1]).length() < 1e-9;
        // Of the cells before and after this row that lie between points `j - 1` and `j`.
        let pair = |j: usize| {
            let before = if i > 0 { cell(rows, i, j) } else { ZERO };
            if i + 1 < rows.len() { before + cell(rows, i + 1, j) } else { before }
        };
        let mut row = Vec::new();
        for j in 0..count {
            let mut sum = ZERO;
            if j > 0 {
                sum += pair(j);
            } else if is_ring {
                sum += pair(count - 1);
            }
            if j + 1 < count {
                sum += pair(j + 1);
            } else if is_ring {
                sum += pair(1);
            }
            row.push((sum * 1e3).normalized_or(UP));
        }
        all.push(row);
    }
    all
}
