//! Where everything on a page is, in units of the design. Drawing and pointing both go by it.

use super::page::{Item, Kind, Page, Place};
use canvas::{wrapped, Canvas, Grid};

/// Heights of a capital.
pub(super) const TITLE: f64 = 26.0;
pub(super) const TEXT: f64 = 15.0;
pub(super) const SMALL: f64 = 12.0;
/// Between the panel's edge and what is in it.
pub(super) const PAD: f64 = 36.0;
/// From one line of a text to the next.
pub(super) const LINE: f64 = 26.0;

const DESIGN_HEIGHT: f64 = 1080.0;
/// Between the panel and the window's edge.
const MARGIN: f64 = 48.0;
const HEAD: f64 = 88.0;
const TABS: f64 = 56.0;
const ROW: f64 = 46.0;
const HEADING: f64 = 48.0;
const FACT: f64 = 32.0;
const HELP: f64 = 68.0;
const HINTS: f64 = 60.0;
/// Text that is still larger than this share of its design is read well in a small window.
const LEAST_SCALE: f64 = 0.75;
/// The most lines of a text and of an item that is one.
const LINES: usize = 3;

/// An item's place, over the panel's whole width.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub(super) item: usize,
    pub(super) top: f64,
    pub(super) height: f64,
    /// Of an item that is a text.
    pub(super) lines: Vec<String>,
}

pub(super) struct Layout {
    /// Its origin is the panel's upper left corner.
    pub(super) grid: Grid,
    pub(super) width: f64,
    pub(super) height: f64,
    /// Below the title.
    pub(super) text: Vec<String>,
    pub(super) text_top: f64,
    pub(super) tabs_top: f64,
    pub(super) rows: Vec<Row>,
    /// `None` for a page whose items have no help.
    pub(super) help_top: Option<f64>,
    pub(super) hints_top: f64,
}

fn width_of(place: Place) -> f64 {
    match place {
        Place::Side => 620.0,
        Place::Centre => 860.0,
        // Between the gauges in the lower corners.
        Place::Bar => 1080.0,
    }
}

fn has_help(item: &Item) -> bool {
    item.is_selectable() && (!item.help.is_empty() || item.why_not.is_some())
}

/// `top` is how much of the window is taken above, in pixels.
pub(super) fn layout(canvas: &Canvas<'_>, page: &Page, top: f64) -> Layout {
    let window = canvas.window();
    let width = width_of(page.place);
    let (wide, high) = (window.w.max(1.0), (window.h - top).max(1.0));
    let mut scale = (window.h / DESIGN_HEIGHT).max(LEAST_SCALE).min(wide / (width + 2.0 * MARGIN));
    let mut made = stacked(canvas, page, width, scale);
    // Lines may break in other places at another size, so it is tried again.
    for _ in 0..4 {
        let fitting = high / (made.height + 2.0 * MARGIN);
        if scale <= fitting {
            break;
        }
        scale = fitting;
        made = stacked(canvas, page, width, scale);
    }
    let (w, h) = (scale * width, scale * made.height);
    let middle = top + 0.5 * (window.h - top - h);
    let (x, y) = match page.place {
        Place::Side => (2.0 * scale * MARGIN, middle),
        Place::Centre => (0.5 * (window.w - w), middle),
        Place::Bar => (0.5 * (window.w - w), window.h - h - scale * MARGIN),
    };
    // A narrow window has no room for the larger distance.
    made.grid = Grid { x: x.min(window.w - w - scale * MARGIN).max(0.0), y: y.max(0.0), scale };
    made
}

/// One thing below the other.
fn stacked(canvas: &Canvas<'_>, page: &Page, width: f64, scale: f64) -> Layout {
    let room = scale * (width - 2.0 * PAD);
    let text = if page.text.is_empty() {
        Vec::new()
    } else {
        wrapped(canvas, &page.text, scale * TEXT, room, LINES)
    };
    let text_top = HEAD;
    let mut y = text_top;
    if !text.is_empty() {
        y += LINE * text.len() as f64 + 16.0;
    }
    let tabs_top = y;
    if !page.tabs.is_empty() {
        y += TABS;
    }
    let mut rows = Vec::new();
    for (item, it) in page.items.iter().enumerate() {
        let mut lines = Vec::new();
        let height = match &it.kind {
            Kind::Heading(_) => HEADING,
            Kind::Fact(_) => FACT,
            Kind::Text => {
                lines = wrapped(canvas, &it.label, scale * SMALL, room, LINES);
                LINE * lines.len() as f64 + 8.0
            }
            _ => ROW,
        };
        rows.push(Row { item, top: y, height, lines });
        y += height;
    }
    let help_top = if page.items.iter().any(has_help) { Some(y + 12.0) } else { None };
    if help_top.is_some() {
        y += HELP;
    }
    let hints_top = y + 8.0;
    let grid = Grid { x: 0.0, y: 0.0, scale };
    Layout { grid, width, height: hints_top + HINTS, text, text_top, tabs_top, rows, help_top, hints_top }
}
