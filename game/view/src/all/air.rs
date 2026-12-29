//! An experiment: what the air does behind and around the cars, in several ways to choose from.
//!
//! How strong it is behind a car goes by the tow of the physics. The way that the lines bend around the body is made up.

use effects::{Kind, Seen};
use math::{blend, clamp, smooth_step, vec3, Mat3, Mat4, Vec3, FORWARD, LEFT, UP};
use tb_types::{Body, CarInfo, Draw, Ground, LineVertex, Mesh, Road, Segment, SurfaceKind};

use super::camera::Eye;
use super::site::height_of;

/// Which of them are in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// Many hairlines.
    pub threads: bool,
    /// Twice as many, half as thick.
    pub fine: bool,
    /// One layer of hairlines, low above the road.
    pub carpet: bool,
    /// Hairlines only around the outside of the place where the tow works.
    pub edges: bool,
    /// A few wider ones.
    pub ribbons: bool,
    /// Short pieces, all over the place.
    pub streaks: bool,
    pub smoke: bool,
    /// Frames around the place where the tow works.
    pub tunnel: bool,
    /// On the road.
    pub stripes: bool,
    /// Around the body of each car, and not only behind it.
    pub flow: bool,
    /// Behind the player's car too.
    pub own: bool,
    /// Orange where the tow is strong, and blue where it is weak.
    pub colour: bool,
    /// Lines fade out this near to the camera, in m.
    pub near: (f64, f64),
    /// For what moves.
    pub seconds: f64,
}

impl Air {
    /// Such as "threads,stripes".
    pub fn named(names: &str) -> Air {
        let has = |name: &str| names.split(',').any(|word| word == name);
        Air {
            threads: has("threads"),
            fine: has("fine"),
            carpet: has("carpet"),
            edges: has("edges"),
            ribbons: has("ribbons"),
            streaks: has("streaks"),
            smoke: has("smoke"),
            tunnel: has("tunnel"),
            stripes: has("stripes"),
            flow: has("flow"),
            own: has("own"),
            colour: has("colour"),
            near: (2.5, 8.0),
            seconds: 0.0,
        }
    }
}

const COLOUR: [f32; 3] = [0.56, 0.86, 1.0];
const STRONG: [f32; 3] = [1.0, 0.42, 0.06];
/// As in `sim`, in m.
const LENGTH: f64 = 40.0;
/// Nothing of the air is drawn of a car that is further away, in m.
const FAR: f64 = 150.0;
const RISES: usize = 11;

/// By the place along the car in m, of the height and the width.
const TOP: [(f64, f64); 16] = [
    (5.0, 0.0), (3.4, 0.10), (2.7, 0.33), (2.0, 0.62), (1.3, 0.76), (0.8, 0.84), (0.3, 0.95), (-0.1, 1.0), (-0.6, 0.98),
    (-1.3, 0.90), (-2.0, 0.86), (-2.6, 0.80), (-4.5, 0.62), (-9.0, 0.42), (-20.0, 0.22), (-45.0, 0.1),
];
const SIDES: [(f64, f64); 12] = [
    (5.0, 0.0), (3.4, 0.10), (2.7, 0.38), (2.1, 0.80), (1.4, 0.97), (0.0, 1.0), (-1.6, 1.0), (-2.4, 0.95), (-4.5, 0.72),
    (-9.0, 0.48), (-20.0, 0.25), (-45.0, 0.1),
];

fn along(table: &[(f64, f64)], x: f64) -> f64 {
    let Some(next) = table.iter().position(|(at, _)| *at < x) else { return table[table.len() - 1].1 };
    if next == 0 {
        return table[0].1;
    }
    let ((from, a), (to, b)) = (table[next - 1], table[next]);
    blend(a, b, (x - from) / (to - from))
}

/// A car and the air around it. Places are along it, to its left and above the ground.
struct Wake {
    place: Vec3,
    axes: [Vec3; 3],
    tail: f64,
    width: f64,
    height: f64,
    has_wing: bool,
    /// From 0 to 1, by the speed: slow air does nothing that one would notice.
    strength: f64,
    /// How far the road behind the car is above the plane on which the car stands, every 4.5 m from its tail on.
    rises: [f64; RISES],
}

impl Wake {
    fn of(car: &CarInfo, body: &Body) -> Wake {
        let axes = [FORWARD, LEFT, UP].map(|axis| body.orientation.rotate(axis));
        let has_wing = car.width > 1.98;
        Wake {
            place: body.position - axes[2] * car.mass_height,
            axes,
            tail: car.rear.position - 0.5 * (car.length - car.wheelbase()),
            width: car.width,
            height: if car.width > 1.8 { 1.24 } else { 1.05 },
            has_wing,
            strength: smooth_step(12.0, 40.0, body.velocity.length()),
            rises: [0.0; RISES],
        }
    }

    /// Lets it go up and down with the road.
    fn on<R: Road>(mut self, road: &R) -> Wake {
        let mut near = Segment::UNKNOWN;
        for i in 1..RISES {
            let point = self.at(self.tail - 4.5 * i as f64, 0.0, 0.0);
            let ground = road.ground(point, &mut near);
            if ground.point.is_finite() && ground.base.is_finite() && ground.base.z > 0.2 {
                self.rises[i] = height_of(&Ground::even(ground.point, ground.base, ground.surface), point) - point.z;
            }
        }
        self
    }

    fn rise(&self, x: f64) -> f64 {
        let place = clamp((self.tail - x) / 4.5, 0.0, (RISES - 1) as f64);
        let from = (place as usize).min(RISES - 2);
        blend(self.rises[from], self.rises[from + 1], place - from as f64)
    }

    /// `at`, but above the road and not above the car's plane.
    fn over(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.at(x, y, z) + UP * self.rise(x)
    }

    fn at(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.place + self.axes[0] * x + self.axes[1] * y + self.axes[2] * z
    }

    /// The share of the most tow, as `sim` has it.
    fn tow(&self, x: f64, y: f64) -> f64 {
        let behind = self.tail - x;
        self.strength * clamp((behind + 2.0) / 2.0, 0.0, 1.0) * clamp(1.0 - behind / LENGTH, 0.0, 1.0) * clamp(1.5 - y.abs() / self.width, 0.0, 1.0)
    }

    /// Where the air that was at `y` and `z` far ahead is as it passes `x`.
    fn bent(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let (across, up) = (y / (0.5 * self.width), z / self.height);
        let (a, b) = (across * across, up * up);
        let from = (a * a + b * b).sqrt().sqrt().max(0.05);
        let (top, side) = (along(&TOP, x), along(&SIDES, x));
        let share = a / (a + b).max(1e-9);
        let pushed = side * side * share + top * top * (1.0 - share);
        let by = (from * from + pushed).sqrt() / from;
        let past = (-2.0 - x).max(0.0);
        let lifted = if self.has_wing { 0.5 * (1.0 - (-past / 3.5).exp()) * (-from * from).exp() * clamp(1.0 - past / 45.0, 0.0, 1.0) } else { 0.0 };
        (y * by, z * by + lifted)
    }
}

struct Pen<'a> {
    lines: &'a mut Vec<LineVertex>,
    eye: &'a Eye,
    pixels: f64,
    near: (f64, f64),
    has_colours: bool,
}

/// An end of a stroke.
#[derive(Clone, Copy)]
struct Dot {
    place: Vec3,
    /// In m.
    wide: f64,
    solid: f64,
    /// The share of the most tow there.
    tow: f64,
}

impl Pen<'_> {
    /// The backend's lines are one pixel wide, so a wide stroke is several of them side by side.
    fn stroke(&mut self, from: Dot, to: Dot) {
        let (a, b) = (from.place - self.eye.position, to.place - self.eye.position);
        let (near, far) = (a.dot(self.eye.forward), b.dot(self.eye.forward));
        if near.min(far) < 0.15 || from.solid.max(to.solid) < 0.004 {
            return;
        }
        let wide = [(from, near), (to, far)].map(|(dot, depth)| dot.wide * self.pixels / depth);
        let count = clamp(wide[0].max(wide[1]).ceil(), 1.0, 26.0);
        let side = (b - a).cross(a + b).normalized_or(self.eye.up);
        let ends = [(a, near, wide[0], from), (b, far, wide[1], to)].map(|(place, depth, wide, Dot { solid, tow, .. })| {
            let share = if self.has_colours { smooth_step(0.15, 0.75, tow) as f32 } else { 0.0 };
            let colour = [0, 1, 2].map(|i| COLOUR[i] + (STRONG[i] - COLOUR[i]) * share);
            let faded = smooth_step(self.near.0, self.near.1, place.length());
            // What is thinner than a pixel gets paler instead.
            (place, depth / self.pixels * wide.max(1.0), (solid * faded * wide.clamp(0.35, 1.0)) as f32, colour)
        });
        for i in 0..count as usize {
            let off = (i as f64 + 0.5) / count - 0.5;
            for (place, across, solid, [red, green, blue]) in ends {
                let place = place + side * (across * off);
                self.lines.push(LineVertex { position: [place.x as f32, place.y as f32, place.z as f32], colour: [red, green, blue, solid] });
            }
        }
    }

    fn way(&mut self, places: impl Iterator<Item = Dot>) {
        let mut before: Option<Dot> = None;
        for dot in places {
            if let Some(before) = before {
                self.stroke(before, dot);
            }
            before = Some(dot);
        }
    }
}

/// From 0 to 1, always the same for the same number.
fn chance(number: usize, salt: u32) -> f64 {
    let mut bits = (number as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    bits = (bits ^ (bits >> 15)).wrapping_mul(0x2C1B_3C6D);
    bits = (bits ^ (bits >> 12)).wrapping_mul(0x297A_2D39);
    (bits ^ (bits >> 15)) as f64 / u32::MAX as f64
}

/// A slow wave along a line, as if something moved with the air.
fn pulse(x: f64, seconds: f64, number: usize) -> f64 {
    0.72 + 0.28 * (std::f64::consts::TAU * (x / 11.0 + 0.9 * seconds + chance(number, 7))).sin()
}

pub(super) fn lines<R: Road>(air: &Air, car: &CarInfo, own: &Body, others: &[Body], eye: &Eye, pixels: f64, road: &R) -> Vec<LineVertex> {
    let mut lines = Vec::new();
    if *air == (Air { near: air.near, seconds: air.seconds, ..Air::default() }) {
        return lines;
    }
    let mut pen = Pen { lines: &mut lines, eye, pixels, near: air.near, has_colours: air.colour };
    let own = air.own.then_some(own);
    for body in others.iter().chain(own).filter(|body| (body.position - eye.position).length() < FAR) {
        let wake = Wake::of(car, body).on(road);
        if air.threads {
            threads(&mut pen, &wake, air.seconds);
        }
        if air.fine {
            fine(&mut pen, &wake, air.seconds);
        }
        if air.carpet {
            carpet(&mut pen, &wake, air.seconds);
        }
        if air.edges {
            edges(&mut pen, &wake, air.seconds);
        }
        if air.ribbons {
            ribbons(&mut pen, &wake, air.seconds);
        }
        if air.streaks {
            streaks(&mut pen, &wake, air.seconds);
        }
        if air.tunnel {
            tunnel(&mut pen, &wake);
        }
        if air.flow {
            flow(&mut pen, &wake, air.seconds);
        }
    }
    lines
}

/// Every so many m of a line behind a car, closer together where it bends more.
fn steps(from: f64) -> impl Iterator<Item = f64> {
    let near = (0..16).map(move |i| from - 0.4 * i as f64);
    near.chain((0..24).map(move |i| from - 6.4 - 1.45 * i as f64))
}

fn behind(pen: &mut Pen, wake: &Wake, number: usize, (y, z): (f64, f64), (wide, solid): (f64, f64), seconds: f64) {
    let start = wake.tail + 1.0;
    pen.way(steps(start).map(|x| {
        let (y, z) = wake.bent(x, y, z);
        let begins = smooth_step(start, start - 1.6, x);
        Dot { place: wake.over(x, y, z), wide: wide * blend(0.35, 1.0, begins), solid: solid * begins * wake.tow(x, y) * pulse(x, seconds, number), tow: wake.tow(x, y) }
    }));
}

fn threads(pen: &mut Pen, wake: &Wake, seconds: f64) {
    let mut number = 0;
    for z in [0.10, 0.22, 0.36, 0.52, 0.70, 0.90, 1.12] {
        for i in 0..13 {
            number += 1;
            let y = (i as f64 / 6.0 - 1.0) * 1.35 * wake.width + 0.10 * (chance(number, 1) - 0.5);
            behind(pen, wake, number, (y, z + 0.06 * (chance(number, 2) - 0.5)), (0.006, 0.85), seconds);
        }
    }
}

fn fine(pen: &mut Pen, wake: &Wake, seconds: f64) {
    let mut number = 400;
    for row in 0..9 {
        for i in 0..25 {
            number += 1;
            let y = (i as f64 / 12.0 - 1.0) * 1.4 * wake.width + 0.08 * (chance(number, 1) - 0.5);
            let z = 0.08 + 0.13 * row as f64 + 0.08 * (chance(number, 2) - 0.5);
            behind(pen, wake, number, (y, z), (0.003, 0.75), seconds);
        }
    }
}

fn carpet(pen: &mut Pen, wake: &Wake, seconds: f64) {
    let start = wake.tail - 0.1;
    for i in 0..29 {
        let number = 700 + i;
        let y = (i as f64 / 14.0 - 1.0) * 1.42 * wake.width;
        pen.way(steps(start).map(|x| {
            let tow = wake.tow(x, y);
            Dot { place: wake.over(x, y, 0.14), wide: 0.008, solid: 0.95 * smooth_step(start, start - 1.0, x) * tow * pulse(x, seconds, number), tow }
        }));
    }
}

fn edges(pen: &mut Pen, wake: &Wake, seconds: f64) {
    const COUNT: usize = 23;
    let start = wake.tail - 0.1;
    for i in 0..COUNT {
        let angle = std::f64::consts::PI * i as f64 / (COUNT - 1) as f64;
        let round = |value: f64| value.signum() * value.abs().powf(0.6);
        // Where the tow is half as strong as in the middle.
        let (y, z) = (wake.width * round(angle.cos()), 0.05 + 1.45 * round(angle.sin()));
        pen.way(steps(start).map(|x| {
            let tow = wake.tow(x, 0.0);
            Dot { place: wake.over(x, y, z), wide: 0.007, solid: 0.9 * smooth_step(start, start - 2.5, x) * tow * pulse(x, seconds, 800 + i), tow }
        }));
    }
}

fn ribbons(pen: &mut Pen, wake: &Wake, seconds: f64) {
    let half = 0.5 * wake.width;
    let seeds = [
        (-0.75, 0.42), (-0.38, 0.50), (0.0, 0.54), (0.38, 0.50), (0.75, 0.42), (-1.10, 0.16), (1.10, 0.16), (-1.12, 0.62),
        (1.12, 0.62), (-0.45, 0.95), (0.45, 0.95),
    ];
    for (number, (y, z)) in seeds.into_iter().enumerate() {
        behind(pen, wake, number, (y * half, z), (0.030, 0.62), seconds);
    }
}

fn streaks(pen: &mut Pen, wake: &Wake, seconds: f64) {
    const COUNT: usize = 300;
    for number in 0..COUNT {
        let y = (2.0 * chance(number, 1) - 1.0) * 1.45 * wake.width;
        let z = 0.08 + 1.35 * chance(number, 2);
        let past = (chance(number, 3) * LENGTH + 7.0 * seconds) % LENGTH;
        let long = 1.2 + 1.8 * chance(number, 4);
        let (from, to) = (wake.tail - past, wake.tail - past - long);
        let tow = wake.tow(from, y);
        let solid = tow.sqrt() * smooth_step(0.0, 1.5, past);
        let dot = |x: f64, share: f64| {
            let (y, z) = wake.bent(x, y * 0.8, z * 0.8);
            Dot { place: wake.over(x, y, z), wide: 0.022 * blend(0.3, 1.0, share), solid: solid * share, tow }
        };
        let middle = 0.5 * (from + to);
        pen.way([dot(from, 0.0), dot(middle, 1.0), dot(to, 0.0)].into_iter());
    }
}

fn tunnel(pen: &mut Pen, wake: &Wake) {
    const FRAMES: usize = 13;
    const CORNERS: usize = 28;
    // Where the tow is half as strong as in the middle.
    let (half, high) = (wake.width, 1.55);
    let arch = |x: f64, i: usize| {
        let angle = std::f64::consts::PI * i as f64 / CORNERS as f64;
        let round = |value: f64| value.signum() * value.abs().powf(0.55);
        wake.over(x, half * round(angle.cos()), 0.03 + high * round(angle.sin()))
    };
    for frame in 0..FRAMES {
        let past = 1.2 + 3.0 * frame as f64;
        let x = wake.tail - past;
        let solid = 0.80 * wake.tow(x, 0.0);
        pen.way((0..CORNERS + 1).map(|i| Dot { place: arch(x, i), wide: 0.022, solid, tow: wake.tow(x, 0.0) }));
    }
    for i in [0, 5, 14, 23, 28] {
        pen.way((0..28).map(|step| {
            let x = wake.tail - 1.2 - 1.35 * step as f64;
            Dot { place: arch(x, i), wide: 0.010, solid: 0.45 * wake.tow(x, 0.0), tow: wake.tow(x, 0.0) }
        }));
    }
}

/// From ahead of the car, over and beside it, and away behind it.
fn flow(pen: &mut Pen, wake: &Wake, seconds: f64) {
    let half = 0.5 * wake.width;
    let mut number = 100;
    for (z, solid) in [(0.10, 0.65), (0.26, 0.9), (0.42, 0.95), (0.62, 0.8), (0.88, 0.55), (1.18, 0.3)] {
        for i in 0..11 {
            number += 1;
            let y = (i as f64 / 5.0 - 1.0) * 1.35 * half;
            pen.way((0..64).map(|step| {
                let x = 5.2 - 0.22 * step as f64;
                let (y, z) = wake.bent(x, y, z);
                let ends = smooth_step(5.2, 3.6, x) * smooth_step(-8.6, -3.5, x);
                Dot { place: wake.at(x, y, z), wide: 0.008, solid: wake.strength * solid * ends * pulse(x * 2.0, seconds, number), tow: 0.0 }
            }));
        }
    }
}

/// Pieces of smoke along a few lines, as in a wind tunnel.
pub(super) fn smoke(air: &Air, car: &CarInfo, own: &Body, others: &[Body], eye: Vec3) -> Vec<Seen> {
    let mut puffs = Vec::new();
    if !air.smoke {
        return puffs;
    }
    let own = air.own.then_some(own);
    for body in others.iter().chain(own) {
        let wake = Wake::of(car, body);
        let half = 0.5 * wake.width;
        for (number, (y, z)) in [(-0.8, 0.30), (-0.4, 0.46), (0.0, 0.52), (0.4, 0.46), (0.8, 0.30), (-1.15, 0.22), (1.15, 0.22)].into_iter().enumerate() {
            let mut past = 0.1;
            while past < 24.0 {
                let radius = 0.05 + 0.012 * past;
                let x = wake.tail - past;
                let (y, z) = wake.bent(x, y * half, z);
                let middle = wake.at(x, y, z);
                puffs.push(Seen {
                    kind: Kind::Smoke,
                    middle,
                    radius,
                    thick: 0.34 * smooth_step(4.0, 10.0, (middle - eye).length()) * wake.tow(x, y) * smooth_step(24.0, 12.0, past) * pulse(x, air.seconds, number),
                    ground: wake.at(x, y, 0.0).z,
                    chance: chance(number * 1000 + (past * 10.0) as usize, 3),
                });
                past += 0.9 * radius;
            }
        }
    }
    puffs
}

/// On the road, pointing where the car drives. They go up and down with it, and aren't on grass and gravel.
pub(super) fn stripes<R: Road>(mesh: Mesh, air: &Air, car: &CarInfo, own: &Body, others: &[Body], eye: Vec3, road: &R) -> Vec<Draw> {
    let mut draws = Vec::new();
    if !air.stripes {
        return draws;
    }
    let own = air.own.then_some(own);
    for body in others.iter().chain(own).filter(|body| (body.position - eye).length() < FAR) {
        let wake = Wake::of(car, body);
        let lane = wake.width / 4.0;
        let mut near = Segment::UNKNOWN;
        for row in 0..25 {
            let past = 0.4 + 1.6 * row as f64;
            for i in -6..6 {
                let y = (i as f64 + 0.5) * lane;
                let solid = 0.5 * wake.tow(wake.tail - past, y);
                if solid < 0.01 {
                    continue;
                }
                let point = wake.at(wake.tail - past - 0.45 * y.abs(), y, 0.0);
                let ground = road.ground(point, &mut near);
                let is_soft = matches!(ground.surface.kind, SurfaceKind::Grass | SurfaceKind::Gravel);
                if is_soft || !ground.point.is_finite() || !ground.base.is_finite() || ground.base.z < 0.2 {
                    continue;
                }
                let normal = ground.base;
                let height = height_of(&Ground::even(ground.point, normal, ground.surface), point);
                let lean = if y > 0.0 { -0.45 } else { 0.45 };
                let flat = |way: Vec3| way - normal * way.dot(normal);
                let axes = Mat3 { x: flat(wake.axes[0]) * 0.7, y: flat(wake.axes[1] + wake.axes[0] * lean) * lane, z: normal };
                let place = vec3(point.x, point.y, height) + normal * 0.015 - eye;
                let [red, green, blue] = COLOUR;
                draws.push(Draw { flags: Draw::GHOST, ..Draw::new(mesh, Mat4::of(&axes, place).to_f32(), [red, green, blue, solid as f32]) });
            }
        }
    }
    draws
}
