//! The curtain as rectangles.

use super::{Curtain, Facts, Shown};
use canvas::{area, cleaned, faded, Align, Area, Canvas, Colour, Grid, CORNER, INK, ORANGE, PANEL, QUIET};
use tb_types::Quad;

/// Of the outline's line on the card, in units of the design.
pub(super) const THICKNESS: f64 = 2.0;

/// Behind everything while there is no world.
pub const DARK: Colour = [0.012, 0.014, 0.018, 1.0];
/// The line where the orange one hasn't come yet. It is opaque, since its dashes overlap.
const RAIL: Colour = [0.17, 0.18, 0.20, 1.0];

const DESIGN_HEIGHT: f64 = 1080.0;
/// Text that is larger than this share of its design is read well in a small window.
const LEAST_SCALE: f64 = 0.75;
/// Between the card and the window's edges.
const MARGIN: f64 = 48.0;
const PAD: f64 = 28.0;
/// As wide as the menu's.
const CARD: (f64, f64) = (410.0, 332.0);
/// For the outline on the card, below the texts.
const CARD_MAP: (f64, f64) = (300.0, 164.0);
const CARD_NAME: f64 = 18.0;
const CARD_ABOUT: f64 = 12.0;
/// For the large outline, as shares of the free part of the window.
const LARGE_MAP: (f64, f64) = (0.5, 0.52);
const LARGE_NAME: f64 = 30.0;
const LARGE_ABOUT: f64 = 15.0;

pub(super) fn about(facts: &Facts) -> String {
    let length = if facts.length.is_finite() { format!("{:.2} km", 1e-3 * facts.length) } else { String::new() };
    match facts.corners {
        Some(corners) if !length.is_empty() => format!("{length}, {corners} corners"),
        _ => length,
    }
}

/// Slow at both ends.
fn eased(share: f64) -> f64 {
    share * share * (3.0 - 2.0 * share)
}

fn between(from: f64, to: f64, share: f64) -> f64 {
    from + share * (to - from)
}

/// `inside` with the shape of `size`, as large as it can be, in the middle.
fn fitted(size: (f64, f64), inside: Area) -> (f64, f64, f64) {
    let scale = (inside.w / size.0.max(1.0)).min(inside.h / size.1.max(1.0));
    (inside.x + 0.5 * (inside.w - scale * size.0), inside.y + 0.5 * (inside.h - scale * size.1), scale)
}

/// Of a page's rectangles, how far to the right they go. What darkens the whole window behind it doesn't count, nor does what
/// begins at `apart` or further right.
fn right_end(page: &[Quad], width: f64, apart: f64) -> f64 {
    let is_shade = |quad: &Quad| quad.x <= 0.0 && (quad.x + quad.w) as f64 >= width && quad.colour[..3] == [0.0; 3];
    page.iter().filter(|quad| !is_shade(quad) && (quad.x as f64) < apart).map(|quad| (quad.x + quad.w) as f64).fold(0.0, f64::max)
}

impl Curtain {
    /// What darkens the world, behind the page. `beside` is how much of the window is on both sides of the middle monitor
    /// if there are three, whose corner the places count from.
    pub fn behind(&self, size: (u32, u32), beside: (u32, u32)) -> Option<Quad> {
        let (left, right) = (beside.0 as f32, beside.1 as f32);
        let colour = faded(DARK, eased(self.darkness) as f32);
        (self.darkness > 0.0).then(|| Quad::plain(-left, 0.0, left + size.0 as f32 + right, size.1 as f32, colour))
    }

    /// The page as it is to be drawn now: at the start of the game it comes with the world.
    pub fn page(&self, mut page: Vec<Quad>) -> Vec<Quad> {
        if self.is_first && self.darkness > 0.0 {
            let share = 1.0 - eased(self.darkness) as f32;
            for quad in &mut page {
                quad.colour[3] *= share;
            }
        }
        page
    }

    /// Everything in the dark: what darkens, the page that was open, and the outline.
    pub fn quads(&self, size: (u32, u32)) -> Vec<Quad> {
        let mut quads = self.page.clone();
        quads.extend(self.front(size, &self.page, self.has_card));
        quads
    }

    /// The outline: on its card if the page has one, large in the dark, or on its way from one to the other.
    pub fn front(&self, size: (u32, u32), page: &[Quad], has_card: bool) -> Vec<Quad> {
        let Some(track) = &self.track else { return Vec::new() };
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        let taken = right_end(page, width, self.apart);
        let scale = (height / DESIGN_HEIGHT).max(LEAST_SCALE);
        let card = Grid { x: width - scale * (MARGIN + CARD.0), y: height - scale * (MARGIN + CARD.1), scale };
        // A narrow window has no room beside the page.
        let has_card = has_card && card.x > taken + scale * 0.5 * MARGIN && card.y > 0.0;
        let growth = eased(self.growth);
        // At the start of the game, the page isn't there yet.
        let taken = if self.is_first { 0.0 } else { taken };
        // Without a card to go to, it goes with the dark.
        let there = if has_card { 1.0 } else { eased(self.darkness) as f32 };
        if !has_card && (growth <= 0.0 || there <= 0.0) || width - taken < scale * CARD_MAP.0 {
            return Vec::new();
        }
        let growth = if has_card { growth } else { 1.0 };
        // What is on the card is gone before the large words are there.
        let (small, large) = ((1.0 - 2.5 * growth).max(0.0) as f32, (2.5 * growth - 1.5).max(0.0) as f32 * there);
        if small > 0.0 {
            canvas.panel(card.area(0.0, 0.0, CARD.0, CARD.1), scale * CORNER, faded(PANEL, small));
            let room = CARD.0 - 2.0 * PAD;
            write(&mut canvas, card, (PAD, 50.0), Align::Left, CARD_NAME, room, &track.name, faded(INK, small));
            write(&mut canvas, card, (PAD, 80.0), Align::Left, CARD_ABOUT, room, &track.about, faded(QUIET, small));
            write(&mut canvas, card, (PAD, 106.0), Align::Left, CARD_ABOUT, room, &self.best, faded(QUIET, small));
        }
        let free = width - taken;
        let place = area(taken + 0.5 * (1.0 - LARGE_MAP.0) * free, 0.17 * height, LARGE_MAP.0 * free, LARGE_MAP.1 * height);
        if large > 0.0 {
            let grid = Grid { x: taken + 0.5 * free, y: place.y + place.h, scale };
            let room = 0.9 * free / scale;
            write(&mut canvas, grid, (0.0, 92.0), Align::Centre, LARGE_NAME, room, &track.name, faded(INK, large));
            write(&mut canvas, grid, (0.0, 130.0), Align::Centre, LARGE_ABOUT, room, &track.about, faded(QUIET, large));
        }
        let left = 0.5 * (CARD.0 - CARD_MAP.0);
        let on_card = card.area(left, CARD.1 - PAD - CARD_MAP.1, CARD_MAP.0, CARD_MAP.1);
        self.outline(&mut canvas, track, on_card, place, growth, there);
        canvas.into_quads()
    }

    fn outline(&self, canvas: &mut Canvas<'_>, track: &Shown, card: Area, large: Area, growth: f64, there: f32) {
        let Some(map) = &track.map else { return };
        let (from, to) = (fitted((map.width, map.height), card), fitted((map.width, map.height), large));
        let (x, y, scale) = (between(from.0, to.0, growth), between(from.1, to.1, growth), between(from.2, to.2, growth));
        if self.line < 1.0 {
            map.draw(canvas, x, y, scale, faded(RAIL, there), faded(RAIL, there));
        }
        let (across, down) = map.draw_share(canvas, x, y, scale, self.line, faded(ORANGE, there));
        for dash in &map.start {
            canvas.dash(x + scale * dash.x, y + scale * dash.y, dash.way, scale * THICKNESS, faded(INK, there));
        }
        if self.line < 1.0 {
            canvas.disc(across, down, 1.7 * scale * THICKNESS, faded(INK, there));
        }
    }
}

/// On the baseline of `place`, made smaller if it is wider than `room`, all in units of the design.
fn write(canvas: &mut Canvas<'_>, grid: Grid, place: (f64, f64), align: Align, capital: f64, room: f64, text: &str, colour: Colour) {
    let text = &cleaned(text).unwrap_or_default();
    let capital = canvas.fitting(text, grid.scale * capital, grid.scale * room);
    canvas.text(grid.across(place.0), grid.down(place.1), align, capital, text, colour);
}
