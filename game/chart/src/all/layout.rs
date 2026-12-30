//! Which block is where, and on which sheet.

use canvas::{Align, Area, Canvas, Colour, Grid, CORNER, INK, PANEL, QUIET};

use super::words::{self, SMALL, TEXT};
use super::{bars, curves, table, Block, Board};

/// The menu's own panel, but less of the picture shines through. Behind thin curves, the numbers on a dashboard would be in the way.
const BEHIND: Colour = [PANEL[0], PANEL[1], PANEL[2], 0.98];
/// A narrower place gets smaller letters, and a wider one isn't filled.
const LEAST_WIDTH: f64 = 640.0;
const MOST_WIDTH: f64 = 1100.0;
/// The window for which the sheets are made, and the board's place in it: beside the menu's widest page.
const DESIGN: (f64, f64) = (1920.0, 1080.0);
const DESIGN_WIDTH: f64 = 900.0;
const DESIGN_HEIGHT: f64 = 1016.0;
/// Nobody could read smaller letters.
const LEAST_SCALE: f64 = 0.45;
pub(super) const PAD: f64 = 28.0;
const TITLE: f64 = 22.0;
/// The title, and who made it.
const HEAD: f64 = 78.0;
const GAP: f64 = 26.0;

/// What the board has besides its blocks.
const AROUND: f64 = HEAD + 2.0 * PAD;

/// The least and the most that a block may be.
fn heights(canvas: &Canvas<'_>, block: &Block, width: f64, scale: f64) -> (f64, f64) {
    let only = |height: f64| (height, height);
    match block {
        Block::Text { title, text } => only(words::height(canvas, title, text, width, scale)),
        Block::Numbers(numbers) => only(words::height_of_numbers(canvas, numbers, width, scale)),
        Block::Chart(chart) => curves::heights(canvas, chart, width, scale),
        Block::Bars(of) => only(bars::height(of)),
        Block::Table(of) => only(table::height(of)),
    }
}

/// The first block of each sheet.
pub(super) fn spread(canvas: &Canvas<'_>, board: &Board) -> Vec<usize> {
    let canvas = canvas.of_size(DESIGN.0, DESIGN.1);
    let mut first = vec![0];
    let mut taken = 0.0;
    for (i, block) in board.blocks.iter().enumerate() {
        let least = heights(&canvas, block, DESIGN_WIDTH - 2.0 * PAD, 1.0).0;
        let with_it = if taken > 0.0 { taken + GAP + least } else { least };
        if taken > 0.0 && with_it > DESIGN_HEIGHT - AROUND {
            first.push(i);
            taken = least;
        } else {
            taken = with_it;
        }
    }
    first
}

/// The largest letters that a place may have, if what is on the board isn't too high for them.
fn largest_scale(canvas: &Canvas<'_>, place: Area) -> f64 {
    (canvas.window().h / DESIGN.1).min(place.w / LEAST_WIDTH)
}

pub(super) fn has_room(canvas: &Canvas<'_>, place: Area) -> bool {
    largest_scale(canvas, place).min(place.h / DESIGN_HEIGHT) >= LEAST_SCALE
}

/// The size of a unit in pixels, how wide the board is, and the least and the most of each of these blocks.
pub(super) fn sized(canvas: &Canvas<'_>, blocks: &[Block], place: Area) -> (f64, f64, Vec<(f64, f64)>) {
    let mut scale = largest_scale(canvas, place);
    loop {
        let width = (place.w / scale).min(MOST_WIDTH);
        let wanted: Vec<(f64, f64)> = blocks.iter().map(|block| heights(canvas, block, width - 2.0 * PAD, scale)).collect();
        // In a narrow place lines break sooner, so there the board is higher than where the sheets were made.
        if scale * (AROUND + least(&wanted)) <= place.h || scale < LEAST_SCALE {
            return (scale, width, wanted);
        }
        scale *= 0.96;
    }
}

fn least(wanted: &[(f64, f64)]) -> f64 {
    wanted.iter().map(|(least, _)| least).sum::<f64>() + GAP * wanted.len().saturating_sub(1) as f64
}

pub(super) fn draw(canvas: &mut Canvas<'_>, board: &Board, place: Area, sheet: usize) -> bool {
    let sheets = spread(canvas, board);
    let Some(&first) = sheets.get(sheet).filter(|_| has_room(canvas, place)) else { return false };
    let blocks = &board.blocks[first..sheets.get(sheet + 1).copied().unwrap_or(board.blocks.len())];
    let (scale, width, wanted) = sized(canvas, blocks, place);
    if scale < LEAST_SCALE {
        return false;
    }
    // What the blocks leave free goes to those that can use it.
    let (least, more) = (least(&wanted), wanted.iter().map(|(least, most)| most - least).sum::<f64>());
    let share = if more > 0.0 { ((place.h / scale - AROUND - least) / more).max(0.0).min(1.0) } else { 0.0 };

    let grid = Grid { x: place.x, y: place.y, scale };
    let inside = width - 2.0 * PAD;
    canvas.panel(grid.area(0.0, 0.0, width, AROUND + least + share * more), scale * CORNER, BEHIND);
    let number = if sheets.len() > 1 { format!("{} of {}", sheet + 1, sheets.len()) } else { String::new() };
    let beside = canvas.measure(&number, scale * TEXT) / scale;
    canvas.text(grid.across(width - PAD), grid.down(PAD + TITLE), Align::Right, scale * TEXT, &number, QUIET);
    let capital = canvas.fitting(&board.title, scale * TITLE, scale * (inside - beside - 20.0));
    canvas.text(grid.across(PAD), grid.down(PAD + TITLE), Align::Left, capital, &board.title, INK);
    let capital = canvas.fitting(&board.author, scale * SMALL, scale * inside);
    canvas.text(grid.across(PAD), grid.down(PAD + TITLE + 25.0), Align::Left, capital, &board.author, QUIET);

    let mut top = PAD + HEAD;
    for (block, (least, most)) in blocks.iter().zip(wanted) {
        let height = least + share * (most - least);
        let grid = Grid { x: grid.x + scale * PAD, y: grid.y + scale * top, scale };
        match block {
            Block::Text { title, text } => words::draw(canvas, &grid, title, text, inside),
            Block::Numbers(numbers) => words::draw_numbers(canvas, &grid, numbers, inside),
            Block::Chart(chart) => curves::draw(canvas, &grid, chart, inside, height),
            Block::Bars(of) => bars::draw(canvas, &grid, of, inside),
            Block::Table(of) => table::draw(canvas, &grid, of, inside),
        }
        top += height + GAP;
    }
    true
}
