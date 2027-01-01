//! A list of rectangles that grows, and the measures that put them on whole pixels.

use super::face;
use super::sheet::{Cell, Dashes, Radar, Round, Sheet, Size, RADAR_CAR, WIDTH};
use tb_types::{Quad, Texture};

/// A drawing of the radar that is this many pixels smaller than what it is for will do.
const NEARLY: f64 = 0.5;

/// Linear red, green and blue, and how opaque.
pub type Colour = [f32; 4];

pub fn faded(colour: Colour, share: f32) -> Colour {
    let [red, green, blue, alpha] = colour;
    [red, green, blue, alpha * share]
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn area(x: f64, y: f64, w: f64, h: f64) -> Area {
    Area { x, y, w, h }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// Where the radar warns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quarter {
    Left,
    Right,
    Behind,
}

/// Units of the design, which are pixels in a window 1080 pixels high, turned into this window's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl Grid {
    /// Edges are rounded and not lengths, so that things which touch in the design also touch on the screen.
    pub fn area(&self, x: f64, y: f64, w: f64, h: f64) -> Area {
        let (left, top) = (self.across(x), self.down(y));
        area(left, top, self.across(x + w) - left, self.down(y + h) - top)
    }

    pub fn across(&self, x: f64) -> f64 {
        (self.x + self.scale * x).round()
    }

    pub fn down(&self, y: f64) -> f64 {
        (self.y + self.scale * y).round()
    }

    /// A thin line is never thinner than a pixel.
    pub fn line(&self, thickness: f64) -> f64 {
        (self.scale * thickness).round().max(1.0)
    }
}

/// Letters of one size, stretched if the image has none that fit.
#[derive(Clone, Copy)]
struct Style<'a> {
    size: &'a Size,
    stretch: f64,
}

pub struct Canvas<'a> {
    pub(super) sheet: &'a Sheet,
    letters: Texture,
    /// Of the window.
    width: f64,
    height: f64,
    quads: Vec<Quad>,
}

impl<'a> Canvas<'a> {
    pub fn new(sheet: &'a Sheet, letters: Texture, width: f64, height: f64) -> Canvas<'a> {
        Canvas { sheet, letters, width, height, quads: Vec::with_capacity(512) }
    }

    /// An empty one with the same letters, for a window of another size.
    pub fn of_size(&self, width: f64, height: f64) -> Canvas<'a> {
        Canvas::new(self.sheet, self.letters, width, height)
    }

    pub fn into_quads(self) -> Vec<Quad> {
        self.quads
    }

    /// How many rectangles there are so far.
    pub fn count(&self) -> usize {
        self.quads.len()
    }

    pub fn window(&self) -> Area {
        area(0.0, 0.0, self.width, self.height)
    }

    /// The part of `place` that is in the window, or `None`. Every quad comes through here.
    fn visible(&self, place: Area) -> Option<Area> {
        let (left, top) = (place.x.max(0.0), place.y.max(0.0));
        let (right, bottom) = ((place.x + place.w).min(self.width), (place.y + place.h).min(self.height));
        if right > left && bottom > top { Some(area(left, top, right - left, bottom - top)) } else { None }
    }

    pub fn fill(&mut self, place: Area, colour: Colour) {
        if let Some(seen) = self.visible(place) {
            self.quads.push(Quad::plain(seen.x as f32, seen.y as f32, seen.w as f32, seen.h as f32, colour));
        }
    }

    /// The part of the image in `cell`, stretched over `place`.
    pub(super) fn picture(&mut self, place: Area, cell: Cell, colour: Colour) {
        self.mirrored(place, cell, false, false, colour);
    }

    /// The same with left and right swapped, or above and below.
    fn mirrored(&mut self, place: Area, cell: Cell, swaps_sides: bool, swaps_ends: bool, colour: Colour) {
        let Some(seen) = self.visible(place) else {
            return;
        };
        let (across, down) = (cell.width as f64 / place.w, cell.height as f64 / place.h);
        let (left, top) = (cell.x as f64 + (seen.x - place.x) * across, cell.y as f64 + (seen.y - place.y) * down);
        let (mut right, mut bottom) = (left + seen.w * across, top + seen.h * down);
        let (mut left, mut top) = (left, top);
        if swaps_sides {
            let sum = (2 * cell.x + cell.width) as f64;
            (left, right) = (sum - left, sum - right);
        }
        if swaps_ends {
            let sum = (2 * cell.y + cell.height) as f64;
            (top, bottom) = (sum - top, sum - bottom);
        }
        let (width, height) = (WIDTH as f64, self.sheet.height as f64);
        let part = [(left / width) as f32, (top / height) as f32, (right / width) as f32, (bottom / height) as f32];
        let place = [seen.x as f32, seen.y as f32, seen.w as f32, seen.h as f32];
        self.quads.push(Quad::textured(place, part, colour, self.letters));
    }

    pub fn disc(&mut self, x: f64, y: f64, radius: f64, colour: Colour) {
        if let Some(round) = nearest(&self.sheet.discs, radius) {
            let cell = round.cell;
            self.picture(area(x - radius, y - radius, 2.0 * radius, 2.0 * radius), cell, colour);
        }
    }

    /// A short line with round ends, whose middle is at `x` and `y`. It is `DASH_LENGTH` thicknesses long, and `way` is
    /// its direction in `DASH_WAYS`.
    pub fn dash(&mut self, x: f64, y: f64, way: usize, thickness: f64, colour: Colour) {
        let mut found: Option<&Dashes> = None;
        for dashes in &self.sheet.dashes {
            if found.is_none() || dashes.thickness as f64 >= 0.95 * thickness {
                found = Some(dashes);
            }
        }
        if let Some(dashes) = found {
            if way < dashes.cells.len() {
                let cell = dashes.cells[way];
                let side = cell.width as f64 * thickness / dashes.thickness as f64;
                self.picture(area(x - 0.5 * side, y - 0.5 * side, side, side), cell, colour);
            }
        }
    }

    /// The g-meter's face, and the radius that it got: one that the image has, if one is about as large.
    pub fn dial(&mut self, x: f64, y: f64, radius: f64, colour: Colour) -> f64 {
        for round in &self.sheet.dials {
            let drawn = round.radius as f64;
            // Half a pixel more than the design has is no harm.
            if drawn <= radius + 0.5 && drawn > 0.75 * radius {
                self.picture(area(x - drawn, y - drawn, 2.0 * drawn, 2.0 * drawn), round.cell, colour);
                return drawn;
            }
        }
        if let Some(round) = nearest(&self.sheet.dials, radius) {
            self.picture(area(x - radius, y - radius, 2.0 * radius, 2.0 * radius), round.cell, colour);
        }
        radius
    }

    /// The radar's disc, which is fainter towards its edge. It is sharpest on whole pixels.
    pub fn radar(&mut self, x: f64, y: f64, radius: f64, colour: Colour) {
        let Some(radar) = self.radar_for(radius) else { return };
        // Without the pixel beyond the middle.
        let Cell { x: left, y: top, width, height } = radar.quarter;
        let cell = Cell { x: left + 1, y: top + 1, width: width - 1, height: height - 1 };
        for (is_left, is_above) in [(true, true), (false, true), (true, false), (false, false)] {
            let place = area(if is_left { x - radius } else { x }, if is_above { y - radius } else { y }, radius, radius);
            self.mirrored(place, cell, is_left, is_above, colour);
        }
    }

    /// A quarter of the rim of the radar around `x` and `y`, with a fainter field inside of it.
    pub fn warning(&mut self, x: f64, y: f64, radius: f64, quarter: Quarter, colour: Colour) {
        let Some(radar) = self.radar_for(radius) else { return };
        let scale = radius / radar.radius as f64;
        let cell = if quarter == Quarter::Behind { radar.behind } else { radar.side };
        let (w, h) = (scale * cell.width as f64, scale * cell.height as f64);
        let place = match quarter {
            Quarter::Left => area(x - radius, y - 0.5 * h, w, h),
            Quarter::Right => area(x + radius - w, y - 0.5 * h, w, h),
            Quarter::Behind => area(x - 0.5 * w, y + radius - h, w, h),
        };
        self.mirrored(place, cell, quarter == Quarter::Left, false, colour);
    }

    /// A car on the radar with its middle at `x` and `y`, so many pixels long and wide as `RADAR_CAR` says. It points up,
    /// turned to the left by `turn` in rad.
    pub fn car(&mut self, x: f64, y: f64, length: f64, turn: f64, colour: Colour) {
        let radius = length / RADAR_CAR.0;
        let Some(radar) = self.radar_for(radius) else { return };
        // Its two ends look the same, so half a turn changes nothing.
        let quarters = turn / std::f64::consts::FRAC_PI_2;
        let quarters = quarters - 2.0 * (0.5 * quarters).round();
        let steps = radar.cars.len().saturating_sub(1);
        // What isn't a number becomes 0.
        let way = (quarters.abs() * steps as f64).round() as usize;
        let Some(cell) = radar.cars.get(way.min(steps)).copied() else { return };
        let scale = radius / radar.radius as f64;
        let (w, h) = (scale * cell.width as f64, scale * cell.height as f64);
        self.mirrored(area(x - 0.5 * w, y - 0.5 * h, w, h), cell, quarters < 0.0, false, colour);
    }

    /// The game's sign, `width` pixels wide, on the baseline `y`.
    pub fn sign(&mut self, x: f64, y: f64, width: f64, first: Colour, second: Colour) {
        let sheet: &'a Sheet = self.sheet;
        let mut found = None;
        for sign in &sheet.signs {
            if found.is_none() || sign.parts[0].width as f64 + NEARLY >= width {
                found = Some(sign);
            }
        }
        let Some(sign) = found else { return };
        for (cell, colour) in sign.parts.into_iter().zip([first, second]) {
            // One of about this size stays as it is, and so sharp.
            let drawn = if (width - cell.width as f64).abs() < 1.0 { cell.width as f64 } else { width };
            let high = drawn * cell.height as f64 / cell.width as f64;
            self.picture(area(x, y - high.round(), drawn, high), cell, colour);
        }
    }

    /// The smallest that is at least as large or nearly so, or the largest.
    fn radar_for(&self, radius: f64) -> Option<&'a Radar> {
        let sheet: &'a Sheet = self.sheet;
        let mut found = None;
        for radar in &sheet.radars {
            if found.is_none() || radar.radius as f64 + NEARLY >= radius {
                found = Some(radar);
            }
        }
        found.filter(|_| radius > 0.0 && radius.is_finite())
    }

    /// A rectangle with round corners.
    pub fn panel(&mut self, place: Area, radius: f64, colour: Colour) {
        let r = radius.round().min((0.5 * place.w).floor()).min((0.5 * place.h).floor()).max(0.0);
        let Area { x, y, w, h } = place;
        let Some(round) = nearest(&self.sheet.discs, r) else {
            return;
        };
        if r < 2.0 {
            self.fill(place, colour);
            return;
        }
        let corner = round.cell;
        let half = corner.width / 2;
        let part = |right: u32, down: u32| Cell {
            x: corner.x + right * half,
            y: corner.y + down * half,
            width: half,
            height: half,
        };
        self.picture(area(x, y, r, r), part(0, 0), colour);
        self.picture(area(x + w - r, y, r, r), part(1, 0), colour);
        self.picture(area(x, y + h - r, r, r), part(0, 1), colour);
        self.picture(area(x + w - r, y + h - r, r, r), part(1, 1), colour);
        self.fill(area(x + r, y, w - 2.0 * r, r), colour);
        self.fill(area(x, y + r, w, h - 2.0 * r), colour);
        self.fill(area(x + r, y + h - r, w - 2.0 * r, r), colour);
    }

    /// The largest letters that aren't higher than `capital` and have every character of `text`, or of any text if it is
    /// empty.
    fn style(&self, text: &str, capital: f64) -> Option<Style<'a>> {
        let sheet: &'a Sheet = self.sheet;
        let mut found: Option<Style<'a>> = None;
        for size in &sheet.sizes {
            if !size.is_full && (text.is_empty() || !has_all(size, text)) {
                continue;
            }
            let height = size.measures.capital;
            if height <= capital {
                // If this is the first, the letters asked for are larger than all in the image.
                let stretch = if found.is_none() && capital > 1.25 * height { capital / height } else { 1.0 };
                return Some(Style { size, stretch });
            }
            found = Some(Style { size, stretch: capital / height });
        }
        found
    }

    /// How wide `text` gets, in pixels.
    pub fn measure(&self, text: &str, capital: f64) -> f64 {
        match self.style(text, capital) {
            Some(style) => width_of(&style, text),
            None => 0.0,
        }
    }

    /// How much wider a text gets by this character, in pixels. All of `face`'s sizes have it, or a question mark.
    pub fn width_of_letter(&self, letter: char, capital: f64) -> f64 {
        match self.style("", capital) {
            Some(style) => advance(&style, face::code_of(letter)),
            None => 0.0,
        }
    }

    /// `capital`, or less if `text` would get wider than `width` with it.
    pub fn fitting(&self, text: &str, capital: f64, width: f64) -> f64 {
        let mut capital = capital;
        // Small letters are wider for their height, so once may not be enough.
        for _ in 0..6 {
            let wide = self.measure(text, capital);
            if !(wide > width) {
                break;
            }
            capital = capital * width.max(0.0) / wide;
        }
        capital
    }

    /// Writes `text` in capitals of about `capital` pixels, on the baseline `y`.
    pub fn text(&mut self, x: f64, y: f64, align: Align, capital: f64, text: &str, colour: Colour) {
        let Some(style) = self.style(text, capital) else {
            return;
        };
        let width = width_of(&style, text);
        let mut at = match align {
            Align::Left => x,
            Align::Centre => (x - 0.5 * width).round(),
            Align::Right => x - width,
        };
        let measures = style.size.measures;
        for letter in text.chars() {
            let code = face::code_of(letter);
            if let Some(cell) = style.size.cell(code) {
                let place = area(
                    at + style.stretch * measures.bearing(),
                    y - style.stretch * measures.capital,
                    style.stretch * cell.width as f64,
                    style.stretch * cell.height as f64,
                );
                self.picture(place, cell, colour);
            }
            at += advance(&style, code);
        }
    }

    /// Writes `text` with the middle of its capitals at `y`.
    pub fn text_across(&mut self, x: f64, y: f64, align: Align, capital: f64, text: &str, colour: Colour) {
        let Some(style) = self.style(text, capital) else {
            return;
        };
        let height = style.stretch * style.size.measures.capital;
        self.text(x, (y + 0.5 * height).round(), align, capital, text, colour);
    }
}

fn has_all(size: &Size, text: &str) -> bool {
    for letter in text.chars() {
        let code = face::code_of(letter);
        if code != b' ' && size.cell(code).is_none() {
            return false;
        }
    }
    true
}

fn advance(style: &Style<'_>, code: u8) -> f64 {
    let measures = style.size.measures;
    match style.size.cell(code) {
        Some(cell) => style.stretch * (cell.width as f64 + 2.0 * measures.bearing()),
        None => style.stretch * measures.space(),
    }
}

fn width_of(style: &Style<'_>, text: &str) -> f64 {
    let mut width = 0.0;
    for letter in text.chars() {
        width += advance(style, face::code_of(letter));
    }
    width
}

/// The smallest that is at least as large, or the largest.
fn nearest(rounds: &[Round], radius: f64) -> Option<&Round> {
    let mut found = None;
    for round in rounds {
        if found.is_none() || round.radius as f64 >= radius {
            found = Some(round);
        }
    }
    found
}
