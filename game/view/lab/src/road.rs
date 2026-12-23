//! A closed road for the pictures, made here and unlike any track file: hills of up to 6%, corners banked by up to 6
//! degrees, kerbs, walls, trees and stands. It answers as a `Road` too, so that the simulated car drives on it.

use math::{clamp, smooth_step, vec3, Spline, Vec3, UP, ZERO};
use tb_types::{Barrier, Finish, Ground, Material, Road, Segment, Shape, Surface, SurfaceKind, TrackPoint};

/// Between two places where the road is known, in m.
const STEP: f64 = 2.0;
/// Half the asphalt's width, and the outer edges of the kerbs and of what follows the road's banking.
pub const EDGE: f64 = 6.5;
const KERB: f64 = 7.7;
const KERB_HEIGHT: f64 = 0.05;
pub const WALL: f64 = 14.0;
const WALL_HEIGHT: f64 = 1.1;
const FIELD: f64 = 70.0;
/// Of a piece of the picture.
const LENGTH: f64 = 40.0;

#[derive(Clone, Copy)]
pub struct Frame {
    pub position: Vec3,
    pub forward: Vec3,
    /// Level.
    pub left: Vec3,
    /// Along the banked surface.
    pub across: Vec3,
    pub curvature: f64,
}

pub struct HillRoad {
    frames: Vec<Frame>,
    pub length: f64,
}

pub struct Part {
    pub origin: Vec3,
    pub radius: f64,
    pub casts: bool,
    pub shape: Shape,
}

impl HillRoad {
    pub fn new() -> Option<HillRoad> {
        let points: Vec<Vec3> = (0..48)
            .map(|i| {
                let angle = -2.0 * std::f64::consts::PI * i as f64 / 48.0;
                let far = 706.0 + 113.0 * (3.0 * angle).sin() + 57.0 * (7.0 * angle).sin();
                vec3(far * angle.cos(), 0.8 * far * angle.sin(), 10.7 * (3.0 * angle + 0.5).sin() + 3.6 * (7.0 * angle).sin())
            })
            .collect();
        let line = Spline::new(&points, true)?;
        let count = (line.length() / STEP) as usize;
        let frames = (0..count)
            .map(|i| {
                let along = line.at(line.length() * i as f64 / count as f64);
                let left = UP.cross(along.direction).normalized_or(UP);
                let curvature = along.bend.dot(left);
                let bank = clamp(-9.0 * curvature, -0.105, 0.105);
                Frame { position: along.position, forward: along.direction, left, across: left * bank.cos() + UP * bank.sin(), curvature }
            })
            .collect();
        Some(HillRoad { frames, length: line.length() })
    }

    pub fn frame(&self, distance: f64) -> Frame {
        let count = self.frames.len();
        self.frames[((distance / self.length).rem_euclid(1.0) * count as f64) as usize % count]
    }

    fn has_kerb(&self, frame: &Frame) -> bool {
        frame.curvature.abs() > 0.005
    }

    /// The surface at an offset, and how much it climbs to the left there against the frame's own directions.
    fn spot(&self, frame: &Frame, offset: f64) -> Vec3 {
        let banked = clamp(offset, -KERB - 2.0, KERB + 2.0);
        let kerb = if self.has_kerb(frame) { KERB_HEIGHT * ridge(offset.abs()) } else { 0.0 };
        frame.position + frame.across * banked + frame.left * (offset - banked) + UP * kerb
    }

    fn nearest(&self, point: Vec3, near: &mut Segment) -> usize {
        let count = self.frames.len();
        let away = |i: usize| {
            let gap = point - self.frames[i].position;
            gap.x * gap.x + gap.y * gap.y
        };
        let mut best = 0;
        if *near == Segment::UNKNOWN {
            for i in 0..count {
                if away(i) < away(best) {
                    best = i;
                }
            }
        } else {
            best = near.0 as usize % count;
            for _ in 0..64 {
                let (before, after) = ((best + count - 1) % count, (best + 1) % count);
                let next = if away(before) < away(after) { before } else { after };
                if away(next) >= away(best) {
                    break;
                }
                best = next;
            }
        }
        *near = Segment(best as u32);
        best
    }

    /// What there is to see, in pieces.
    pub fn parts(&self) -> Vec<Part> {
        let count = (self.length / LENGTH) as usize;
        let mut parts = Vec::new();
        for i in 0..count {
            let from = self.length * i as f64 / count as f64;
            let to = self.length * (i + 1) as f64 / count as f64;
            parts.push(self.ground_part(from, to));
            parts.push(self.side_part(from, to, i));
        }
        parts
    }

    fn ground_part(&self, from: f64, to: f64) -> Part {
        let mut paint = Paint::new(self.frame(0.5 * (from + to)).position);
        const ROWS: usize = 10;
        let grass = [[0.060, 0.115, 0.028], [0.072, 0.130, 0.034]];
        // Offsets and colours, from the right to the left. Kerbs and stripes change along the way.
        let edges = [
            -FIELD, -30.0, -WALL, -KERB - 2.0, -KERB, -EDGE, -EDGE + 0.15, -EDGE + 0.30, -2.2, 2.2, EDGE - 0.30, EDGE - 0.15, EDGE, KERB,
            KERB + 2.0, WALL, 30.0, FIELD,
        ];
        for row in 0..ROWS {
            let at = |row: usize| self.frame(from + (to - from) * row as f64 / ROWS as f64 + 1e-6);
            let (a, b) = (at(row), at(row + 1));
            for k in 1..edges.len() {
                let (right, left) = (edges[k - 1], edges[k]);
                let middle = 0.5 * (left + right).abs();
                let (material, colour) = if middle < EDGE - 0.30 {
                    (Material::Asphalt, if middle < 2.2 { [0.125, 0.128, 0.134] } else { [0.150, 0.153, 0.158] })
                } else if middle < EDGE - 0.15 {
                    (Material::Line, [0.72, 0.72, 0.70])
                } else if middle < EDGE {
                    (Material::Asphalt, [0.150, 0.153, 0.158])
                } else if middle < KERB && self.has_kerb(&a) {
                    (Material::Kerb, if row % 2 == 0 { [0.62, 0.035, 0.030] } else { [0.72, 0.72, 0.70] })
                } else if middle < WALL && middle > KERB && a.curvature.abs() > 0.008 {
                    (Material::Gravel, [0.36, 0.31, 0.23])
                } else {
                    (Material::Grass, grass[row / 5 % 2])
                };
                paint.quad([self.spot(&a, right), self.spot(&b, right), self.spot(&b, left), self.spot(&a, left)], UP, Finish::new(material, colour));
            }
        }
        paint.finish(false)
    }

    fn side_part(&self, from: f64, to: f64, number: usize) -> Part {
        let mut paint = Paint::new(self.frame(0.5 * (from + to)).position);
        const ROWS: usize = 5;
        for row in 0..ROWS {
            let at = |row: usize| self.frame(from + (to - from) * row as f64 / ROWS as f64 + 1e-6);
            let (a, b) = (at(row), at(row + 1));
            for side in [-1.0, 1.0] {
                let foot = [self.spot(&a, side * WALL), self.spot(&b, side * WALL)];
                let back = [self.spot(&a, side * (WALL + 0.4)), self.spot(&b, side * (WALL + 0.4))];
                let up = UP * WALL_HEIGHT;
                let finish = Finish::new(Material::Concrete, if (row + number) % 6 == 0 { [0.62, 0.05, 0.04] } else { [0.52, 0.53, 0.55] });
                paint.quad([foot[0], foot[1], foot[1] + up, foot[0] + up], a.left * -side, finish);
                paint.quad([foot[0] + up, foot[1] + up, back[1] + up, back[0] + up], UP, finish);
            }
        }
        let start = self.frame(from);
        if number % 27 < 3 {
            // A grandstand: a slope with rows of people, and a roof.
            let end = self.frame(to - 3.0);
            for row in 0..9 {
                let (low, high) = (row as f64, row as f64 + 1.0);
                let corner = |f: &Frame, step: f64, height: f64| self.spot(f, 20.0 + 1.2 * step) + UP * (1.5 + 0.8 * height);
                let people = Finish::new(Material::Plain, [[0.30, 0.32, 0.36], [0.55, 0.20, 0.10], [0.10, 0.20, 0.45]][row % 3]);
                paint.quad([corner(&start, low, low), corner(&end, low, low), corner(&end, low, high), corner(&start, low, high)], start.left * -1.0, people);
                paint.quad([corner(&start, low, high), corner(&end, low, high), corner(&end, high, high), corner(&start, high, high)], UP, Finish::new(Material::Concrete, [0.35, 0.36, 0.38]));
            }
            let roof = |f: &Frame, offset: f64| self.spot(f, offset) + UP * 12.0;
            paint.quad([roof(&start, 19.0), roof(&end, 19.0), roof(&end, 33.0), roof(&start, 33.0)], UP, Finish::new(Material::Steel, [0.75, 0.76, 0.78]));
        }
        for tree in 0..26 {
            let seed = (number * 26 + tree) as f64;
            let random = |k: f64| ((seed * 12.9898 + k * 78.233).sin() * 43758.5453).rem_euclid(1.0);
            let side = if tree % 2 == 0 { 1.0 } else { -1.0 };
            let foot = self.spot(&self.frame(from + (to - from) * random(1.0)), side * (36.0 + 28.0 * random(2.0)));
            let green = 0.7 + 0.6 * random(4.0);
            paint.tree(foot, 8.0 + 8.0 * random(3.0), Finish::new(Material::Leaves, [0.028, 0.068, 0.022]).times(green));
        }
        paint.finish(true)
    }
}

/// From 0 at the inner edge of the kerb to 1 at its outer edge, and down again behind it.
fn ridge(offset: f64) -> f64 {
    clamp((offset - EDGE) / (KERB - EDGE), 0.0, 1.0) * (1.0 - smooth_step(KERB, KERB + 0.4, offset))
}

impl Road for HillRoad {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let frame = &self.frames[self.nearest(point, near)];
        let gap = point - frame.position;
        let offset = gap.dot(frame.left);
        // The road between two frames is as steep as at the nearer one.
        let along = frame.forward * gap.dot(vec3(frame.forward.x, frame.forward.y, 0.0));
        let slope = self.spot(frame, offset + 0.01) - self.spot(frame, offset - 0.01);
        let kind = if offset.abs() < EDGE {
            SurfaceKind::Asphalt
        } else if offset.abs() < KERB && self.has_kerb(frame) {
            SurfaceKind::Kerb
        } else if offset.abs() < WALL && frame.curvature.abs() > 0.008 {
            SurfaceKind::Gravel
        } else {
            SurfaceKind::Grass
        };
        let surface = match kind {
            SurfaceKind::Grass | SurfaceKind::Gravel => Surface { kind, grip: 0.5, rolling_resistance: 0.08 },
            _ => Surface { kind, ..Surface::ASPHALT },
        };
        Ground { point: self.spot(frame, offset) + along, normal: frame.forward.cross(slope).normalized_or(UP), surface }
    }

    fn barrier(&self, point: Vec3, near: &mut Segment) -> Option<Barrier> {
        let frame = &self.frames[self.nearest(point, near)];
        let offset = (point - frame.position).dot(frame.left);
        let side = if offset < 0.0 { -1.0 } else { 1.0 };
        let depth = offset.abs() - WALL;
        if depth.abs() > 4.0 {
            return None;
        }
        Some(Barrier { point: point - frame.left * (side * depth), normal: frame.left * -side, depth })
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        let i = self.nearest(point, near);
        let offset = (point - self.frames[i].position).dot(self.frames[i].left);
        Some(TrackPoint { distance: i as f64 * self.length / self.frames.len() as f64, offset })
    }
}

/// Flat faces round an origin.
struct Paint {
    origin: Vec3,
    radius: f64,
    shape: Shape,
}

impl Paint {
    fn new(origin: Vec3) -> Paint {
        Paint { origin, radius: 0.0, shape: Shape { vertices: Vec::new(), indices: Vec::new() } }
    }

    fn corner(&mut self, place: Vec3, normal: Vec3, finish: Finish) -> u32 {
        let p = place - self.origin;
        self.radius = self.radius.max(p.length());
        self.shape.vertices.push(finish.vertex(p, normal));
        self.shape.vertices.len() as u32 - 1
    }

    /// `out` is roughly the side that it is seen from.
    fn quad(&mut self, corners: [Vec3; 4], out: Vec3, finish: Finish) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b).normalized_or(out);
        let normal = if normal.dot(out) < 0.0 { -normal } else { normal };
        let [i, j, k, l] = [a, b, c, d].map(|corner| self.corner(corner, normal, finish));
        self.shape.indices.extend([i, j, k, i, k, l]);
    }

    /// Two cones on a trunk.
    fn tree(&mut self, foot: Vec3, height: f64, finish: Finish) {
        const SIDES: usize = 7;
        for (low, high, far) in [(0.0, 0.25, 0.02), (0.14, 0.72, 0.20), (0.42, 1.0, 0.14)] {
            for i in 0..SIDES {
                let out = |i: usize| {
                    let angle = 2.0 * std::f64::consts::PI * i as f64 / SIDES as f64;
                    vec3(angle.cos(), angle.sin(), 0.0)
                };
                let (a, b) = (out(i), out(i + 1));
                let normal = (a + b + UP * 0.7).normalized_or(UP);
                let finish = if far < 0.05 { Finish::new(Material::Plain, [0.07, 0.045, 0.03]) } else { finish };
                let foot = foot + UP * (low * height);
                let i = self.corner(foot + a * (far * height), normal, finish.times(0.6));
                let j = self.corner(foot + b * (far * height), normal, finish.times(0.6));
                let k = self.corner(foot + UP * ((high - low) * height), normal, finish);
                self.shape.indices.extend([i, j, k]);
            }
        }
    }

    fn finish(self, casts: bool) -> Part {
        Part { origin: self.origin, radius: self.radius, casts, shape: self.shape }
    }
}

/// Steers along the road and keeps to a speed that the corners allow.
pub fn driven(road: &HillRoad, position: Vec3, forward: Vec3, speed: f64, near: &mut Segment, wish: f64, lane: f64) -> (f64, f64, f64) {
    let here = road.place(position, near).map_or(0.0, |place| place.distance);
    let sight = 6.0 + 0.45 * speed;
    let ahead = road.frame(here + sight);
    let target = ahead.position + ahead.across * lane - position;
    let left = UP.cross(forward).normalized_or(ZERO);
    let angle = target.dot(left).atan2(target.dot(forward));
    let steer = (2.0 * 2.35 * angle.sin() / target.length().max(1.0)).atan();
    let error = wish - speed;
    (clamp(steer / 0.5585 * (1.0 + speed * speed / 900.0), -1.0, 1.0), clamp(0.25 + 0.3 * error, 0.0, 1.0), clamp(-0.12 * error, 0.0, 0.6))
}
