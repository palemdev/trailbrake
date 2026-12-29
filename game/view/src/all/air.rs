//! The slipstream behind the other cars, for whoever wants to see it: fine lines in the air, and stripes on the road.
//!
//! How strong it is goes by the tow of the physics. The way that the lines bend around the body is made up.

use std::f64::consts::TAU;

use day::Day;
use math::{blend, clamp, smooth_step, vec3, Mat3, Mat4, Vec3, UP};
use tb_types::{Body, CarInfo, Draw, Ground, LineVertex, Mesh, Road, Segment, SurfaceKind, Weather};

use super::camera::Eye;
use super::site::height_of;

/// What the picture shows of the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub has_lines: bool,
    pub has_stripes: bool,
}

/// As `tow` in `sim` has them, in m. A test of `content` compares the two.
const LENGTH: f64 = 40.0;
const START: f64 = 2.0;

/// Pale blue, which nothing else on the road has.
const COLOUR: [f32; 3] = [0.56, 0.86, 1.0];
/// Only the nearest cars that have it in front of the camera show it, and none that is further away than this in m.
const MOST: usize = 5;
const FAR: f64 = 150.0;
/// Slow air does nothing that one would notice. In m/s, where it begins to show and where it does fully.
const SLOW: f64 = 12.0;
const FAST: f64 = 40.0;
/// The backend takes twice as many, and no picture at all with more.
const MOST_VERTICES: usize = 1 << 19;
/// Lines fade out as they come near to the camera, in m.
const NEAR: (f64, f64) = (2.5, 8.0);

/// How wide a line is in m, and how solid it is at most.
const WIDTH: f64 = 0.003;
const SOLID: f64 = 0.75;
const ROWS: usize = 9;
const COLUMNS: usize = 25;

/// Of stripes, and of pieces of each to either side.
const STRIPES: usize = 25;
const PIECES: i32 = 6;
/// From one to the next, and how long each is, in m.
const PACE: f64 = 1.6;
const LONG: f64 = 0.7;
/// Their middle is ahead of their ends, by so much for each metre to the side.
const LEAN: f64 = 0.45;
/// Below the racing line, in m.
const ABOVE: f64 = 0.015;
const STRIPE_SOLID: f64 = 0.5;

/// What is taken off in the darkest night, when pale lines glare on a black road.
const LINES_AT_NIGHT: f64 = 0.75;
const STRIPES_AT_NIGHT: f64 = 0.5;
/// The light on the road for that, as a share of the afternoon's, and when nothing is taken off yet.
const DARK: f64 = 0.03;
const BRIGHT: f64 = 0.35;

/// How far the road's height is known behind a car: at so many places, this far apart in m.
const RISES: usize = 11;
const RISE_PACE: f64 = 4.5;

/// How much of the car's height and width pushes the air aside, by the place along the car in m from its middle.
const TOP: [(f64, f64); 7] = [(-0.6, 0.98), (-1.3, 0.90), (-2.0, 0.86), (-2.6, 0.80), (-4.5, 0.62), (-9.0, 0.42), (-45.0, 0.1)];
const SIDES: [(f64, f64); 6] = [(-0.6, 1.0), (-1.6, 1.0), (-2.4, 0.95), (-4.5, 0.72), (-9.0, 0.48), (-45.0, 0.1)];

fn along(table: &[(f64, f64)], x: f64) -> f64 {
    let Some(next) = table.iter().position(|(at, _)| *at < x) else { return table[table.len() - 1].1 };
    if next == 0 {
        return table[0].1;
    }
    let ((from, a), (to, b)) = (table[next - 1], table[next]);
    blend(a, b, (x - from) / (to - from))
}

/// How much of the most tow there is this far behind a car, and to the side by the car's width, both in m.
pub fn tow(behind: f64, aside: f64, width: f64) -> f64 {
    clamp((behind + START) / START, 0.0, 1.0) * clamp(1.0 - behind / LENGTH, 0.0, 1.0) * clamp(1.5 - aside.abs() / width, 0.0, 1.0)
}

/// The air behind a car. It lies along the way that the car moves, also if the car points elsewhere. Places are along that
/// way from the car's middle, to its left, and above the road.
struct Wake {
    place: Vec3,
    axes: [Vec3; 3],
    tail: f64,
    width: f64,
    /// Of this car and the player's, by which the tow goes.
    both_widths: f64,
    height: f64,
    has_wing: bool,
    strength: f64,
    /// How far the road is above the plane on which the car stands.
    rises: [f64; RISES],
}

impl Wake {
    /// `None` if the car is too slow for one.
    fn of(car: &CarInfo, own_width: f64, body: &Body) -> Option<Wake> {
        let strength = smooth_step(SLOW, FAST, body.velocity.length());
        let up = body.orientation.rotate(UP);
        let flat = body.velocity - up * body.velocity.dot(up);
        if !(strength > 0.0) || !(flat.length() > 1.0) {
            return None;
        }
        let forward = flat * (1.0 / flat.length());
        Some(Wake {
            place: body.position - up * car.mass_height,
            axes: [forward, up.cross(forward), up],
            tail: car.rear.position - 0.5 * (car.length - car.wheelbase()),
            width: car.width,
            both_widths: 0.5 * (car.width + own_width),
            // The low car is the narrow one, and only the widest has a wing.
            height: if car.width > 1.8 { 1.24 } else { 1.05 },
            has_wing: car.width > 1.98,
            strength,
            rises: [0.0; RISES],
        })
    }

    /// Lets it go up and down with the road.
    fn on<R: Road>(mut self, road: &R) -> Wake {
        let mut near = Segment::UNKNOWN;
        for i in 1..RISES {
            let point = self.at(self.tail - RISE_PACE * i as f64, 0.0, 0.0);
            if let Some(ground) = usable(road.ground(point, &mut near)) {
                self.rises[i] = height_of(&ground, point) - point.z;
            }
        }
        self
    }

    /// Whether some of it can be in the picture. What is beside the camera counts, for monitors at the side.
    fn is_ahead(&self, eye: &Eye) -> bool {
        [self.tail, self.tail - LENGTH].iter().any(|x| (self.at(*x, 0.0, 0.0) - eye.position).dot(eye.forward) > -3.0)
    }

    /// Above the plane on which the car stands.
    fn at(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.place + self.axes[0] * x + self.axes[1] * y + self.axes[2] * z
    }

    /// On the road behind the middle of the car.
    fn over(&self, x: f64) -> Vec3 {
        let place = clamp((self.tail - x) / RISE_PACE, 0.0, (RISES - 1) as f64);
        let from = (place as usize).min(RISES - 2);
        self.at(x, 0.0, 0.0) + UP * blend(self.rises[from], self.rises[from + 1], place - from as f64)
    }

    fn solid(&self, x: f64, y: f64) -> f64 {
        self.strength * tow(self.tail - x, y, self.both_widths)
    }

    /// How the air that passes `x` is pushed.
    fn push(&self, x: f64) -> Push {
        let past = (-2.0 - x).max(0.0);
        let lift = if self.has_wing { 0.5 * (1.0 - (-past / 3.5).exp()) * clamp(1.0 - past / 45.0, 0.0, 1.0) } else { 0.0 };
        let (top, side) = (along(&TOP, x), along(&SIDES, x));
        Push { top: top * top, side: side * side, lift }
    }

    /// The air that was at `y` and `z` far ahead of the car.
    fn line(&self, y: f64, z: f64) -> Line {
        let (across, up) = (y / (0.5 * self.width), z / self.height);
        let (a, b) = (across * across, up * up);
        let square = (a * a + b * b).sqrt().max(0.0025);
        Line { y, z, square, by: 1.0 / square.sqrt(), share: a / (a + b).max(1e-9), lifted: (-square).exp() }
    }
}

#[derive(Clone, Copy)]
struct Push {
    top: f64,
    side: f64,
    lift: f64,
}

struct Line {
    y: f64,
    z: f64,
    square: f64,
    by: f64,
    share: f64,
    lifted: f64,
}

impl Line {
    fn pushed(&self, push: &Push) -> (f64, f64) {
        let pushed = push.side * self.share + push.top * (1.0 - self.share);
        let by = (self.square + pushed).sqrt() * self.by;
        (self.y * by, self.z * by + push.lift * self.lifted)
    }
}

/// Without the ribs of a kerb.
fn usable(ground: Ground) -> Option<Ground> {
    let is_usable = ground.point.is_finite() && ground.base.is_finite() && ground.base.z > 0.2;
    is_usable.then(|| Ground::even(ground.point, ground.base, ground.surface))
}

/// From 0 in the afternoon to 1 when the road is black, by the light that falls on it.
pub(super) fn darkness(day: &Day) -> f64 {
    let bright = |light: [f32; 3]| (0.2 * light[0] + 0.7 * light[1] + 0.1 * light[2]) as f64;
    let on_road = |day: &Day| bright(day.from_above) + bright(day.sun_colour) * day.sun.z.max(0.0);
    let share = on_road(day) / on_road(&day::at(day::AFTERNOON, Weather::Dry)).max(1e-9);
    1.0 - smooth_step(DARK, BRIGHT, share)
}

fn wakes<R: Road>(cars: Cars, others: &[Body], eye: &Eye, road: &R) -> Vec<Wake> {
    let mut ahead: Vec<_> = others
        .iter()
        .filter_map(|body| Some(((body.position - eye.position).length(), Wake::of(cars.other, cars.own.width, body)?)))
        .filter(|(way, wake)| *way < FAR && wake.is_ahead(eye))
        .collect();
    ahead.sort_by(|a, b| a.0.total_cmp(&b.0));
    ahead.truncate(MOST);
    ahead.into_iter().map(|(_, wake)| wake.on(road)).collect()
}

/// The player's car, and the one that all others are.
#[derive(Clone, Copy)]
pub(super) struct Cars<'a> {
    pub own: &'a CarInfo,
    pub other: &'a CarInfo,
}

/// A place on a line, as the camera sees it.
#[derive(Clone, Copy)]
struct Dot {
    /// From the camera, and how far ahead of it.
    place: Vec3,
    depth: f64,
    /// In pixels.
    wide: f64,
    solid: f64,
}

struct Pen<'a> {
    lines: Vec<LineVertex>,
    eye: &'a Eye,
    pixels: f64,
}

impl Pen<'_> {
    /// `wide` in m. `None` if there is nothing to see.
    fn dot(&self, place: Vec3, wide: f64, solid: f64) -> Option<Dot> {
        let place = place - self.eye.position;
        let depth = place.dot(self.eye.forward);
        if !(depth > 0.15) || !(solid > 0.002) {
            return None;
        }
        let wide = wide * self.pixels / depth;
        // What is thinner than a pixel gets paler instead.
        Some(Dot { place, depth, wide, solid: solid * smooth_step(NEAR.0, NEAR.1, place.length()) * wide.clamp(0.35, 1.0) })
    }

    /// The backend's lines are one pixel wide, so a wide stroke is several of them side by side.
    fn stroke(&mut self, from: &Dot, to: &Dot) {
        let count = clamp(from.wide.max(to.wide).ceil(), 1.0, 8.0);
        if self.lines.len() + 2 * count as usize > MOST_VERTICES || !(from.solid.max(to.solid) > 0.002) {
            return;
        }
        let side = if count > 1.0 { (to.place - from.place).cross(from.place + to.place).normalized_or(self.eye.up) } else { self.eye.up };
        let [red, green, blue] = COLOUR;
        for i in 0..count as usize {
            let off = (i as f64 + 0.5) / count - 0.5;
            for dot in [from, to] {
                let place = dot.place + side * (dot.depth / self.pixels * dot.wide.max(1.0) * off);
                self.lines.push(LineVertex { position: [place.x as f32, place.y as f32, place.z as f32], colour: [red, green, blue, dot.solid as f32] });
            }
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

/// The places along a line, closer together where it bends more.
fn steps(from: f64) -> impl Iterator<Item = f64> {
    let near = (0..16).map(move |i| from - 0.4 * i as f64);
    near.chain((0..24).map(move |i| from - 6.4 - 1.45 * i as f64))
}

/// What all lines of a wake have in common at a place along it.
struct Step {
    x: f64,
    /// On the road.
    middle: Vec3,
    push: Push,
    begins: f64,
    /// Of a slow wave, as if something moved with the air. At its true speed it would flicker.
    wave: (f64, f64),
}

/// `pixels` is how large 1 m is, 1 m ahead, `seconds` the time of the drive, and `dark` is 1 in the darkest night.
pub(super) fn lines<R: Road>(air: &Air, cars: Cars, others: &[Body], eye: &Eye, pixels: f64, seconds: f64, dark: f64, road: &R) -> Vec<LineVertex> {
    if !air.has_lines {
        return Vec::new();
    }
    let most = SOLID * (1.0 - LINES_AT_NIGHT * clamp(dark, 0.0, 1.0));
    let mut pen = Pen { lines: Vec::new(), eye, pixels };
    for wake in wakes(cars, others, eye, road) {
        let start = wake.tail + 1.0;
        let step = |x: f64| Step { x, middle: wake.over(x), push: wake.push(x), begins: smooth_step(start, start - 1.6, x), wave: (TAU * (x / 11.0 + 0.9 * seconds)).sin_cos() };
        let along: Vec<Step> = steps(start).map(step).collect();
        for number in 0..ROWS * COLUMNS {
            let (row, column) = ((number / COLUMNS) as f64, (number % COLUMNS) as f64);
            let y = (column / 12.0 - 1.0) * 1.4 * wake.both_widths + 0.08 * (chance(number, 1) - 0.5);
            let line = wake.line(y, 0.08 + 0.13 * row + 0.08 * (chance(number, 2) - 0.5));
            let (sin, cos) = (TAU * chance(number, 7)).sin_cos();
            let mut before: Option<Dot> = None;
            for Step { x, middle, push, begins, wave } in &along {
                let (y, z) = line.pushed(push);
                let solid = most * begins * wake.solid(*x, y) * (0.72 + 0.28 * (wave.0 * cos + wave.1 * sin));
                let dot = pen.dot(*middle + wake.axes[1] * y + wake.axes[2] * z, WIDTH * blend(0.35, 1.0, *begins), solid);
                if let (Some(before), Some(dot)) = (&before, &dot) {
                    pen.stroke(before, dot);
                }
                before = dot;
            }
        }
    }
    pen.lines
}

/// They point where the car drives, go up and down with the road, and aren't on grass and gravel.
pub(super) fn stripes<R: Road>(mesh: Mesh, air: &Air, cars: Cars, others: &[Body], eye: &Eye, dark: f64, road: &R) -> Vec<Draw> {
    let mut draws = Vec::new();
    if !air.has_stripes {
        return draws;
    }
    let most = STRIPE_SOLID * (1.0 - STRIPES_AT_NIGHT * clamp(dark, 0.0, 1.0));
    for wake in wakes(cars, others, eye, road) {
        let lane = wake.both_widths / 4.0;
        let mut near = Segment::UNKNOWN;
        for row in 0..STRIPES {
            for i in -PIECES..PIECES {
                let y = (i as f64 + 0.5) * lane;
                let x = wake.tail - 0.4 - PACE * row as f64 - LEAN * y.abs();
                let solid = most * wake.solid(x, y);
                if !(solid > 0.01) {
                    continue;
                }
                let point = wake.at(x, y, 0.0);
                let Some(ground) = usable(road.ground(point, &mut near)) else { continue };
                if matches!(ground.surface.kind, SurfaceKind::Grass | SurfaceKind::Gravel) {
                    continue;
                }
                let normal = ground.normal;
                let flat = |way: Vec3| way - normal * way.dot(normal);
                let lean = if y > 0.0 { -LEAN } else { LEAN };
                let axes = Mat3 { x: flat(wake.axes[0]) * LONG, y: flat(wake.axes[1] + wake.axes[0] * lean) * lane, z: normal };
                let place = vec3(point.x, point.y, height_of(&ground, point)) + normal * ABOVE - eye.position;
                let [red, green, blue] = COLOUR;
                draws.push(Draw { flags: Draw::GHOST, ..Draw::new(mesh, Mat4::of(&axes, place).to_f32(), [red, green, blue, solid as f32]) });
            }
        }
    }
    draws
}
