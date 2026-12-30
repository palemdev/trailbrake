//! Pages of charts, bars, tables, large numbers and text, as rectangles on the screen.
//!
//! Everything here is plain data: a `Board` goes in, and quads come out. It knows no files, no track and nobody who makes
//! such pages. A board lays its blocks out by itself, one below the other, so that none covers another. What has no room
//! any more goes to the next sheet.
//!
//! Numbers in here are units of the design, which are pixels in a window 1080 pixels high.

mod bars;
mod curves;
mod layout;
mod table;
#[cfg(test)]
mod tests;
mod ticks;
mod words;

use canvas::{Area, Canvas, Colour, AMBER, GREEN, INK, QUIET};

/// What a colour says. They are the same on each page, so that the player soon knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The player's own drive.
    You,
    /// Who it is compared with.
    Other,
    Good,
    Bad,
    Quiet,
}

const BLUE: Colour = [0.12, 0.42, 1.0, 1.0];

impl Tone {
    pub const ALL: [Tone; 5] = [Tone::You, Tone::Other, Tone::Good, Tone::Bad, Tone::Quiet];

    pub fn colour(self) -> Colour {
        match self {
            Tone::You => INK,
            Tone::Other => BLUE,
            Tone::Good => GREEN,
            Tone::Bad => AMBER,
            Tone::Quiet => QUIET,
        }
    }
}

/// All texts have only characters that the typeface has: see `canvas::cleaned`.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub title: String,
    /// Below it, small: who made the page.
    pub author: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Either may be empty.
    /// With `\n` where a line has to end.
    Text { title: String, text: String },
    /// Large, beside each other.
    Numbers(Vec<Number>),
    Chart(Chart),
    Bars(Bars),
    Table(Table),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    /// Such as `28 m`.
    pub value: String,
    pub label: String,
    /// Below the label, small. Empty for nothing.
    pub detail: String,
    pub tone: Tone,
}

/// Curves over the way along the track.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub title: String,
    /// In m. All places in here are counted from its beginning.
    pub length: f64,
    pub names: Vec<Name>,
    /// Below each other, with the same way across.
    pub lanes: Vec<Lane>,
    pub spans: Vec<Span>,
    pub marks: Vec<Mark>,
}

/// One drive, whose curves are in all lanes.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    /// Such as `Speed, km/h`.
    pub title: String,
    pub curves: Vec<Curve>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// Of its drive, among the chart's names.
    pub name: usize,
    /// The places of the first and the last value. The others are spread evenly between them.
    pub from: f64,
    pub to: f64,
    pub values: Vec<f64>,
}

/// A piece of the way with a name, such as a corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub text: String,
    pub place: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bars {
    pub title: String,
    pub rows: Vec<Bar>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    /// It says how long the bar is. Below 0, it goes to the left.
    pub value: f64,
    /// Such as `+0.12 s`, at its end.
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    /// What a row lacks stays empty, and what it has too much isn't seen.
    pub rows: Vec<Vec<String>>,
}

/// How many sheets a board takes. They are the same ones in every window, so that whoever made the board knows them.
pub fn sheets(canvas: &Canvas<'_>, board: &Board) -> usize {
    layout::spread(canvas, board).len()
}

/// Whether this part of the canvas's window is large enough for letters that one can read. A full sheet may need more.
pub fn has_room(canvas: &Canvas<'_>, place: Area) -> bool {
    layout::has_room(canvas, place)
}

/// One sheet, from 0 on, in this part of the window. False if there is no such sheet or no room, and then it draws nothing.
pub fn draw(canvas: &mut Canvas<'_>, board: &Board, place: Area, sheet: usize) -> bool {
    layout::draw(canvas, board, place, sheet)
}
