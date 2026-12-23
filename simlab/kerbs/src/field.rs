//! A track for tests: a straight along x, half a circle to the left, and the same back. It has kerbs on both sides.

use tb_types::{Ground, Road, Segment, TrackPoint};
use math::{vec3, Vec3};
use track::Track;

/// Of the straight, in m. It begins at the origin.
pub const STRAIGHT: f64 = 700.0;
/// Of the bends' centreline.
pub const RADIUS: f64 = 60.0;
/// From the centreline to the asphalt's edge.
pub const HALF_WIDTH: f64 = 6.0;
/// The kerbs on the straight begin at this x.
pub const BEGINS: f64 = 60.0;

/// A kerb's cross-section, and its ribs.
#[derive(Clone, Copy, Debug)]
pub struct Kerb {
    pub width: f64,
    pub height: f64,
    /// From valley to top. 0 is a smooth kerb.
    pub ribs: f64,
    /// From top to top.
    pub pitch: f64,
}

impl Kerb {
    pub const fn new(width: f64, height: f64, ribs: f64, pitch: f64) -> Kerb {
        Kerb { width, height, ribs, pitch }
    }

    /// So wide that a car stays on its top without looking, and hardly raised.
    pub const fn wide(ribs: f64) -> Kerb {
        Kerb::new(5.0, 0.01, ribs, if ribs > 0.0 { 0.45 } else { 0.0 })
    }

    pub fn smooth(self) -> Kerb {
        Kerb { ribs: 0.0, pitch: 0.0, ..self }
    }

    /// From the asphalt's edge to the middle of the top.
    pub fn top(&self) -> f64 {
        0.675 * self.width
    }
}

/// `phase` moves the kerbs by a share of their pitch, or of 0.45 m.
pub fn field(kerb: Kerb, phase: f64) -> Track {
    match track::parse_track(&text(kerb, phase)) {
        Ok(track) => track,
        Err(error) => panic!("the test track: {error}"),
    }
}

fn text(kerb: Kerb, phase: f64) -> String {
    let mut text = String::from("[track]\nname = Kerbs\nsector_starts = 300, 900\nstart = 20\n[centreline]\ncolumns = x, y, z\n");
    let mut add = |x: f64, y: f64| text.push_str(&format!("{x:.6}, {y:.6}, 0\n"));
    for i in 0..70 {
        add(10.0 * i as f64, 0.0);
    }
    for i in 0..20 {
        let (sin, cos) = elementary::sin_cos(std::f64::consts::PI * i as f64 / 20.0);
        add(STRAIGHT + RADIUS * sin, RADIUS - RADIUS * cos);
    }
    for i in 0..70 {
        add(STRAIGHT - 10.0 * i as f64, 2.0 * RADIUS);
    }
    for i in 0..20 {
        let (sin, cos) = elementary::sin_cos(std::f64::consts::PI * i as f64 / 20.0);
        add(-RADIUS * sin, RADIUS + RADIUS * cos);
    }
    text.push_str("[profile]\ncolumns = distance, left, right, banking\n0, 6, 6, 0\n");
    let begins = BEGINS + phase * if kerb.pitch > 0.0 { kerb.pitch } else { 0.45 };
    let around = STRAIGHT + std::f64::consts::PI * RADIUS;
    let mut row = |from: f64, to: f64, side: i32| {
        let Kerb { width, height, ribs, pitch } = kerb;
        let _ = (ribs, pitch);
        text.push_str(&format!("{from:.4}, {to:.4}, {side}, {width}, {height}\n"));
    };
    row(begins, begins + 580.0, 1);
    row(STRAIGHT - 40.0 + begins - BEGINS, around, 1);
    row(begins, around, -1);
    // Asphalt behind the kerbs, so that only the kerb's shape matters.
    text.push_str("[ground]\ncolumns = from, to, side, kind, width\n0, 1700, 1, 0, 30\n0, 1700, -1, 0, 30\n");
    text.replace("0, 6, 6, 0\n", "0, 6, 6, 0\n[kerbs]\ncolumns = from, to, side, width, height\n")
}

/// The same kerb below the wheels of both sides: what is right of the car's middle is moved over to its left wheels.
pub struct Both<'a> {
    pub track: &'a Track,
    /// The y of the car's middle, and its track width.
    pub middle: f64,
    pub apart: f64,
}

impl Road for Both<'_> {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let shift = vec3(0.0, if point.y < self.middle { self.apart } else { 0.0 }, 0.0);
        let ground = self.track.ground(point + shift, near);
        Ground { point: ground.point - shift, ..ground }
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        self.track.place(point, near)
    }
}
