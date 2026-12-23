//! A page as rectangles.

use super::layout::{layout, Layout, Row, LINE, PAD, SMALL, TEXT, TITLE};
use super::navigation::{Device, Menu};
use super::page::{Item, Kind, Page};
use canvas::{cleaned, faded, wrapped, Align, Area, Canvas, Colour, AMBER, CORNER, DARK, INK, QUIET, TRACK};
use math::{clamp_finite, divide_or};
use tb_types::Quad;

/// The share of the panel's width at which a table's second column and a fact's value begin.
const COLUMN: f64 = 0.36;
const BAR: f64 = 200.0;
/// Between a slider's bar and the right edge, for its value.
const VALUE: f64 = 84.0;
const SWITCH: (f64, f64) = (44.0, 22.0);

impl Menu {
    /// The page, and what darkens the picture behind it. `size` is the window's, and `top` is how much of it is taken by
    /// a notice above, all in pixels.
    pub fn quads(&self, page: &Page, size: (u32, u32), top: f64) -> Vec<Quad> {
        let mut canvas = Canvas::new(&self.sheet, self.letters, size.0 as f64, size.1 as f64);
        let window = canvas.window();
        if page.darkness > 0.0 {
            canvas.fill(window, [0.0, 0.0, 0.0, clamp_finite(page.darkness, 0.0, 1.0) as f32]);
        }
        let page = readable(page);
        let place = layout(&canvas, &page, top);
        let mut drawing = Drawing { canvas, place };
        drawing.head(&page);
        let focused = self.focused(&page);
        for i in 0..drawing.place.rows.len() {
            let row = drawing.place.rows[i].clone();
            let item = &page.items[row.item];
            drawing.item(&row, item, focused == Some(row.item));
        }
        let item = focused.map(|place| &page.items[place]);
        drawing.help(item);
        drawing.hints(&page, item, self.device);
        drawing.canvas.into_quads()
    }
}

/// With texts that the typeface can write.
fn readable(page: &Page) -> Page {
    let mut clean = page.clone();
    tidy(&mut clean.title);
    tidy(&mut clean.subtitle);
    tidy(&mut clean.text);
    for tab in &mut clean.tabs {
        tidy(tab);
    }
    for item in &mut clean.items {
        tidy(&mut item.label);
        tidy(&mut item.help);
        if let Some(reason) = &mut item.why_not {
            tidy(reason);
        }
        match &mut item.kind {
            Kind::Row(columns) | Kind::Heading(columns) | Kind::Choice { options: columns, .. } => {
                for column in columns {
                    tidy(column);
                }
            }
            Kind::Fact(value) => tidy(value),
            _ => {}
        }
    }
    clean
}

fn tidy(text: &mut String) {
    *text = cleaned(text).unwrap_or_default();
}

struct Drawing<'a> {
    canvas: Canvas<'a>,
    place: Layout,
}

impl Drawing<'_> {
    /// Text on the baseline `y`, made smaller if it is wider than `room`, all in units of the design.
    fn write(&mut self, x: f64, y: f64, align: Align, capital: f64, room: f64, text: &str, colour: Colour) {
        let grid = self.place.grid;
        let capital = self.canvas.fitting(text, grid.scale * capital, grid.scale * room);
        self.canvas.text(grid.across(x), grid.down(y), align, capital, text, colour);
    }

    /// The same with its middle at `y`.
    fn write_across(&mut self, x: f64, y: f64, align: Align, capital: f64, room: f64, text: &str, colour: Colour) {
        let grid = self.place.grid;
        let capital = self.canvas.fitting(text, grid.scale * capital, grid.scale * room);
        self.canvas.text_across(grid.across(x), grid.y + grid.scale * y, align, capital, text, colour);
    }

    /// In units of the design.
    fn measured(&self, text: &str, capital: f64) -> f64 {
        let scale = self.place.grid.scale;
        divide_or(self.canvas.measure(text, scale * capital), scale, 0.0)
    }

    fn panel(&mut self, x: f64, y: f64, w: f64, h: f64, corner: f64, colour: Colour) {
        let grid = self.place.grid;
        self.canvas.panel(grid.area(x, y, w, h), grid.scale * corner, colour);
    }

    /// A thin line across the panel.
    fn rule(&mut self, y: f64) {
        let grid = self.place.grid;
        let line = grid.area(PAD, y, self.place.width - 2.0 * PAD, 1.0);
        self.canvas.fill(Area { h: grid.line(1.0), ..line }, faded(INK, 0.15));
    }

    fn head(&mut self, page: &Page) {
        let (width, height) = (self.place.width, self.place.height);
        self.panel(0.0, 0.0, width, height, CORNER, faded(DARK, 0.96));
        let room = width - 2.0 * PAD;
        let beside = if page.subtitle.is_empty() { 0.0 } else { 0.4 * room };
        self.write(PAD, 60.0, Align::Left, TITLE, room - beside, &page.title, INK);
        if beside > 0.0 {
            self.write(width - PAD, 60.0, Align::Right, SMALL, beside - 16.0, &page.subtitle, QUIET);
        }
        for i in 0..self.place.text.len() {
            let line = self.place.text[i].clone();
            let y = self.place.text_top + LINE * i as f64 + TEXT;
            self.write(PAD, y, Align::Left, TEXT, room, &line, AMBER);
        }
        if page.tabs.is_empty() {
            return;
        }
        let top = self.place.tabs_top;
        let wide = room / page.tabs.len() as f64;
        for i in 0..page.tabs.len() {
            let left = PAD + wide * i as f64;
            let is_open = i == page.tab;
            let colour = if is_open { INK } else { QUIET };
            self.write_across(left + 0.5 * wide, top + 18.0, Align::Centre, TEXT, wide - 12.0, &page.tabs[i], colour);
            let grid = self.place.grid;
            let line = grid.area(left, top + 38.0, wide, 3.0);
            self.canvas.fill(Area { h: grid.line(3.0), ..line }, if is_open { AMBER } else { TRACK });
        }
    }

    fn item(&mut self, row: &Row, item: &Item, has_focus: bool) {
        let (width, top, height) = (self.place.width, row.top, row.height);
        let (right, middle) = (width - PAD, top + 0.5 * height);
        let room = width - 2.0 * PAD;
        if has_focus {
            self.panel(PAD - 20.0, top + 2.0, room + 40.0, height - 4.0, 6.0, faded(INK, 0.12));
            let grid = self.place.grid;
            let mark = grid.area(PAD - 14.0, top + 11.0, 4.0, height - 22.0);
            self.canvas.fill(Area { w: grid.line(4.0), ..mark }, AMBER);
        }
        let can_be_used = item.why_not.is_none();
        let colour = if can_be_used { INK } else { QUIET };
        let half = 0.5 * room - 12.0;
        match &item.kind {
            Kind::Button => self.write_across(PAD, middle, Align::Left, TEXT, room, &item.label, colour),
            Kind::Switch(is_on) => {
                let (wide, high) = SWITCH;
                self.write_across(PAD, middle, Align::Left, TEXT, half, &item.label, colour);
                let word = if *is_on { "On" } else { "Off" };
                self.write_across(right - wide - 14.0, middle, Align::Right, TEXT, 80.0, word, colour);
                let back = if *is_on && can_be_used { faded(AMBER, 0.8) } else { faded(INK, 0.2) };
                self.panel(right - wide, middle - 0.5 * high, wide, high, 0.5 * high, back);
                let at = if *is_on { right - 0.5 * high } else { right - wide + 0.5 * high };
                let grid = self.place.grid;
                let (x, y) = (grid.x + grid.scale * at, grid.y + grid.scale * middle);
                self.canvas.disc(x, y, grid.scale * (0.5 * high - 3.0), colour);
            }
            Kind::Choice { options, at } => {
                self.write_across(PAD, middle, Align::Left, TEXT, half, &item.label, colour);
                let word = if *at < options.len() { options[*at].as_str() } else { "" };
                let end = |is_there: bool| if is_there && can_be_used { AMBER } else { faded(QUIET, 0.5) };
                self.write_across(right, middle, Align::Right, TEXT, 20.0, ">", end(at + 1 < options.len()));
                self.write_across(right - 24.0, middle, Align::Right, TEXT, half - 60.0, word, colour);
                let left = right - 24.0 - self.measured(word, TEXT).min(half - 60.0) - 12.0;
                self.write_across(left, middle, Align::Right, TEXT, 20.0, "<", end(*at > 0));
            }
            Kind::Slider { value, least, most, step, unit } => {
                let left = right - VALUE - BAR;
                self.write_across(PAD, middle, Align::Left, TEXT, left - PAD - 16.0, &item.label, colour);
                let share = clamp_finite(divide_or(*value - *least, *most - *least, 0.0), 0.0, 1.0);
                self.panel(left, middle - 4.0, BAR, 8.0, 4.0, faded(INK, 0.2));
                let filled = if can_be_used { AMBER } else { QUIET };
                self.panel(left, middle - 4.0, BAR * share, 8.0, 4.0, filled);
                let grid = self.place.grid;
                let (x, y) = (grid.x + grid.scale * (left + BAR * share), grid.y + grid.scale * middle);
                self.canvas.disc(x, y, grid.scale * 9.0, colour);
                let text = written(*value, *step, unit);
                self.write_across(right, middle, Align::Right, TEXT, VALUE - 16.0, &text, colour);
            }
            Kind::Row(columns) => self.columns(&item.label, columns, middle, TEXT, colour, colour),
            Kind::Heading(columns) => {
                self.columns(&item.label, columns, middle + 6.0, SMALL, QUIET, QUIET);
                self.rule(top + height - 3.0);
            }
            Kind::Fact(value) => {
                let at = COLUMN * width;
                self.write_across(PAD, middle, Align::Left, SMALL, at - PAD - 12.0, &item.label, QUIET);
                self.write_across(at, middle, Align::Left, SMALL, right - at, value, INK);
            }
            Kind::Text => {
                for i in 0..row.lines.len() {
                    let y = top + LINE * (i as f64 + 0.5) + 4.0;
                    self.write_across(PAD, y, Align::Left, SMALL, room, &row.lines[i], QUIET);
                }
            }
        }
    }

    fn columns(&mut self, label: &str, others: &[String], y: f64, capital: f64, first: Colour, colour: Colour) {
        let (width, right) = (self.place.width, self.place.width - PAD);
        if others.is_empty() {
            self.write_across(PAD, y, Align::Left, capital, right - PAD, label, first);
            return;
        }
        let start = COLUMN * width;
        self.write_across(PAD, y, Align::Left, capital, start - PAD - 12.0, label, first);
        let wide = (right - start) / others.len() as f64;
        for i in 0..others.len() {
            self.write_across(start + wide * i as f64, y, Align::Left, capital, wide - 12.0, &others[i], colour);
        }
    }

    /// Of the item with the focus.
    fn help(&mut self, item: Option<&Item>) {
        let (Some(top), Some(item)) = (self.place.help_top, item) else { return };
        let (text, colour) = match &item.why_not {
            Some(reason) => (reason, AMBER),
            None => (&item.help, QUIET),
        };
        let scale = self.place.grid.scale;
        let room = self.place.width - 2.0 * PAD;
        let lines = wrapped(&self.canvas, text, scale * SMALL, scale * room, 2);
        for i in 0..lines.len() {
            self.write(PAD, top + 18.0 + 24.0 * i as f64, Align::Left, SMALL, room, &lines[i], colour);
        }
    }

    /// Which buttons do what now, by the device in use.
    fn hints(&mut self, page: &Page, item: Option<&Item>, device: Device) {
        let is_pad = device == Device::Gamepad;
        let name = |pad: &'static str, key: &'static str| if is_pad { pad } else { key };
        let mut hints: Vec<(&str, &str)> = Vec::new();
        if let Some(item) = item {
            if item.why_not.is_none() {
                match item.kind {
                    Kind::Switch(_) => hints.push((name("A", "Enter"), "Switch")),
                    Kind::Slider { .. } => hints.push(("< >", "Change")),
                    Kind::Choice { .. } => hints.push((name("A", "Enter"), "Next")),
                    _ => hints.push((name("A", "Enter"), "Choose")),
                }
                if let Some(second) = &item.second {
                    hints.push((name("X", "Delete"), second));
                }
            }
        }
        if page.tabs.len() > 1 {
            hints.push((name("LB RB", "Page up, down"), "Tabs"));
        }
        if let Some(back) = &page.back {
            hints.push((name("B", "Escape"), back));
        }
        let top = self.place.hints_top;
        self.rule(top);
        let middle = top + 28.0;
        let mut x = PAD;
        for &(button, what) in &hints {
            let wide = self.measured(button, SMALL) + 16.0;
            let next = x + wide + 10.0 + self.measured(what, SMALL);
            // What doesn't fit is left out. The most useful ones come first.
            if next > self.place.width - PAD + 1.0 {
                break;
            }
            self.panel(x, middle - 13.0, wide, 26.0, 5.0, faded(INK, 0.16));
            self.write_across(x + 8.0, middle, Align::Left, SMALL, wide, button, INK);
            self.write_across(x + wide + 10.0, middle, Align::Left, SMALL, next, what, QUIET);
            x = next + 28.0;
        }
    }
}

/// A slider's value, with as many decimals as its step has.
fn written(value: f64, step: f64, unit: &str) -> String {
    let number = if step >= 0.999 {
        format!("{value:.0}")
    } else if step >= 0.0999 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    };
    if unit.is_empty() || unit == "%" { format!("{number}{unit}") } else { format!("{number} {unit}") }
}
