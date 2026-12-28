//! Enlarged images of the display in the car, painted here from the triangles of its signs.

use canvas::{shapes, Widths};
use hud::{Hud, Lights, RaceView, Sign, DASH_HEIGHT, DASH_WIDTH};
use tb_types::{Shape, Snapshot};

/// Of `scenes::all`. Between them, they have each state of the lamps, and times that are and aren't known.
pub const SCENES: [&str; 8] =
    ["tyres", "shift-hint", "limiter", "aids-abs-acts", "aids-tc-acts", "aids-off", "lap-none", "lap-better"];

/// Points in each direction for a pixel.
const FINE: usize = 3;
const PIXELS_PER_MM: f64 = 10.0;

struct Image {
    /// In mm.
    width: f64,
    height: f64,
    columns: usize,
    rows: usize,
    colours: Vec<[f32; 3]>,
}

impl Image {
    fn new(width: f64, height: f64) -> Image {
        let points = |length: f64| (length * PIXELS_PER_MM).round() as usize * FINE;
        let (columns, rows) = (points(width), points(height));
        Image { width, height, columns, rows, colours: vec![[0.004, 0.005, 0.007]; columns * rows] }
    }

    /// The image's middle is at 0.
    fn paint(&mut self, sign: &Sign, shapes: &[Shape]) {
        let scale = PIXELS_PER_MM * FINE as f64;
        let shape = &shapes[sign.shape];
        for triangle in shape.indices.chunks(3) {
            let corner = |i: usize| {
                let [x, y, _] = shape.vertices[triangle[i] as usize].position;
                let (x, y) = (sign.x + sign.width * x as f64, sign.y + sign.height * y as f64);
                (scale * (0.5 * self.width + x), scale * (0.5 * self.height - y))
            };
            let (a, b, c) = (corner(0), corner(1), corner(2));
            let (left, right) = (a.0.min(b.0).min(c.0).max(0.0) as usize, a.0.max(b.0).max(c.0).max(0.0) as usize);
            let (top, bottom) = (a.1.min(b.1).min(c.1).max(0.0) as usize, a.1.max(b.1).max(c.1).max(0.0) as usize);
            for row in top..(bottom + 1).min(self.rows) {
                for column in left..(right + 1).min(self.columns) {
                    let p = (column as f64 + 0.5, row as f64 + 0.5);
                    let side = |from: (f64, f64), to: (f64, f64)| (to.0 - from.0) * (p.1 - from.1) - (to.1 - from.1) * (p.0 - from.0);
                    // y goes down here, which turns the triangles round.
                    if side(a, b) <= 0.0 && side(b, c) <= 0.0 && side(c, a) <= 0.0 {
                        self.colours[row * self.columns + column] = sign.colour;
                    }
                }
            }
        }
    }

    fn save(&self, path: &str) -> Result<(), String> {
        let (width, height) = (self.columns / FINE, self.rows / FINE);
        let mut rgba = Vec::with_capacity(4 * width * height);
        for row in 0..height {
            for column in 0..width {
                for part in 0..3 {
                    let mut sum = 0.0;
                    for i in 0..FINE * FINE {
                        sum += self.colours[(row * FINE + i / FINE) * self.columns + column * FINE + i % FINE][part];
                    }
                    rgba.push((255.0 * (sum / (FINE * FINE) as f32).powf(1.0 / 2.2) + 0.5) as u8);
                }
                rgba.push(255);
            }
        }
        super::save(path, (width as u32, height as u32), &rgba, false)
    }
}

/// Every shape, in the order of ASCII.
pub fn save_shapes(path: &str) -> Result<(), String> {
    let (shapes, widths) = (shapes(), Widths::new());
    let mut image = Image::new(188.0, 80.0);
    let codes: Vec<char> = ('!'..='~').collect();
    let mut triangles = 0;
    for (row, line) in codes.chunks(19).enumerate() {
        for (column, code) in line.iter().enumerate() {
            let (letters, wide) = widths.places(&String::from(*code));
            for (shape, _) in letters {
                triangles += shapes[shape].indices.len() / 3;
                let (x, y) = (9.7 * (column as f64 - 9.0) - 4.0 * wide, 26.0 - 15.5 * row as f64);
                image.paint(&Sign { shape, x, y, width: 8.0, height: 8.0, colour: [0.88, 0.90, 0.92] }, &shapes);
            }
        }
    }
    println!("{path}: {} letters of {triangles} triangles", codes.len());
    image.save(path)
}

pub fn save(hud: &Hud, snapshot: &Snapshot, path: &str) -> Result<(), String> {
    let (shapes, signs) = (shapes(), hud.dash(snapshot));
    let mut image = Image::new(DASH_WIDTH, DASH_HEIGHT);
    let mut triangles = 0;
    for sign in &signs {
        triangles += shapes[sign.shape].indices.len() / 3;
        image.paint(sign, &shapes);
    }
    println!("{path}: {} signs of {triangles} triangles", signs.len());
    image.save(path)
}

pub fn save_race(hud: &mut Hud, snapshot: &Snapshot, path: &str) -> Result<(), String> {
    hud.set_race_view(Some(RaceView {
        lights: Lights::None,
        place: 11,
        cars: 12,
        lap: 14,
        laps: 20,
        has_finished: false,
        ahead: Some(12.3),
        behind: None,
        is_beside_left: false,
        is_beside_right: false,
        is_see_through: false,
        penalty: 0,
        points: Some((6, 70)),
        dots: Vec::new(),
    }));
    let saved = save(hud, snapshot, path);
    hud.set_race_view(None);
    saved
}
