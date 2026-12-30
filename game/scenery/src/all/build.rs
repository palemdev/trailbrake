//! Puts a mesh together, in the world's axes, and moves it to an origin of its own in the end.

use super::parts::{Old, Part, When};
use super::Piece;
use super::sea::Shore;
use math::{UP, Vec3, ZERO, vec3};
use tb_types::{Draw, Finish, Material, Shape, Vertex};

/// A finish with what lies on it, for the ground.
#[derive(Clone, Copy)]
pub(super) struct Coat {
    pub finish: Finish,
    /// `Vertex::place`.
    pub place: [f64; 2],
    /// `Vertex::under`. The material has to be the same at all corners of a face.
    pub over: (Material, f64),
}

impl Coat {
    pub fn plain(finish: Finish) -> Coat {
        Coat { finish, place: [0.0; 2], over: (Material::Plain, 0.0) }
    }
}

/// Shade at the foot of things: so far from it in m, and how much of the light is gone there.
pub(super) const SHADE: [(f64, f64); 3] = [(0.0, 0.50), (0.28, 0.20), (0.85, 0.0)];

pub(super) struct Builder {
    points: Vec<Vec3>,
    /// Their positions are filled in at the end.
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    /// See `Piece`.
    runs: Vec<(usize, u16)>,
    old: Vec<Old>,
    /// Of what comes next.
    part: u16,
    /// Of whose walls it is about.
    house: Option<Here>,
}

/// A house: its number, what it is, and the ways out of its front and to the right.
#[derive(Clone, Copy)]
pub(super) struct Here {
    pub number: usize,
    pub kind: &'static str,
    pub out: Vec3,
    pub right: Vec3,
    /// Whether one can see its front, right side, back and left side from the road. Only the windows and doors there may be replaced.
    pub seen: [bool; 4],
}

impl Here {
    /// One that stands by itself, so that one may see it from everywhere. Whoever looks at its front has its left on the right.
    pub fn alone(number: usize, kind: &'static str, ahead: Vec3, left: Vec3) -> Here {
        Here { number, kind, out: ahead, right: left, seen: [true; 4] }
    }

    /// Of its four sides the one that looks that way most: 0 the front, 1 the right, 2 the back, 3 the left.
    fn side(&self, out: Vec3) -> u8 {
        let (ahead, right) = (out.dot(self.out), out.dot(self.right));
        if ahead.abs() >= right.abs() { if ahead > 0.0 { 0 } else { 2 } } else if right > 0.0 { 1 } else { 3 }
    }
}

impl Builder {
    pub fn new() -> Builder {
        Builder { points: Vec::new(), vertices: Vec::new(), indices: Vec::new(), runs: Vec::new(), old: Vec::new(), part: 0, house: None }
    }

    /// What comes next belongs to this house, or to none.
    pub fn at_house(&mut self, house: Option<Here>) {
        self.house = house;
    }

    /// What `make` adds is this `Part`, which kits may replace. Within another part it belongs to that one.
    pub fn as_part(&mut self, part: u16, make: impl FnOnce(&mut Builder)) {
        if self.part != 0 {
            return make(self);
        }
        self.end_run();
        self.part = part;
        make(self);
        self.end_run();
        self.part = 0;
    }

    /// The same for something on a wall, with a note of it. `place` takes how far to the right, up and out of the wall, and the
    /// middle of its lower edge is at `foot`. Windows and doors only count on a side of a house that one can see from the road: see `Sight`.
    /// What is made of something of the same part, such as a window of its panes and shutters, is noted once, as a whole.
    pub fn on_wall(&mut self, (part, kind): (u16, &'static str), place: &impl Fn(f64, f64, f64) -> Vec3, foot: [f64; 2], size: [f64; 3], colour: Option<[f64; 3]>, make: impl FnOnce(&mut Builder)) {
        let at = place(foot[0], foot[1], 0.0);
        let out = (place(foot[0], foot[1], 1.0) - at).normalized_or(UP);
        if self.part == part || part == Part::WINDOWS && !self.house.is_some_and(|house| house.seen[house.side(out) as usize]) {
            return make(self);
        }
        self.as_part(part, |builder| {
            builder.note((part, kind), at, out, size, colour);
            make(builder);
        });
    }

    /// A window within another part: a kit takes its place together with that part, or alone.
    pub fn window_within(&mut self, kind: &'static str, place: &impl Fn(f64, f64, f64) -> Vec3, foot: [f64; 2], size: [f64; 3], make: impl FnOnce(&mut Builder)) {
        let whole = self.part;
        self.end_run();
        self.part = Part::WINDOWS;
        let at = place(foot[0], foot[1], 0.0);
        self.note((Part::WINDOWS, kind), at, (place(foot[0], foot[1], 1.0) - at).normalized_or(UP), size, None);
        self.part = whole | Part::WINDOWS;
        make(self);
        self.end_run();
        self.part = whole;
    }

    fn end_run(&mut self) {
        let (from, part) = self.runs.last().copied().unwrap_or((0, 0));
        if from == self.indices.len() {
            return;
        }
        if part == self.part && !self.runs.is_empty() {
            self.runs.pop();
        }
        self.runs.push((self.indices.len(), self.part));
    }

    /// Between two plants of a row: `across` is to its side.
    pub fn note_vine(&mut self, foot: Vec3, across: Vec3, size: [f64; 3]) {
        self.old.push(Old { part: Part::VINES, kind: "vine", foot, out: across, size, colour: None, house: None, building: "" });
    }

    /// All that it has so far, and that is of no part yet, is of this one.
    pub fn mark(&mut self, part: u16) {
        self.end_run();
        for run in self.runs.iter_mut().filter(|run| run.1 == 0) {
            run.1 = part;
        }
    }

    /// A house as a whole, which is of no part. Its size is up to the eaves.
    pub fn note_house(&mut self, foot: Vec3, house: Here, size: [f64; 3]) {
        self.old.push(Old { part: 0, kind: house.kind, foot, out: house.out, size, colour: None, house: Some((house.number, 0)), building: house.kind });
    }

    /// For whoever makes the kits: such a thing stands here, as `Old` says. It doesn't count within another part.
    pub fn note(&mut self, (part, kind): (u16, &'static str), foot: Vec3, out: Vec3, size: [f64; 3], colour: Option<[f64; 3]>) {
        if self.part == part {
            let house = self.house.map(|house| (house.number, house.side(out)));
            let building = self.house.map_or("", |house| house.kind);
            self.old.push(Old { part, kind, foot, out, size, colour, house, building });
        }
    }

    pub fn vertex(&mut self, point: Vec3, normal: Vec3, finish: Finish) -> u32 {
        self.coated(point, normal, Coat::plain(finish))
    }

    pub fn coated(&mut self, point: Vec3, normal: Vec3, coat: Coat) -> u32 {
        let index = self.points.len() as u32;
        self.points.push(point);
        let vertex = coat.finish.vertex(ZERO, normal).placed(coat.place);
        // Plain is nothing, and a scan may be in its place.
        self.vertices.push(if coat.over.0 == Material::Plain { vertex } else { vertex.under(coat.over.0, coat.over.1) });
        index
    }

    /// For `finish_sheet`: `place` is on this layer of the sheets.
    pub fn on_sheet(&mut self, point: Vec3, normal: Vec3, finish: Finish, layer: u32, place: [f64; 2]) -> u32 {
        let index = self.vertex(point, normal, finish);
        let vertex = &mut self.vertices[index as usize];
        *vertex = vertex.on_sheet(layer, place);
        index
    }

    /// Where a vertex is on its material.
    pub fn place(&mut self, vertex: u32, place: [f64; 2]) {
        let vertex = &mut self.vertices[vertex as usize];
        *vertex = vertex.placed(place);
    }

    pub fn vertices(&self) -> usize {
        self.vertices.len()
    }

    /// How bright and how warm those of `Material::Lantern` shine that came after so many others.
    pub fn kindle(&mut self, first: usize, light: [f64; 2]) {
        for vertex in &mut self.vertices[first..] {
            if vertex.surface & 0xff == Material::Lantern as u32 {
                *vertex = vertex.placed(light);
            }
        }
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
    pub fn face(&mut self, corners: &[Vec3], finish: Finish) {
        if corners.len() < 3 {
            return;
        }
        let last = corners[corners.len() - 1];
        let normal = (corners[1] - corners[0]).cross(last - corners[0]).normalized_or(UP);
        let first = self.vertex(corners[0], normal, finish);
        for corner in &corners[1..] {
            self.vertex(*corner, normal, finish);
        }
        for i in 2..corners.len() as u32 {
            self.triangle(first, first + i - 1, first + i);
        }
    }

    /// The same, with each corner's place on its material.
    pub fn face_at(&mut self, corners: &[Vec3], places: &[[f64; 2]], finish: Finish) {
        let first = self.vertices.len();
        self.face(corners, finish);
        for (vertex, &place) in self.vertices[first..].iter_mut().zip(places) {
            *vertex = vertex.placed(place);
        }
    }

    /// A box without its bottom, from the middle of the bottom. `ahead` and `left` are half its length and width.
    pub fn block(&mut self, middle: Vec3, ahead: Vec3, left: Vec3, height: f64, finish: Finish) {
        let up = vec3(0.0, 0.0, height);
        let low = [middle + ahead + left, middle - ahead + left, middle - ahead - left, middle + ahead - left];
        for i in 0..4 {
            let (a, b) = (low[i], low[(i + 1) % 4]);
            self.face(&[a, b, b + up, a + up], finish);
        }
        self.face(&[low[0] + up, low[1] + up, low[2] + up, low[3] + up], finish);
    }

    /// A box from one point to another, `thick` on both sides of the line between them. Its ends are open.
    pub fn bar(&mut self, from: Vec3, to: Vec3, thick: f64, finish: Finish) {
        let along = (to - from).normalized_or(UP);
        let side = if along.z.abs() > 0.9 { vec3(1.0, 0.0, 0.0) } else { UP };
        let across = side.cross(along).normalized_or(UP) * thick;
        let up = along.cross(across);
        let around = [across + up, up - across, ZERO - across - up, across - up];
        for i in 0..4 {
            let (a, b) = (around[i], around[(i + 1) % 4]);
            self.face(&[from + a, to + a, to + b, from + b], finish);
        }
    }

    /// Soft shade `above` the ground in m, for `finish_net`: more than the ground's own mesh may be too high there. The rows go away from the foot of something, each with the two ends of
    /// one of `SHADE`. Seen from above, the first end is on the left of the way out.
    pub fn shade(&mut self, rows: [[Vec3; 2]; SHADE.len()], above: f64) {
        let mut last: Option<[u32; 2]> = None;
        for (ends, (_, dark)) in rows.into_iter().zip(SHADE) {
            let finish = Finish::new(Material::Plain, [0.0; 3]).seeing(1.0 - dark);
            let next = ends.map(|end| self.vertex(end + UP * above, UP, finish));
            if let Some([a, b]) = last {
                self.quad(b, next[1], next[0], a);
            }
            last = Some(next);
        }
    }

    /// Leaves out what lies beyond any of the shores. A triangle that goes over one ends there.
    pub fn cut(&mut self, shores: &[Shore]) {
        for shore in shores {
            let beyond: Vec<f64> = self.points.iter().map(|&point| shore.beyond(point.x, point.y)).collect();
            if beyond.iter().all(|&beyond| beyond <= 0.0) {
                continue;
            }
            let old = std::mem::take(&mut self.indices);
            for corners in old.chunks_exact(3) {
                // Around the triangle: each corner on land, and where a side crosses the shore.
                let mut kept: Vec<u32> = Vec::new();
                for i in 0..3 {
                    let (a, b) = (corners[i] as usize, corners[(i + 1) % 3] as usize);
                    if beyond[a] <= 0.0 {
                        kept.push(a as u32);
                    }
                    if (beyond[a] <= 0.0) != (beyond[b] <= 0.0) {
                        kept.push(self.between(a, b, beyond[a] / (beyond[a] - beyond[b])));
                    }
                }
                for i in 2..kept.len() {
                    self.triangle(kept[0], kept[i - 1], kept[i]);
                }
            }
            self.drop_unused();
        }
    }

    /// For the sea: the larger part of `Vertex::place` is how far out from the shores a place is in m, below 0 on land. A triangle
    /// has room for two shores, so each gets corners of its own, and the two that matter most between them.
    pub fn from_shores(&mut self, shores: &[Shore]) {
        let old = std::mem::take(&mut self.indices);
        let (mut points, mut vertices) = (Vec::new(), Vec::new());
        for corners in old.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.points[corners[i] as usize]);
            let mut nearest = vec![0; shores.len()];
            const PARTS: usize = 24;
            for i in 0..=PARTS {
                for j in 0..=PARTS - i {
                    let at = a + (b - a) * (i as f64 / PARTS as f64) + (c - a) * (j as f64 / PARTS as f64);
                    let beyond = |shore: usize| shores[shore].beyond(at.x, at.y);
                    if let Some(most) = (0..shores.len()).max_by(|&one, &other| beyond(one).total_cmp(&beyond(other))) {
                        // One that is out at sea counts before all on land, and one near a shore before those far out.
                        nearest[most] += if beyond(most) > 0.0 { 1_000 + (100_000.0 / (10.0 + beyond(most))) as u64 } else { 1 };
                    }
                }
            }
            let mut order: Vec<usize> = (0..shores.len()).collect();
            order.sort_by_key(|&shore| std::cmp::Reverse(nearest[shore]));
            let (first, second) = (order[0], if order.len() > 1 { order[1] } else { order[0] });
            for &corner in corners {
                let point = self.points[corner as usize];
                let place = [first, second].map(|shore| shores[shore].beyond(point.x, point.y));
                self.indices.push(points.len() as u32);
                points.push(point);
                vertices.push(self.vertices[corner as usize].placed(place));
            }
        }
        (self.points, self.vertices) = (points, vertices);
    }

    /// Vertices without a triangle would make the piece larger than it looks.
    fn drop_unused(&mut self) {
        let mut places = vec![u32::MAX; self.points.len()];
        let (mut points, mut vertices) = (Vec::new(), Vec::new());
        for index in &mut self.indices {
            let old = *index as usize;
            if places[old] == u32::MAX {
                places[old] = points.len() as u32;
                points.push(self.points[old]);
                vertices.push(self.vertices[old]);
            }
            *index = places[old];
        }
        (self.points, self.vertices) = (points, vertices);
    }

    /// A new vertex at this share of the way from one to another.
    fn between(&mut self, a: usize, b: usize, share: f64) -> u32 {
        let mix = |a: f32, b: f32| (a as f64 + (b as f64 - a as f64) * share) as f32;
        let (from, to) = (self.vertices[a], self.vertices[b]);
        let mut vertex = if share < 0.5 { from } else { to };
        for i in 0..3 {
            vertex.colour[i] = mix(from.colour[i], to.colour[i]);
        }
        for i in 0..2 {
            vertex.place[i] = mix(from.place[i], to.place[i]);
        }
        let index = self.points.len() as u32;
        self.points.push(self.points[a] + (self.points[b] - self.points[a]) * share);
        self.vertices.push(vertex);
        index
    }

    /// Adds it to `pieces`, unless it is empty.
    pub fn finish(self, pieces: &mut Vec<Piece>) {
        self.finish_as(true, 0, pieces);
    }

    /// The same for what lies flat on the ground and throws no shadow.
    pub fn finish_flat(self, pieces: &mut Vec<Piece>) {
        self.finish_as(false, 0, pieces);
    }

    /// The same for what is on a sheet, which has holes.
    pub fn finish_sheet(self, pieces: &mut Vec<Piece>) {
        self.finish_as(false, Draw::LEAVES, pieces);
    }

    /// The same for a net of wire, and for shade.
    pub fn finish_net(self, pieces: &mut Vec<Piece>) {
        self.finish_as(false, Draw::GLASS, pieces);
    }

    /// The same for what is only there where photographs lie on walls, in the place of what is `Part::PLAIN`.
    pub fn finish_photo(self, casts: bool, pieces: &mut Vec<Piece>) {
        let from = pieces.len();
        self.finish_as(casts, 0, pieces);
        for piece in pieces.iter_mut().skip(from) {
            piece.when = When::New;
        }
    }

    /// The same for what glows in the dark in place of a lamp that kits replace. It is of no part, or it would go with that lamp.
    pub fn finish_dark(self, pieces: &mut Vec<Piece>) {
        let from = pieces.len();
        self.finish_as(false, 0, pieces);
        for piece in pieces.iter_mut().skip(from) {
            piece.when = When::Dark;
        }
    }

    fn finish_as(mut self, casts: bool, flags: u32, pieces: &mut Vec<Piece>) {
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
        let mut level: f64 = 1.0;
        for corners in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.points[corners[i] as usize]);
            let across = (b - a).cross(c - a);
            // A triangle without an area hides nothing.
            if across.length() > 0.0 {
                level = level.min(across.z.abs() / across.length());
            }
        }
        self.end_run();
        pieces.push(Piece { origin, radius, level, casts, flags, runs: self.runs, old: self.old, when: When::Always, shape: Shape { vertices: self.vertices, indices: self.indices } });
    }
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
