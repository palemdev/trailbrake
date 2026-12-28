//! The letters, a bar and a disc as flat shapes, for text that is a thing in the world, such as on a display in a car.
//!
//! They come from the same strokes as the letters on the screen. Those are rounded to whole pixels, so the shapes are
//! made from very large ones, where that can't be seen. A letter is 1 high from its baseline to the top of a capital.
//! Its left edge is at x = 0, x goes to the right and y up, and it faces z.

use super::face::{self, Drawing, End, Measures, Stroke};
use math::vec3;
use tb_types::{Finish, Material, Shape};

/// The numbers of the shapes in `shapes`. The bar and the disc fill the square from 0 to 1.
pub const BAR: usize = 0;
pub const DISC: usize = 1;
/// The first letter's.
const LETTERS: usize = 2;

/// One weight for all sizes. It is that of small letters on the screen, since the letters in a car are mostly small.
const LARGE: Measures = Measures { capital: 1000.0, small: 730.0, below: 260.0, stroke: 140.0 };
/// Corners of the disc.
const ROUND: usize = 24;
/// Two pieces of a path share their corners where they meet, unless they turn by more than the angle with this cosine.
const SHARP: f64 = 0.8;

/// All shapes, white and glowing, for the caller to upload. It takes a moment, so call it once at the start.
pub fn shapes() -> Vec<Shape> {
    let mut shapes = vec![polygon(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]), polygon(&round((0.5, 0.5), 0.5))];
    for code in face::FIRST..=face::LAST {
        shapes.push(letter(code, LARGE));
    }
    shapes
}

/// The number of a letter's shape. A space has none, and what the typeface lacks is a question mark.
pub fn shape_of(letter: char) -> Option<usize> {
    let code = face::code_of(letter);
    if code == b' ' { None } else { Some(LETTERS + (code - face::FIRST) as usize) }
}

/// How wide the shapes of the letters are. All of it is for capitals 1 high, unless it says otherwise.
pub struct Widths {
    /// By character from `face::FIRST`.
    widths: Vec<f64>,
}

impl Widths {
    pub fn new() -> Widths {
        let mut widths = Vec::new();
        for code in face::FIRST..=face::LAST {
            widths.push(face::draw(code, LARGE).width / LARGE.capital);
        }
        Widths { widths }
    }

    /// Where each letter of `text` begins, by the number of its shape, and where the last one ends. The first begins at 0.
    pub fn places(&self, text: &str) -> (Vec<(usize, f64)>, f64) {
        let between = 2.0 * LARGE.bearing() / LARGE.capital;
        let mut places = Vec::new();
        let (mut at, mut end) = (0.0, 0.0);
        for letter in text.chars() {
            match shape_of(letter) {
                Some(shape) => {
                    places.push((shape, at));
                    end = at + self.widths[shape - LETTERS];
                    at = end + between;
                }
                None => at += LARGE.space() / LARGE.capital,
            }
        }
        (places, end)
    }

    /// `capital`, or less if `text` would get wider than `width` with it.
    pub fn fitting(&self, text: &str, capital: f64, width: f64) -> f64 {
        let (_, wide) = self.places(text);
        if wide * capital > width { width.max(0.0) / wide } else { capital }
    }
}

type Point = (f64, f64);

/// One that has no hollows, with its corners counterclockwise.
fn polygon(corners: &[Point]) -> Shape {
    let mut shape = Shape { vertices: Vec::new(), indices: Vec::new() };
    add(&mut shape, corners, 1.0);
    shape
}

/// Adds another one, made smaller by `scale`.
fn add(shape: &mut Shape, corners: &[Point], scale: f64) {
    let white = Finish::new(Material::Glow, [1.0, 1.0, 1.0]);
    let first = shape.vertices.len() as u32;
    for &(x, y) in corners {
        shape.vertices.push(white.vertex(vec3(scale * x, scale * y, 0.0), vec3(0.0, 0.0, 1.0)));
    }
    for i in 2..corners.len() as u32 {
        shape.indices.extend([first, first + i - 1, first + i]);
    }
}

fn round(middle: Point, radius: f64) -> Vec<Point> {
    let mut corners = Vec::new();
    for i in 0..ROUND {
        let angle = std::f64::consts::TAU * i as f64 / ROUND as f64;
        corners.push((middle.0 + radius * angle.cos(), middle.1 + radius * angle.sin()));
    }
    corners
}

pub(super) fn letter(code: u8, measures: Measures) -> Shape {
    let Drawing { width, strokes } = face::draw(code, measures);
    let (half, scale) = (0.5 * measures.stroke, 1.0 / measures.capital);
    let mut shape = Shape { vertices: Vec::new(), indices: Vec::new() };
    for (i, stroke) in strokes.iter().enumerate() {
        let along = direction(stroke);
        let before = if stroke.start == End::Joined { joint(along, before(&strokes, i)) } else { None };
        let after = if stroke.end == End::Joined { joint(along, after(&strokes, i)) } else { None };
        // The rest of a sharp bend is round, as on the screen.
        for (end, joint, point) in [(stroke.start, before, stroke.from), (stroke.end, after, stroke.to)] {
            if end == End::Joined && joint.is_none() {
                add(&mut shape, &round(point, half), scale);
            }
        }
        let across = (-along.1, along.0);
        let (back, on) = (reach(stroke.start, half), reach(stroke.end, half));
        let start = (stroke.from.0 - back * along.0, stroke.from.1 - back * along.1);
        let end = (stroke.to.0 + on * along.0, stroke.to.1 + on * along.1);
        let (a, b) = (before.unwrap_or(across), after.unwrap_or(across));
        let corners = [
            (start.0 - half * a.0, start.1 - half * a.1),
            (end.0 - half * b.0, end.1 - half * b.1),
            (end.0 + half * b.0, end.1 + half * b.1),
            (start.0 + half * a.0, start.1 + half * a.1),
        ];
        let corners = if stroke.is_boxed { boxed(&corners, stroke, half) } else { corners.to_vec() };
        // A slanted end can stick out by a corner, which the image on the screen cuts off, too.
        let corners = cut(&cut(&corners, |p| p.0), |p| width - p.0);
        add(&mut shape, &corners, scale);
    }
    shape
}

/// Of length 1. A dot counts as level.
fn direction(stroke: &Stroke) -> Point {
    let (dx, dy) = (stroke.to.0 - stroke.from.0, stroke.to.1 - stroke.from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length > 1e-9 { (dx / length, dy / length) } else { (1.0, 0.0) }
}

/// How far a stroke goes on beyond its point.
fn reach(end: End, half: f64) -> f64 {
    match end {
        End::Square => half,
        End::Flat | End::Joined => 0.0,
        // `boxed` cuts it.
        End::Long => 8.0 * half,
    }
}

/// The direction of the piece that leads to the beginning of this one: the one before it, or in a ring its last one.
fn before(strokes: &[Stroke], number: usize) -> Option<Point> {
    let is_it = |other: &Stroke| other.end == End::Joined && other.to == strokes[number].from;
    if number > 0 && is_it(&strokes[number - 1]) {
        return Some(direction(&strokes[number - 1]));
    }
    for other in &strokes[number + 1..] {
        if is_it(other) {
            return Some(direction(other));
        }
    }
    None
}

/// That of the piece that goes on from the end of this one: the next one, or in a ring its first one.
fn after(strokes: &[Stroke], number: usize) -> Option<Point> {
    let is_it = |other: &Stroke| other.start == End::Joined && other.from == strokes[number].to;
    if number + 1 < strokes.len() && is_it(&strokes[number + 1]) {
        return Some(direction(&strokes[number + 1]));
    }
    for i in 0..number {
        let other = &strokes[number - 1 - i];
        if is_it(other) {
            return Some(direction(other));
        }
    }
    None
}

/// From the point where two pieces meet to the corner on the left that they share, in halves of the stroke. `None` if
/// they turn too sharply for that.
fn joint(along: Point, other: Option<Point>) -> Option<Point> {
    let other = other?;
    let cosine = along.0 * other.0 + along.1 * other.1;
    if !(cosine > SHARP) {
        return None;
    }
    let across = (-along.1 - other.1, along.0 + other.0);
    Some((across.0 / (1.0 + cosine), across.1 / (1.0 + cosine)))
}

/// What of the corners' polygon is in the box around the stroke's two points, half a stroke wider.
fn boxed(corners: &[Point], stroke: &Stroke, half: f64) -> Vec<Point> {
    let (from, to) = (stroke.from, stroke.to);
    let corners = cut(corners, |p| p.0 - (from.0.min(to.0) - half));
    let corners = cut(&corners, |p| from.0.max(to.0) + half - p.0);
    let corners = cut(&corners, |p| p.1 - (from.1.min(to.1) - half));
    cut(&corners, |p| from.1.max(to.1) + half - p.1)
}

/// The part where `inside` isn't below 0. It has to be a distance from a line.
fn cut(corners: &[Point], inside: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut kept = Vec::new();
    for i in 0..corners.len() {
        let (one, next) = (corners[i], corners[(i + 1) % corners.len()]);
        let (a, b) = (inside(one), inside(next));
        if a >= 0.0 {
            kept.push(one);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            let share = a / (a - b);
            kept.push((one.0 + share * (next.0 - one.0), one.1 + share * (next.1 - one.1)));
        }
    }
    kept
}
