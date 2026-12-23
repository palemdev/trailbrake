//! The image that holds every letter at every size, and where each one is in it.
//!
//! The backend has no smaller copies of a texture, so a letter that is drawn much smaller than its image would lose
//! parts of its strokes. Therefore each size has its own drawings, and text is nearly always shown pixel for pixel.

use super::face::{self, Drawing, End, Measures, Stroke};
use super::Letters;
use math::clamp;

pub(super) const WIDTH: u32 = 2048;

/// Heights of a capital in pixels that have every character, from large to small.
const FULL_SIZES: [u32; 18] = [56, 48, 43, 37, 32, 28, 24, 21, 19, 16, 14, 13, 12, 11, 10, 9, 8, 7];
/// Those that have only what the large numbers need, which are `LARGE_CODES`.
const LARGE_SIZES: [u32; 9] = [160, 144, 128, 112, 96, 88, 80, 72, 64];
const LARGE_CODES: &str = "0123456789-RN";
/// Radii of the discs, of which panels take their corners.
const DISC_RADII: [u32; 14] = [48, 40, 32, 24, 20, 16, 14, 12, 10, 8, 6, 5, 4, 3];
/// Radii of the g-meter's face. Those for windows 2160, 1440, 1080 and 720 pixels high are among them.
const DIAL_RADII: [u32; 12] = [128, 116, 96, 77, 66, 58, 50, 45, 39, 32, 24, 18];

/// Thicknesses of the dashes of which the map is made. Those for windows 2160, 1440, 1080 and 720 pixels high are among
/// them.
const DASH_SIZES: [u32; 6] = [12, 8, 6, 4, 3, 2];
/// How many ways a dash can point, over half a turn. A dash that is off by half a step ends a tenth of a pixel
/// wrong in a window 1080 pixels high.
pub(super) const DASH_WAYS: u32 = 32;
/// From the middle of a dash's one round end to that of the other, in thicknesses.
pub(super) const DASH_LENGTH: f64 = 1.5;

/// Clear pixels around each drawing, so that none shows up at the edge of another.
const MARGIN: u32 = 1;

/// Where a drawing is in the image, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cell {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

const NO_CELL: Cell = Cell { x: 0, y: 0, width: 0, height: 0 };

/// One size of letters.
pub(super) struct Size {
    pub(super) measures: Measures,
    pub(super) is_full: bool,
    /// By character from `face::FIRST`. One that this size lacks has no width.
    cells: Vec<Cell>,
}

impl Size {
    pub(super) fn cell(&self, code: u8) -> Option<Cell> {
        let index = (code as usize).wrapping_sub(face::FIRST as usize);
        if index >= self.cells.len() || self.cells[index].width == 0 {
            return None;
        }
        Some(self.cells[index])
    }
}

pub(super) struct Round {
    pub(super) radius: u32,
    pub(super) cell: Cell,
}

/// Dashes of one thickness.
pub(super) struct Dashes {
    pub(super) thickness: u32,
    /// By the way that they point: the first is level, and each next one is turned to the left by a step. Every cell is
    /// a square with the dash in its middle.
    pub(super) cells: Vec<Cell>,
}

/// Where everything is. It comes out the same every time, so `Hud::new` works it out again and needs no copy.
pub(super) struct Sheet {
    pub(super) height: u32,
    /// All four go from large to small.
    pub(super) sizes: Vec<Size>,
    pub(super) discs: Vec<Round>,
    pub(super) dials: Vec<Round>,
    pub(super) dashes: Vec<Dashes>,
}

/// Fills the image in rows.
struct Shelf {
    x: u32,
    y: u32,
    height: u32,
}

impl Shelf {
    fn put(&mut self, width: u32, height: u32) -> Cell {
        let (wide, high) = (width + 2 * MARGIN, height + 2 * MARGIN);
        if self.x + wide > WIDTH {
            self.x = 0;
            self.y += self.height;
            self.height = 0;
        }
        let cell = Cell { x: self.x + MARGIN, y: self.y + MARGIN, width, height };
        self.x += wide;
        self.height = self.height.max(high);
        cell
    }
}

/// Whether a size has the character. A code outside the drawings has none.
fn is_in(code: u8, is_full: bool) -> bool {
    if is_full {
        return code >= face::FIRST && code <= face::LAST;
    }
    for &large in LARGE_CODES.as_bytes() {
        if large == code {
            return true;
        }
    }
    false
}

/// What places and what paints a letter. Both go through the same letters in the same order.
trait Visitor {
    fn letter(&mut self, cell: Cell, measures: Measures, drawing: &Drawing);
}

struct NoVisitor;

impl Visitor for NoVisitor {
    fn letter(&mut self, _cell: Cell, _measures: Measures, _drawing: &Drawing) {}
}

fn size<V: Visitor>(shelf: &mut Shelf, capital: u32, is_full: bool, visitor: &mut V) -> Size {
    let measures = Measures::of(capital as f64);
    let height = if is_full { measures.capital + measures.below } else { measures.capital };
    let mut cells = Vec::new();
    for code in face::FIRST..=face::LAST {
        if is_in(code, is_full) {
            let drawing = face::draw(code, measures);
            let cell = shelf.put(drawing.width.ceil() as u32, height as u32);
            visitor.letter(cell, measures, &drawing);
            cells.push(cell);
        } else {
            cells.push(NO_CELL);
        }
    }
    Size { measures, is_full, cells }
}

fn rounds(shelf: &mut Shelf, radii: &[u32]) -> Vec<Round> {
    let mut rounds = Vec::new();
    for &radius in radii {
        rounds.push(Round { radius, cell: shelf.put(2 * radius, 2 * radius) });
    }
    rounds
}

fn dashes(shelf: &mut Shelf) -> Vec<Dashes> {
    let mut dashes = Vec::new();
    for &thickness in &DASH_SIZES {
        let side = ((DASH_LENGTH + 1.0) * thickness as f64).ceil() as u32 + 2;
        let mut cells = Vec::new();
        for _ in 0..DASH_WAYS {
            cells.push(shelf.put(side, side));
        }
        dashes.push(Dashes { thickness, cells });
    }
    dashes
}

impl Sheet {
    pub(super) fn new() -> Sheet {
        Sheet::visited(&mut NoVisitor)
    }

    fn visited<V: Visitor>(visitor: &mut V) -> Sheet {
        let mut shelf = Shelf { x: 0, y: 0, height: 0 };
        let dials = rounds(&mut shelf, &DIAL_RADII);
        let mut sizes = Vec::new();
        for &capital in &LARGE_SIZES {
            sizes.push(size(&mut shelf, capital, false, visitor));
        }
        let discs = rounds(&mut shelf, &DISC_RADII);
        for &capital in &FULL_SIZES {
            sizes.push(size(&mut shelf, capital, true, visitor));
        }
        let dashes = dashes(&mut shelf);
        Sheet { height: shelf.y + shelf.height, sizes, discs, dials, dashes }
    }
}

/// The alpha of the image as it is painted.
struct Image {
    alpha: Vec<u8>,
}

impl Image {
    /// Strokes that overlap don't add up.
    fn cover(&mut self, x: u32, y: u32, share: f64) {
        let index = y as usize * WIDTH as usize + x as usize;
        let value = (255.0 * share + 0.5) as u8;
        if index < self.alpha.len() && self.alpha[index] < value {
            self.alpha[index] = value;
        }
    }

    fn stroke(&mut self, cell: Cell, baseline: f64, half: f64, stroke: &Stroke) {
        let shape = Shape::of(stroke, half);
        let (left, right) = (shape.low.0.max(0.0), shape.high.0.min(cell.width as f64));
        let (top, bottom) = ((baseline - shape.high.1).max(0.0), (baseline - shape.low.1).min(cell.height as f64));
        for row in top as u32..bottom.ceil() as u32 {
            let y = baseline - (row as f64 + 0.5);
            let (first, last) = shape.span(y);
            for column in left.max(first) as u32..right.min(last).ceil().max(0.0) as u32 {
                let share = shape.share(column as f64 + 0.5, y);
                if share > 0.0 {
                    self.cover(cell.x + column, cell.y + row, share);
                }
            }
        }
    }

    fn disc(&mut self, round: &Round) {
        let radius = round.radius as f64;
        for row in 0..round.cell.height {
            for column in 0..round.cell.width {
                let (x, y) = (column as f64 + 0.5 - radius, row as f64 + 0.5 - radius);
                let distance = (x * x + y * y).sqrt();
                self.cover(round.cell.x + column, round.cell.y + row, clamp(radius - distance + 0.5, 0.0, 1.0));
            }
        }
    }

    fn dash(&mut self, cell: Cell, thickness: u32, way: u32) {
        let angle = std::f64::consts::PI * way as f64 / DASH_WAYS as f64;
        let (thickness, middle) = (thickness as f64, 0.5 * cell.height as f64);
        let half = 0.5 * DASH_LENGTH * thickness;
        let (across, up) = (half * angle.cos(), half * angle.sin());
        let stroke = Stroke {
            from: (middle - across, middle - up),
            to: (middle + across, middle + up),
            start: End::Joined,
            end: End::Joined,
            is_boxed: false,
        };
        self.stroke(cell, cell.height as f64, 0.5 * thickness, &stroke);
    }

    /// A ring at the edge, a fainter one at `DIAL_INNER` of the radius, and a cross.
    fn dial(&mut self, round: &Round) {
        let radius = round.radius as f64;
        let line = (radius / 40.0).max(1.0);
        for row in 0..round.cell.height {
            for column in 0..round.cell.width {
                let (x, y) = (column as f64 + 0.5 - radius, row as f64 + 0.5 - radius);
                let distance = (x * x + y * y).sqrt();
                let edge = band(distance - (radius - 0.5 * line - 0.25), line);
                let inner = band(distance - DIAL_INNER * radius, line);
                let is_inside = distance < radius - line;
                let cross = if is_inside { band(x, line).max(band(y, line)) } else { 0.0 };
                let share = edge.max(0.55 * inner).max(0.3 * cross);
                self.cover(round.cell.x + column, round.cell.y + row, share);
            }
        }
    }
}

/// Where the inner ring of the dial is, as a share of the outer one.
pub(super) const DIAL_INNER: f64 = 2.0 / 3.0;

/// How much of a pixel at `offset` from the middle of a line is covered.
fn band(offset: f64, line: f64) -> f64 {
    clamp(0.5 * line + 0.5 - offset.abs(), 0.0, 1.0)
}

impl Visitor for Image {
    fn letter(&mut self, cell: Cell, measures: Measures, drawing: &Drawing) {
        // The image isn't as high as it will be yet, and this row is complete after its last letter.
        let needed = (cell.y + cell.height + MARGIN) as usize * WIDTH as usize;
        if self.alpha.len() < needed {
            self.alpha.resize(needed, 0);
        }
        for stroke in &drawing.strokes {
            self.stroke(cell, measures.capital, 0.5 * measures.stroke, stroke);
        }
    }
}

/// A stroke, ready to ask how much of a pixel it covers.
struct Shape {
    from: (f64, f64),
    along: (f64, f64),
    length: f64,
    half: f64,
    start: End,
    end: End,
    is_boxed: bool,
    /// The box that holds all of it.
    low: (f64, f64),
    high: (f64, f64),
}

/// How far a stroke goes on beyond its point.
fn reach(end: End, half: f64) -> f64 {
    match end {
        End::Square => half,
        End::Flat | End::Joined => 0.0,
        End::Long => 8.0 * half,
    }
}

impl Shape {
    fn of(stroke: &Stroke, half: f64) -> Shape {
        let (from, to) = (stroke.from, stroke.to);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = (dx * dx + dy * dy).sqrt();
        let along = if length > 1e-9 { (dx / length, dy / length) } else { (1.0, 0.0) };
        // A flat or a square end can stick out by its corner, which is less than 1.5 times half a stroke away.
        let is_middle = stroke.start == End::Joined && stroke.end == End::Joined;
        let spread = if stroke.is_boxed {
            half
        } else if is_middle {
            half + 0.5
        } else {
            1.5 * half + 0.5
        };
        Shape {
            from,
            along,
            length,
            half,
            start: stroke.start,
            end: stroke.end,
            is_boxed: stroke.is_boxed,
            low: (from.0.min(to.0) - spread, from.1.min(to.1) - spread),
            high: (from.0.max(to.0) + spread, from.1.max(to.1) + spread),
        }
    }

    /// Where the endless line along the stroke crosses the height `y`, with room for its thickness. Most of the box
    /// around a slanted stroke is empty, and this saves looking there.
    fn span(&self, y: f64) -> (f64, f64) {
        let slope = self.along.1.abs();
        if slope < 0.1 {
            return (self.low.0, self.high.0);
        }
        let middle = self.from.0 + (y - self.from.1) * self.along.0 / self.along.1;
        let room = (self.half + 1.0) / slope + 0.5;
        (middle - room, middle + room)
    }

    fn share(&self, x: f64, y: f64) -> f64 {
        let (dx, dy) = (x - self.from.0, y - self.from.1);
        let along = dx * self.along.0 + dy * self.along.1;
        let across = (dy * self.along.0 - dx * self.along.1).abs();
        let beyond = if self.start == End::Joined && along < 0.0 {
            -along
        } else if self.end == End::Joined && along > self.length {
            along - self.length
        } else {
            0.0
        };
        // Around a joint, the stroke is round.
        if beyond > 0.0 {
            return clamp(self.half + 0.5 - (across * across + beyond * beyond).sqrt(), 0.0, 1.0);
        }
        let mut share = clamp(self.half + 0.5 - across, 0.0, 1.0);
        if self.start != End::Joined {
            share = share.min(clamp(along + reach(self.start, self.half) + 0.5, 0.0, 1.0));
        }
        if self.end != End::Joined {
            share = share.min(clamp(self.length + reach(self.end, self.half) - along + 0.5, 0.0, 1.0));
        }
        if self.is_boxed {
            share = share.min(clamp(x - self.low.0 + 0.5, 0.0, 1.0)).min(clamp(self.high.0 - x + 0.5, 0.0, 1.0));
            share = share.min(clamp(y - self.low.1 + 0.5, 0.0, 1.0)).min(clamp(self.high.1 - y + 0.5, 0.0, 1.0));
        }
        share
    }
}

/// White everywhere, and only as opaque as the drawings are. So no dark edge can come in where a letter is stretched.
pub(super) fn paint() -> Letters {
    let mut image = Image { alpha: Vec::new() };
    let sheet = Sheet::visited(&mut image);
    let pixels = WIDTH as usize * sheet.height as usize;
    image.alpha.resize(pixels, 0);
    for disc in &sheet.discs {
        image.disc(disc);
    }
    for dial in &sheet.dials {
        image.dial(dial);
    }
    for dashes in &sheet.dashes {
        for way in 0..dashes.cells.len() {
            image.dash(dashes.cells[way], dashes.thickness, way as u32);
        }
    }
    let mut rgba = vec![255; 4 * pixels];
    for i in 0..pixels {
        rgba[4 * i + 3] = image.alpha[i];
    }
    Letters { width: WIDTH, height: sheet.height, rgba }
}
