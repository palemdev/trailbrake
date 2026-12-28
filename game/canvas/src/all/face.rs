//! The letters themselves: a plain sans serif, drawn as strokes of one thickness.
//!
//! A letter is a function that moves a pen along the middle of its strokes. The pen puts every point on whole pixels
//! for the size at hand, so stems and bars stay sharp and the same letter always looks the same.
//!
//! `x` counts in heights of a capital. `y` is 0 at the baseline and 1 at the top of a capital. In a small letter, 1 is
//! the top of an x, 2 that of a capital, and -1 the bottom of a p. All of this is about the middle of the stroke, half
//! a stroke inside the letter's edge.

/// The codes of the first and the last character with a drawing. Up to `~` they are the printable part of ASCII without
/// the space, and then come the umlauts, as in `code_of`.
pub(super) const FIRST: u8 = b'!';
pub(super) const LAST: u8 = 132;

/// The code of a character's drawing, or that of the space. One that has none becomes a question mark.
pub(super) fn code_of(letter: char) -> u8 {
    match letter {
        ' '..='~' => letter as u8,
        'Ä' => 127,
        'Ö' => 128,
        'Ü' => 129,
        'ä' => 130,
        'ö' => 131,
        'ü' => 132,
        _ => b'?',
    }
}

/// How far a quarter turn's handles reach. A circle takes 0.55, and more gives squarer shoulders.
const ROUNDNESS: f64 = 0.6;

/// The measures of the letters at one size, in pixels. All are whole, but the strokes of very small letters may be half a
/// pixel wider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// Height of a capital and of a digit.
    pub capital: f64,
    pub small: f64,
    /// How far a p goes below the baseline.
    pub below: f64,
    pub stroke: f64,
}

impl Measures {
    pub(super) fn of(capital: f64) -> Measures {
        // Small letters need a little more weight to be read, and large ones look better with less.
        let share = if capital < 40.0 { 0.145 } else { 0.125 };
        let stroke = share * capital;
        Measures {
            capital,
            small: (0.73 * capital).round(),
            below: (0.26 * capital).round(),
            stroke: (if capital < 13.0 { (2.0 * stroke).round() / 2.0 } else { stroke.round() }).max(1.0),
        }
    }

    /// Between a letter's box and its edge, on each side.
    pub(super) fn bearing(&self) -> f64 {
        (0.07 * self.capital).round().max(1.0)
    }

    pub(super) fn space(&self) -> f64 {
        (0.42 * self.capital).round()
    }
}

/// How a piece of a stroke ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// Half a stroke beyond the point.
    Square,
    Flat,
    /// The next piece goes on from here.
    Joined,
    /// Goes on until `Stroke::is_boxed` cuts it.
    Long,
}

/// A straight piece in pixels, from the letter's left edge and up from the baseline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stroke {
    pub(super) from: (f64, f64),
    pub(super) to: (f64, f64),
    pub(super) start: End,
    pub(super) end: End,
    /// Cut to the box around its two points, half a stroke wider. A slanted stroke gets level ends by it.
    pub(super) is_boxed: bool,
}

pub(super) struct Drawing {
    /// From the left edge of the letter to its right edge.
    pub(super) width: f64,
    pub(super) strokes: Vec<Stroke>,
}

struct Pen {
    measures: Measures,
    is_small: bool,
    width: f64,
    strokes: Vec<Stroke>,
    at: (f64, f64),
    /// Where the present path began in `strokes`.
    began: usize,
}

impl Pen {
    /// For a letter whose rightmost stroke has its middle at `width`.
    fn new(measures: Measures, is_small: bool, width: f64) -> Pen {
        Pen {
            measures,
            is_small,
            width: (width * measures.capital).round() + measures.stroke,
            strokes: Vec::new(),
            at: (0.0, 0.0),
            began: 0,
        }
    }

    fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let Measures { capital, small, below, stroke } = self.measures;
        let up = if !self.is_small {
            y * (if y < 0.0 { below } else { capital - stroke })
        } else if y > 1.0 {
            small - stroke + (y - 1.0) * (capital - small)
        } else if y < 0.0 {
            y * below
        } else {
            y * (small - stroke)
        };
        // A stroke of 1.5 pixels has its middle at a quarter, so its heights come in halves.
        let up = if stroke.fract() > 0.0 { (2.0 * up).round() / 2.0 } else { up.round() };
        (0.5 * stroke + (x * capital).round(), 0.5 * stroke + up)
    }

    fn piece(&mut self, from: (f64, f64), to: (f64, f64), end: End, is_boxed: bool) {
        self.strokes.push(Stroke { from, to, start: end, end, is_boxed });
    }

    /// A level or upright stroke.
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (from, to) = (self.place(x0, y0), self.place(x1, y1));
        self.piece(from, to, End::Square, false);
    }

    /// A slanted stroke with level ends.
    fn slant(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (from, to) = (self.place(x0, y0), self.place(x1, y1));
        self.piece(from, to, End::Long, true);
    }

    fn dot(&mut self, x: f64, y: f64) {
        self.line(x, y, x, y);
    }

    /// Begins a path.
    fn from(&mut self, x: f64, y: f64) {
        self.at = self.place(x, y);
        self.began = self.strokes.len();
    }

    fn join(&mut self, to: (f64, f64)) {
        if to != self.at {
            let from = self.at;
            self.piece(from, to, End::Joined, false);
            self.at = to;
        }
    }

    fn to(&mut self, x: f64, y: f64) {
        let to = self.place(x, y);
        self.join(to);
    }

    fn curve(&mut self, first: (f64, f64), second: (f64, f64), to: (f64, f64)) {
        let from = self.at;
        // Enough that the pieces stay within a fifth of a pixel of the curve.
        let pieces = (self.measures.capital / 8.0).max(5.0).min(12.0) as u32;
        for i in 1..pieces {
            let t = i as f64 / pieces as f64;
            let s = 1.0 - t;
            let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            self.join((
                a * from.0 + b * first.0 + c * second.0 + d * to.0,
                a * from.1 + b * first.1 + c * second.1 + d * to.1,
            ));
        }
        self.join(to);
    }

    /// A quarter turn that starts level and arrives upright.
    fn level(&mut self, x: f64, y: f64) {
        let (from, to) = (self.at, self.place(x, y));
        let first = (from.0 + ROUNDNESS * (to.0 - from.0), from.1);
        let second = (to.0, to.1 + ROUNDNESS * (from.1 - to.1));
        self.curve(first, second, to);
    }

    /// A quarter turn that starts upright and arrives level.
    fn upright(&mut self, x: f64, y: f64) {
        let (from, to) = (self.at, self.place(x, y));
        let first = (from.0, from.1 + ROUNDNESS * (to.1 - from.1));
        let second = (to.0 + ROUNDNESS * (from.0 - to.0), to.1);
        self.curve(first, second, to);
    }

    /// Bends towards a corner that it doesn't reach.
    fn bend(&mut self, corner_x: f64, corner_y: f64, x: f64, y: f64) {
        let (from, corner, to) = (self.at, self.place(corner_x, corner_y), self.place(x, y));
        let first = (from.0 + (corner.0 - from.0) / 1.5, from.1 + (corner.1 - from.1) / 1.5);
        let second = (to.0 + (corner.0 - to.0) / 1.5, to.1 + (corner.1 - to.1) / 1.5);
        self.curve(first, second, to);
    }

    fn finish(&mut self, start: End, end: End) {
        let count = self.strokes.len();
        if count > self.began {
            self.strokes[self.began].start = start;
            self.strokes[count - 1].end = end;
        }
        self.began = count;
    }

    /// Ends a path.
    fn done(&mut self) {
        self.finish(End::Square, End::Square);
    }

    /// Ends a path that came back to its beginning.
    fn closed(&mut self) {
        self.finish(End::Joined, End::Joined);
    }

    /// A ring from `left` to `right`, with straight sides between the heights `low` and `high`.
    fn ring(&mut self, left: f64, right: f64, sides: (f64, f64), ends: (f64, f64)) {
        let middle = 0.5 * (left + right);
        let ((low, high), (bottom, top)) = (sides, ends);
        self.from(left, low);
        self.to(left, high);
        self.upright(middle, top);
        self.level(right, high);
        self.to(right, low);
        self.upright(middle, bottom);
        self.level(left, low);
        self.closed();
    }
}

/// What `code` looks like. One without a drawing looks like a question mark.
pub(super) fn draw(code: u8, measures: Measures) -> Drawing {
    let pen = match code {
        b'0'..=b'9' => digit(code, Pen::new(measures, false, 0.46)),
        b'A'..=b'M' => first_capitals(code, measures),
        b'N'..=b'Z' => last_capitals(code, measures),
        b'a'..=b'm' => first_letters(code, measures),
        b'n'..=b'z' => last_letters(code, measures),
        127..=132 => umlaut(code, measures),
        _ => mark(code, measures),
    };
    Drawing { width: pen.width, strokes: pen.strokes }
}

/// A capital is as low as a small letter, since the dots have no room above the others. The dots are far enough apart, and
/// from the letter, that they stay clear of each other in the smallest size.
fn umlaut(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, false, width);
    let (mut pen, middle, top) = match code {
        127 => {
            let mut pen = new(0.60);
            pen.slant(0.0, 0.0, 0.30, 0.68);
            pen.slant(0.60, 0.0, 0.30, 0.68);
            pen.line(0.14, 0.20, 0.46, 0.20);
            (pen, 0.30, 1.0)
        }
        128 => {
            let mut pen = new(0.56);
            pen.ring(0.0, 0.56, (0.27, 0.41), (0.0, 0.68));
            (pen, 0.28, 1.0)
        }
        129 => {
            let mut pen = new(0.54);
            pen.from(0.0, 0.68);
            pen.to(0.0, 0.28);
            pen.upright(0.27, 0.0);
            pen.level(0.54, 0.28);
            pen.to(0.54, 0.68);
            pen.done();
            (pen, 0.27, 1.0)
        }
        130 => (first_letters(b'a', measures), 0.20, 2.0),
        131 => (last_letters(b'o', measures), 0.225, 2.0),
        _ => (last_letters(b'u', measures), 0.21, 2.0),
    };
    pen.dot(middle - 0.17, top);
    pen.dot(middle + 0.17, top);
    pen
}

/// All are equally wide, so that a number stands still while it changes.
fn digit(code: u8, mut pen: Pen) -> Pen {
    match code {
        b'0' => pen.ring(0.0, 0.46, (0.29, 0.71), (0.0, 1.0)),
        b'1' => {
            pen.line(0.28, 0.0, 0.28, 1.0);
            pen.slant(0.05, 0.76, 0.28, 1.0);
        }
        b'2' => {
            pen.from(0.0, 0.76);
            pen.upright(0.23, 1.0);
            pen.level(0.46, 0.73);
            pen.bend(0.46, 0.53, 0.28, 0.32);
            pen.to(0.0, 0.0);
            pen.finish(End::Square, End::Flat);
            pen.line(0.0, 0.0, 0.46, 0.0);
        }
        b'3' => {
            pen.from(0.02, 0.80);
            pen.upright(0.22, 1.0);
            pen.level(0.43, 0.76);
            pen.upright(0.22, 0.53);
            pen.to(0.14, 0.53);
            pen.done();
            pen.from(0.22, 0.53);
            pen.level(0.46, 0.27);
            pen.upright(0.22, 0.0);
            pen.level(0.0, 0.20);
            pen.done();
        }
        b'4' => {
            pen.line(0.34, 0.0, 0.34, 1.0);
            pen.slant(0.34, 1.0, 0.0, 0.26);
            pen.line(0.0, 0.26, 0.46, 0.26);
        }
        b'5' => {
            pen.line(0.04, 1.0, 0.42, 1.0);
            pen.line(0.04, 0.58, 0.04, 1.0);
            pen.from(0.04, 0.58);
            pen.to(0.20, 0.58);
            pen.level(0.46, 0.30);
            pen.upright(0.22, 0.0);
            pen.level(0.0, 0.20);
            pen.done();
        }
        b'6' => {
            pen.from(0.43, 0.80);
            pen.upright(0.23, 1.0);
            pen.level(0.0, 0.68);
            pen.to(0.0, 0.29);
            pen.upright(0.23, 0.0);
            pen.level(0.46, 0.29);
            pen.upright(0.23, 0.57);
            pen.level(0.0, 0.32);
            pen.done();
        }
        b'7' => {
            pen.line(0.0, 1.0, 0.46, 1.0);
            pen.slant(0.46, 1.0, 0.14, 0.0);
        }
        b'8' => {
            pen.ring(0.03, 0.43, (0.76, 0.77), (0.53, 1.0));
            pen.ring(0.0, 0.46, (0.26, 0.27), (0.0, 0.53));
        }
        _ => {
            pen.from(0.03, 0.20);
            pen.upright(0.23, 0.0);
            pen.level(0.46, 0.32);
            pen.to(0.46, 0.71);
            pen.upright(0.23, 1.0);
            pen.level(0.0, 0.71);
            pen.upright(0.23, 0.43);
            pen.level(0.46, 0.68);
            pen.done();
        }
    }
    pen
}

fn first_capitals(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, false, width);
    match code {
        b'A' => {
            let mut pen = new(0.64);
            pen.slant(0.0, 0.0, 0.32, 1.0);
            pen.slant(0.64, 0.0, 0.32, 1.0);
            pen.line(0.14, 0.27, 0.50, 0.27);
            pen
        }
        b'B' => {
            let mut pen = new(0.50);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.from(0.0, 1.0);
            pen.to(0.26, 1.0);
            pen.level(0.46, 0.77);
            pen.upright(0.26, 0.53);
            pen.to(0.0, 0.53);
            pen.done();
            pen.from(0.26, 0.53);
            pen.level(0.50, 0.27);
            pen.upright(0.26, 0.0);
            pen.to(0.0, 0.0);
            pen.done();
            pen
        }
        b'C' => {
            let mut pen = new(0.52);
            pen.from(0.52, 0.76);
            pen.upright(0.27, 1.0);
            pen.level(0.0, 0.68);
            pen.to(0.0, 0.32);
            pen.upright(0.27, 0.0);
            pen.level(0.52, 0.24);
            pen.done();
            pen
        }
        b'D' => {
            let mut pen = new(0.54);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.from(0.0, 1.0);
            pen.to(0.22, 1.0);
            pen.level(0.54, 0.66);
            pen.to(0.54, 0.34);
            pen.upright(0.22, 0.0);
            pen.to(0.0, 0.0);
            pen.done();
            pen
        }
        b'E' => {
            let mut pen = new(0.44);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.0, 1.0, 0.44, 1.0);
            pen.line(0.0, 0.52, 0.38, 0.52);
            pen.line(0.0, 0.0, 0.44, 0.0);
            pen
        }
        b'F' => {
            let mut pen = new(0.43);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.0, 1.0, 0.43, 1.0);
            pen.line(0.0, 0.50, 0.37, 0.50);
            pen
        }
        b'G' => {
            let mut pen = new(0.54);
            pen.from(0.53, 0.77);
            pen.upright(0.27, 1.0);
            pen.level(0.0, 0.68);
            pen.to(0.0, 0.32);
            pen.upright(0.27, 0.0);
            pen.level(0.54, 0.28);
            pen.to(0.54, 0.46);
            pen.done();
            pen.line(0.32, 0.46, 0.54, 0.46);
            pen
        }
        b'H' => {
            let mut pen = new(0.54);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.54, 0.0, 0.54, 1.0);
            pen.line(0.0, 0.52, 0.54, 0.52);
            pen
        }
        b'I' => {
            let mut pen = new(0.0);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen
        }
        b'J' => {
            let mut pen = new(0.40);
            pen.from(0.40, 1.0);
            pen.to(0.40, 0.28);
            pen.upright(0.19, 0.0);
            pen.level(0.0, 0.22);
            pen.done();
            pen
        }
        b'K' => {
            let mut pen = new(0.52);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.slant(0.0, 0.32, 0.49, 1.0);
            pen.slant(0.17, 0.56, 0.52, 0.0);
            pen
        }
        b'L' => {
            let mut pen = new(0.42);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.0, 0.0, 0.42, 0.0);
            pen
        }
        _ => {
            let mut pen = new(0.68);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.68, 0.0, 0.68, 1.0);
            pen.slant(0.0, 1.0, 0.34, 0.28);
            pen.slant(0.68, 1.0, 0.34, 0.28);
            pen
        }
    }
}

fn last_capitals(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, false, width);
    match code {
        b'N' => {
            let mut pen = new(0.54);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.line(0.54, 0.0, 0.54, 1.0);
            pen.slant(0.0, 1.0, 0.54, 0.0);
            pen
        }
        b'O' => {
            let mut pen = new(0.56);
            pen.ring(0.0, 0.56, (0.33, 0.67), (0.0, 1.0));
            pen
        }
        b'P' | b'R' => {
            let mut pen = new(0.50);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.from(0.0, 1.0);
            pen.to(0.26, 1.0);
            pen.level(0.49, 0.73);
            pen.upright(0.26, 0.46);
            pen.to(0.0, 0.46);
            pen.done();
            if code == b'R' {
                pen.slant(0.24, 0.46, 0.50, 0.0);
            }
            pen
        }
        b'Q' => {
            let mut pen = new(0.58);
            pen.ring(0.0, 0.56, (0.33, 0.67), (0.0, 1.0));
            pen.slant(0.35, 0.26, 0.58, 0.0);
            pen
        }
        b'S' => {
            let mut pen = new(0.48);
            pen.from(0.46, 0.80);
            pen.upright(0.24, 1.0);
            pen.level(0.02, 0.76);
            pen.upright(0.24, 0.52);
            pen.level(0.48, 0.26);
            pen.upright(0.24, 0.0);
            pen.level(0.0, 0.20);
            pen.done();
            pen
        }
        b'T' => {
            let mut pen = new(0.54);
            pen.line(0.0, 1.0, 0.54, 1.0);
            pen.line(0.27, 0.0, 0.27, 1.0);
            pen
        }
        b'U' => {
            let mut pen = new(0.54);
            pen.from(0.0, 1.0);
            pen.to(0.0, 0.32);
            pen.upright(0.27, 0.0);
            pen.level(0.54, 0.32);
            pen.to(0.54, 1.0);
            pen.done();
            pen
        }
        b'V' => {
            let mut pen = new(0.60);
            pen.slant(0.0, 1.0, 0.30, 0.0);
            pen.slant(0.60, 1.0, 0.30, 0.0);
            pen
        }
        b'W' => {
            let mut pen = new(0.92);
            pen.slant(0.0, 1.0, 0.23, 0.0);
            pen.slant(0.46, 1.0, 0.23, 0.0);
            pen.slant(0.46, 1.0, 0.69, 0.0);
            pen.slant(0.92, 1.0, 0.69, 0.0);
            pen
        }
        b'X' => {
            let mut pen = new(0.56);
            pen.slant(0.0, 0.0, 0.56, 1.0);
            pen.slant(0.0, 1.0, 0.56, 0.0);
            pen
        }
        b'Y' => {
            let mut pen = new(0.58);
            pen.slant(0.0, 1.0, 0.29, 0.42);
            pen.slant(0.58, 1.0, 0.29, 0.42);
            pen.line(0.29, 0.0, 0.29, 0.42);
            pen
        }
        _ => {
            let mut pen = new(0.50);
            pen.line(0.0, 1.0, 0.50, 1.0);
            pen.line(0.0, 0.0, 0.50, 0.0);
            pen.slant(0.0, 0.0, 0.50, 1.0);
            pen
        }
    }
}

fn first_letters(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, true, width);
    match code {
        b'a' => {
            let mut pen = new(0.40);
            pen.from(0.02, 0.80);
            pen.upright(0.20, 1.0);
            pen.level(0.40, 0.68);
            pen.to(0.40, 0.0);
            pen.done();
            pen.from(0.40, 0.58);
            pen.to(0.20, 0.58);
            pen.level(0.0, 0.29);
            pen.upright(0.18, 0.0);
            pen.level(0.40, 0.28);
            pen.done();
            pen
        }
        b'b' => {
            let mut pen = new(0.44);
            pen.line(0.0, 0.0, 0.0, 2.0);
            pen.ring(0.0, 0.44, (0.40, 0.60), (0.0, 1.0));
            pen
        }
        b'c' => {
            let mut pen = new(0.40);
            pen.from(0.40, 0.74);
            pen.upright(0.21, 1.0);
            pen.level(0.0, 0.60);
            pen.to(0.0, 0.40);
            pen.upright(0.21, 0.0);
            pen.level(0.40, 0.26);
            pen.done();
            pen
        }
        b'd' => {
            let mut pen = new(0.44);
            pen.line(0.44, 0.0, 0.44, 2.0);
            pen.ring(0.0, 0.44, (0.40, 0.60), (0.0, 1.0));
            pen
        }
        b'e' => {
            let mut pen = new(0.43);
            pen.line(0.0, 0.50, 0.43, 0.50);
            pen.from(0.43, 0.50);
            pen.to(0.43, 0.62);
            pen.upright(0.215, 1.0);
            pen.level(0.0, 0.60);
            pen.to(0.0, 0.40);
            pen.upright(0.23, 0.0);
            pen.to(0.38, 0.0);
            pen.done();
            pen
        }
        b'f' => {
            let mut pen = new(0.28);
            pen.from(0.28, 2.0);
            pen.to(0.25, 2.0);
            pen.level(0.09, 1.3);
            pen.to(0.09, 0.0);
            pen.done();
            pen.line(0.0, 1.0, 0.26, 1.0);
            pen
        }
        b'g' => {
            let mut pen = new(0.44);
            pen.ring(0.0, 0.44, (0.40, 0.60), (0.0, 1.0));
            pen.from(0.44, 1.0);
            pen.to(0.44, 0.0);
            pen.upright(0.22, -1.0);
            pen.to(0.05, -1.0);
            pen.done();
            pen
        }
        b'h' => {
            let mut pen = new(0.42);
            pen.line(0.0, 0.0, 0.0, 2.0);
            arch(&mut pen, 0.0, 0.42);
            pen
        }
        b'i' => {
            let mut pen = new(0.0);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.dot(0.0, 2.0);
            pen
        }
        b'j' => {
            let mut pen = new(0.14);
            pen.from(0.14, 1.0);
            pen.to(0.14, 0.0);
            pen.upright(0.0, -1.0);
            pen.done();
            pen.dot(0.14, 2.0);
            pen
        }
        b'k' => {
            let mut pen = new(0.42);
            pen.line(0.0, 0.0, 0.0, 2.0);
            pen.slant(0.0, 0.24, 0.39, 1.0);
            pen.slant(0.13, 0.54, 0.42, 0.0);
            pen
        }
        b'l' => {
            let mut pen = new(0.13);
            pen.from(0.0, 2.0);
            pen.to(0.0, 0.34);
            pen.upright(0.13, 0.0);
            pen.done();
            pen
        }
        _ => {
            let mut pen = new(0.70);
            pen.line(0.0, 0.0, 0.0, 1.0);
            arch(&mut pen, 0.0, 0.35);
            arch(&mut pen, 0.35, 0.70);
            pen
        }
    }
}

/// From a stem at `left` over to a leg at `right`.
fn arch(pen: &mut Pen, left: f64, right: f64) {
    pen.from(left, 0.56);
    pen.upright(0.5 * (left + right) + 0.01, 1.0);
    pen.level(right, 0.60);
    pen.to(right, 0.0);
    pen.done();
}

fn last_letters(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, true, width);
    match code {
        b'n' => {
            let mut pen = new(0.42);
            pen.line(0.0, 0.0, 0.0, 1.0);
            arch(&mut pen, 0.0, 0.42);
            pen
        }
        b'o' => {
            let mut pen = new(0.45);
            pen.ring(0.0, 0.45, (0.40, 0.60), (0.0, 1.0));
            pen
        }
        b'p' => {
            let mut pen = new(0.44);
            pen.line(0.0, -1.0, 0.0, 1.0);
            pen.ring(0.0, 0.44, (0.40, 0.60), (0.0, 1.0));
            pen
        }
        b'q' => {
            let mut pen = new(0.44);
            pen.line(0.44, -1.0, 0.44, 1.0);
            pen.ring(0.0, 0.44, (0.40, 0.60), (0.0, 1.0));
            pen
        }
        b'r' => {
            let mut pen = new(0.26);
            pen.line(0.0, 0.0, 0.0, 1.0);
            pen.from(0.0, 0.52);
            pen.upright(0.22, 1.0);
            pen.to(0.26, 1.0);
            pen.done();
            pen
        }
        b's' => {
            let mut pen = new(0.38);
            // Its ends stay level, or a very small one would close up.
            pen.from(0.34, 1.0);
            pen.to(0.19, 1.0);
            pen.level(0.0, 0.76);
            pen.upright(0.17, 0.52);
            pen.to(0.21, 0.52);
            pen.level(0.38, 0.26);
            pen.upright(0.19, 0.0);
            pen.to(0.02, 0.0);
            pen.done();
            pen
        }
        b't' => {
            let mut pen = new(0.27);
            pen.from(0.09, 1.7);
            pen.to(0.09, 0.34);
            pen.upright(0.23, 0.0);
            pen.to(0.27, 0.0);
            pen.done();
            pen.line(0.0, 1.0, 0.27, 1.0);
            pen
        }
        b'u' => {
            let mut pen = new(0.42);
            pen.line(0.42, 0.0, 0.42, 1.0);
            pen.from(0.0, 1.0);
            pen.to(0.0, 0.40);
            pen.upright(0.20, 0.0);
            pen.level(0.42, 0.44);
            pen.done();
            pen
        }
        b'v' => {
            let mut pen = new(0.46);
            pen.slant(0.0, 1.0, 0.23, 0.0);
            pen.slant(0.46, 1.0, 0.23, 0.0);
            pen
        }
        b'w' => {
            let mut pen = new(0.72);
            pen.slant(0.0, 1.0, 0.18, 0.0);
            pen.slant(0.36, 1.0, 0.18, 0.0);
            pen.slant(0.36, 1.0, 0.54, 0.0);
            pen.slant(0.72, 1.0, 0.54, 0.0);
            pen
        }
        b'x' => {
            let mut pen = new(0.44);
            pen.slant(0.0, 0.0, 0.44, 1.0);
            pen.slant(0.0, 1.0, 0.44, 0.0);
            pen
        }
        b'y' => {
            let mut pen = new(0.46);
            pen.slant(0.0, 1.0, 0.23, 0.0);
            pen.slant(0.46, 1.0, 0.13, -1.0);
            pen
        }
        _ => {
            let mut pen = new(0.38);
            pen.line(0.0, 1.0, 0.38, 1.0);
            pen.line(0.0, 0.0, 0.38, 0.0);
            pen.slant(0.0, 0.0, 0.38, 1.0);
            pen
        }
    }
}

fn mark(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, false, width);
    match code {
        b'.' => {
            let mut pen = new(0.0);
            pen.dot(0.0, 0.0);
            pen
        }
        b',' => {
            let mut pen = new(0.05);
            pen.dot(0.05, 0.0);
            pen.slant(0.05, 0.0, 0.0, -0.6);
            pen
        }
        b':' => {
            let mut pen = new(0.0);
            pen.dot(0.0, 0.08);
            pen.dot(0.0, 0.62);
            pen
        }
        b';' => {
            let mut pen = new(0.05);
            pen.dot(0.05, 0.62);
            pen.dot(0.05, 0.0);
            pen.slant(0.05, 0.0, 0.0, -0.6);
            pen
        }
        b'!' => {
            let mut pen = new(0.0);
            pen.line(0.0, 0.36, 0.0, 1.0);
            pen.dot(0.0, 0.0);
            pen
        }
        b'-' => {
            let mut pen = new(0.28);
            pen.line(0.0, 0.44, 0.28, 0.44);
            pen
        }
        b'_' => {
            let mut pen = new(0.46);
            pen.line(0.0, -0.4, 0.46, -0.4);
            pen
        }
        b'+' => {
            let mut pen = new(0.44);
            pen.line(0.0, 0.46, 0.44, 0.46);
            pen.line(0.22, 0.20, 0.22, 0.72);
            pen
        }
        b'=' => {
            let mut pen = new(0.44);
            pen.line(0.0, 0.32, 0.44, 0.32);
            pen.line(0.0, 0.62, 0.44, 0.62);
            pen
        }
        b'\'' => {
            let mut pen = new(0.0);
            pen.line(0.0, 0.80, 0.0, 1.0);
            pen
        }
        b'"' => {
            let mut pen = new(0.24);
            pen.line(0.0, 0.80, 0.0, 1.0);
            pen.line(0.24, 0.80, 0.24, 1.0);
            pen
        }
        b'`' => {
            let mut pen = new(0.14);
            pen.slant(0.0, 1.0, 0.14, 0.84);
            pen
        }
        b'*' => {
            let mut pen = new(0.36);
            pen.line(0.18, 0.58, 0.18, 1.0);
            pen.slant(0.0, 0.68, 0.36, 0.90);
            pen.slant(0.0, 0.90, 0.36, 0.68);
            pen
        }
        b'(' | b')' => bracket(code == b'(', new(0.17)),
        b'[' | b']' => {
            let mut pen = new(0.17);
            let x = if code == b'[' { 0.0 } else { 0.17 };
            pen.line(x, -0.3, x, 1.0);
            pen.line(0.0, 1.0, 0.17, 1.0);
            pen.line(0.0, -0.3, 0.17, -0.3);
            pen
        }
        _ => rare_mark(code, measures),
    }
}

fn bracket(is_opening: bool, mut pen: Pen) -> Pen {
    let (tip, back) = if is_opening { (0.17, 0.0) } else { (0.0, 0.17) };
    pen.from(tip, 1.0);
    pen.bend(back, 0.82, back, 0.50);
    pen.to(back, 0.28);
    pen.bend(back, 0.0, tip, -0.3);
    pen.done();
    pen
}

fn rare_mark(code: u8, measures: Measures) -> Pen {
    let new = |width: f64| Pen::new(measures, false, width);
    match code {
        b'/' => {
            let mut pen = new(0.36);
            pen.slant(0.0, 0.0, 0.36, 1.0);
            pen
        }
        b'\\' => {
            let mut pen = new(0.36);
            pen.slant(0.0, 1.0, 0.36, 0.0);
            pen
        }
        b'|' => {
            let mut pen = new(0.0);
            pen.line(0.0, -0.4, 0.0, 1.0);
            pen
        }
        b'<' | b'>' => {
            let mut pen = new(0.40);
            let (tip, back) = if code == b'<' { (0.0, 0.40) } else { (0.40, 0.0) };
            pen.slant(tip, 0.46, back, 0.76);
            pen.slant(tip, 0.46, back, 0.16);
            pen
        }
        b'^' => {
            let mut pen = new(0.44);
            pen.slant(0.0, 0.52, 0.22, 1.0);
            pen.slant(0.44, 0.52, 0.22, 1.0);
            pen
        }
        b'~' => {
            let mut pen = new(0.48);
            pen.from(0.0, 0.38);
            pen.upright(0.13, 0.54);
            pen.bend(0.20, 0.54, 0.24, 0.46);
            pen.bend(0.28, 0.38, 0.35, 0.38);
            pen.level(0.48, 0.54);
            pen.done();
            pen
        }
        b'#' => {
            let mut pen = new(0.56);
            pen.slant(0.11, 0.0, 0.21, 1.0);
            pen.slant(0.35, 0.0, 0.45, 1.0);
            pen.line(0.0, 0.30, 0.54, 0.30);
            pen.line(0.02, 0.70, 0.56, 0.70);
            pen
        }
        b'$' => {
            let mut pen = new(0.46);
            pen.from(0.44, 0.76);
            pen.upright(0.23, 0.90);
            pen.level(0.02, 0.71);
            pen.upright(0.23, 0.51);
            pen.level(0.46, 0.30);
            pen.upright(0.23, 0.10);
            pen.level(0.0, 0.24);
            pen.done();
            pen.line(0.23, -0.1, 0.23, 1.0);
            pen
        }
        b'%' => {
            let mut pen = new(0.78);
            pen.ring(0.0, 0.26, (0.74, 0.76), (0.52, 1.0));
            pen.ring(0.52, 0.78, (0.24, 0.26), (0.0, 0.48));
            pen.slant(0.20, 0.0, 0.58, 1.0);
            pen
        }
        b'&' => {
            let mut pen = new(0.60);
            pen.from(0.60, 0.0);
            pen.to(0.12, 0.66);
            pen.bend(0.02, 0.98, 0.26, 1.0);
            pen.bend(0.46, 0.98, 0.42, 0.74);
            pen.bend(0.38, 0.60, 0.18, 0.50);
            pen.bend(0.0, 0.42, 0.0, 0.25);
            pen.upright(0.23, 0.0);
            pen.bend(0.50, 0.0, 0.56, 0.42);
            pen.finish(End::Flat, End::Square);
            pen
        }
        b'@' => {
            let mut pen = new(0.84);
            pen.ring(0.26, 0.56, (0.42, 0.52), (0.24, 0.70));
            pen.from(0.56, 0.70);
            pen.to(0.56, 0.36);
            pen.upright(0.69, 0.24);
            pen.level(0.84, 0.50);
            pen.upright(0.42, 1.0);
            pen.level(0.0, 0.48);
            pen.upright(0.42, -0.2);
            pen.to(0.58, -0.2);
            pen.done();
            pen
        }
        b'{' | b'}' => {
            let mut pen = new(0.24);
            let (tip, back, spine) = if code == b'{' { (0.24, 0.0, 0.10) } else { (0.0, 0.24, 0.14) };
            pen.from(tip, 1.0);
            pen.level(spine, 0.84);
            pen.to(spine, 0.56);
            pen.upright(back, 0.42);
            pen.level(spine, 0.28);
            pen.to(spine, 0.10);
            pen.upright(tip, -0.3);
            pen.done();
            pen
        }
        _ => {
            let mut pen = new(0.40);
            pen.from(0.0, 0.78);
            pen.upright(0.20, 1.0);
            pen.level(0.40, 0.75);
            pen.bend(0.40, 0.60, 0.29, 0.52);
            pen.bend(0.19, 0.45, 0.19, 0.33);
            pen.done();
            pen.dot(0.19, 0.0);
            pen
        }
    }
}
