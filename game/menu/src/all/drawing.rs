//! A page as rectangles.

use super::layout::{
    bar_left, BANNER, card_of, column, folded, height_of, layout, word_room, Layout, Row, ARROW, BAR, CARD_PAD, CHIP, GAP, LARGE, LESS, LINE, PAD, REACH, SMALL,
    TAB, TEXT, TITLE,
};
use super::navigation::Menu;
use super::page::{Item, Kind, Page, Weight};
use canvas::{area, cleaned, faded, wrapped, Align, Area, Canvas, Colour, Icon, CORNER, CREAM, DARK, INK, MAP_SIZE, ORANGE, QUIET, TRACK};
use math::{clamp_finite, divide_or};
use tb_types::Quad;

const SWITCH: (f64, f64) = (44.0, 22.0);
/// Of a tile: the side of its map and the place that this takes, what each mark takes, and its icon.
const TILE_MAP: f64 = 66.0;
const TILE_LABEL: f64 = 100.0;
const MARK: f64 = 120.0;
const ICON: f64 = 30.0;
const SUNNY: Colour = [1.0, 0.80, 0.30, 1.0];
const MOONLIT: Colour = [0.62, 0.74, 0.98, 1.0];
/// Of a quiet button, between the others and what can't be used.
const SOFT: Colour = [0.62, 0.66, 0.70, 1.0];
/// The width of the sign, and of the place that it takes before the title.
const SIGN: f64 = 50.0;
const SIGN_ROOM: f64 = 64.0;
/// Of the card: its heading, what is left free at its sides, and where the facts begin.
const CARD_TITLE: f64 = 18.0;
const CARD_EDGE: f64 = 28.0;
const CARD_COLUMN: f64 = 208.0;
const BANNER_TITLE: f64 = 24.0;
/// The glow around a banner: so many panels, each so much larger than the one before.
const GLOWS: usize = 16;
const GLOW: f64 = 2.5;
/// Of all of it, with the way that a page comes.
pub(super) const GLOW_WIDTH: f64 = GLOWS as f64 * GLOW + 12.0;

impl Menu {
    /// The page, and what darkens the picture behind it. `size` is the window's, or the middle's of three monitors, and `top`
    /// is how much of it is taken by a notice above, all in pixels. Places count from its corner.
    ///
    /// What the pointer hits goes by the last call.
    pub fn quads(&mut self, page: &Page, size: (u32, u32), top: f64) -> Vec<Quad> {
        self.size = size;
        self.top = top;
        let page = self.placed(page);
        let focused = self.focused(&page);
        let view = self.view(&page);
        let canvas = Canvas::new(&self.sheet, self.letters, size.0 as f64, size.1 as f64);
        let mut quads = Vec::new();
        self.motion.step();
        let darkness = self.motion.darkness(clamp_finite(page.darkness, 0.0, 1.0));
        if darkness > 0.0 {
            // The canvas would cut it off at the middle monitor's edges.
            let (left, right) = (self.beside.0 as f32, self.beside.1 as f32);
            let darkness = [0.0, 0.0, 0.0, darkness as f32];
            quads.push(Quad::plain(-left, 0.0, left + size.0 as f32 + right, size.1 as f32, darkness));
        }
        let place = layout(&canvas, &page, &view);
        self.first = place.first;
        self.panel = place.grid.area(0.0, 0.0, place.width, place.height);
        let cell = self.cell;
        let mut drawing = Drawing { canvas, place };
        let (panel, is_solid) = self.motion.panel(self.panel);
        let mut still = quads.len();
        drawing.canvas.panel(panel, drawing.place.grid.scale * CORNER, faded(DARK, 0.96));
        if is_solid {
            still += drawing.canvas.count();
        }
        drawing.head(&page, self.motion.tab(page.tab));
        let row = drawing.place.rows.iter().find(|row| focused == Some(row.item));
        if let Some((top, height)) = self.motion.mark(row.map(|row| (page.items[row.item].id, row.top, row.height))) {
            drawing.mark(top, height);
        }
        for i in 0..drawing.place.rows.len() {
            let row = drawing.place.rows[i].clone();
            let item = &page.items[row.item];
            let knob = knob_of(item).map_or(0.0, |at| self.motion.knob(item.id, at, self.dragged == Some(item.id)));
            drawing.item(&row, item, focused == Some(row.item), cell, knob);
        }
        drawing.scroll_bar();
        let item = focused.map(|place| &page.items[place]);
        drawing.help(item);
        drawing.hints();
        drawing.card(&page, top);
        drawing.banner(&page, focused, self.motion.breath(self.age));
        let (there, way) = self.motion.entrance();
        let way = (drawing.place.grid.scale * way).round() as f32;
        quads.extend(drawing.canvas.into_quads());
        for quad in quads.iter_mut().skip(still) {
            quad.x += way;
            quad.colour = faded(quad.colour, there as f32);
        }
        quads
    }

    /// Where the page was at the last call, in pixels, for whatever stands beside it.
    pub fn panel(&self) -> Area {
        self.panel
    }
}

/// Where the knob of a switch or slider rests, from 0 to 1.
fn knob_of(item: &Item) -> Option<f64> {
    match &item.kind {
        Kind::Switch(is_on) => Some(if *is_on { 1.0 } else { 0.0 }),
        Kind::Slider { value, least, most, .. } => Some(clamp_finite(divide_or(*value - *least, *most - *least, 0.0), 0.0, 1.0)),
        _ => None,
    }
}

fn mixed(from: Colour, to: Colour, share: f64) -> Colour {
    let share = share as f32;
    let mut colour = from;
    for i in 0..4 {
        colour[i] = from[i] * (1.0 - share) + to[i] * share;
    }
    colour
}

impl Menu {
    /// The page as it is in the window: with texts that the typeface can write, and with its card or what is on it.
    pub(super) fn placed(&self, page: &Page) -> Page {
        folded(readable(page), &area(0.0, 0.0, self.size.0 as f64, self.size.1 as f64), self.top, self.aside)
    }
}

/// With texts that the typeface can write.
pub(super) fn readable(page: &Page) -> Page {
    let mut clean = page.clone();
    tidy(&mut clean.title);
    tidy(&mut clean.subtitle);
    tidy(&mut clean.text);
    if let Some(back) = &mut clean.back {
        tidy(back);
    }
    for tab in &mut clean.tabs {
        tidy(tab);
    }
    for item in clean.items.iter_mut().chain(&mut clean.card) {
        tidy(&mut item.label);
        tidy(&mut item.help);
        tidy(&mut item.state);
        if let Some(second) = &mut item.second {
            tidy(second);
        }
        if let Some(reason) = &mut item.why_not {
            tidy(reason);
        }
        match &mut item.kind {
            Kind::Row(columns) | Kind::Cells(columns) | Kind::Heading(columns) | Kind::Choice { options: columns, .. } => {
                for column in columns {
                    tidy(column);
                }
            }
            Kind::Fact(value) => tidy(value),
            Kind::Tile { about, marks, .. } => {
                tidy(about);
                for (_, word) in marks {
                    tidy(word);
                }
            }
            Kind::Field { text, empty, is_hidden, .. } => {
                if *is_hidden {
                    *text = "*".repeat(text.chars().count());
                }
                tidy(text);
                tidy(empty);
            }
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

    /// `line` is the tab that the orange line is below, or a place between two.
    fn head(&mut self, page: &Page, line: f64) {
        let width = self.place.width;
        let room = width - 2.0 * PAD;
        let beside = if page.subtitle.is_empty() { 0.0 } else { 0.4 * room };
        let sign = if page.has_sign { SIGN_ROOM } else { 0.0 };
        if page.has_sign {
            let grid = self.place.grid;
            self.canvas.sign(grid.across(PAD), grid.down(61.0), grid.scale * SIGN, ORANGE, CREAM);
        }
        self.write(PAD + sign, 60.0, Align::Left, TITLE, room - sign - beside, &page.title, INK);
        if beside > 0.0 {
            self.write(width - PAD, 60.0, Align::Right, SMALL, beside - 16.0, &page.subtitle, QUIET);
        }
        for i in 0..self.place.text.len() {
            let line = self.place.text[i].clone();
            let y = self.place.text_top + LINE * i as f64 + TEXT;
            self.write(PAD, y, Align::Left, TEXT, room, &line, ORANGE);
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
        }
        self.tab_line(PAD, room, TRACK);
        self.tab_line(PAD + wide * line, wide, ORANGE);
    }

    fn tab_line(&mut self, left: f64, wide: f64, colour: Colour) {
        let grid = self.place.grid;
        let line = grid.area(left, self.place.tabs_top + TAB - 3.0, wide, 3.0);
        self.canvas.fill(Area { h: grid.line(3.0), ..line }, colour);
    }

    /// Of the row with the focus.
    fn mark(&mut self, top: f64, height: f64) {
        self.panel(PAD - REACH, top + 2.0, self.place.width - 2.0 * PAD + 2.0 * REACH, height - 4.0, 6.0, faded(INK, 0.12));
        let grid = self.place.grid;
        let mark = grid.area(PAD - 14.0, top + 11.0, 4.0, height - 22.0);
        self.canvas.fill(Area { w: grid.line(4.0), ..mark }, ORANGE);
    }

    /// `cell` is the one with the focus, in an item that has some, and `knob` is where that of a switch or slider is now.
    fn item(&mut self, row: &Row, item: &Item, has_focus: bool, cell: usize, knob: f64) {
        let (width, top, height) = (self.place.width, row.top, row.height);
        let (right, middle) = (width - PAD, top + 0.5 * height);
        let room = width - 2.0 * PAD;
        if row.has_line {
            self.rule(top - 0.5 * GAP);
        }
        let can_be_used = item.why_not.is_none();
        let colour = match (can_be_used, item.weight) {
            (false, _) => QUIET,
            (true, Weight::Quiet) => SOFT,
            (true, _) => INK,
        };
        let first = if item.is_own { ORANGE } else { colour };
        let half = 0.5 * room - 12.0;
        match &item.kind {
            Kind::Button => {
                let capital = match item.weight {
                    Weight::Large | Weight::Banner => LARGE,
                    Weight::Normal => TEXT,
                    Weight::Quiet => LESS,
                };
                let beside = if item.state.is_empty() { 0.0 } else { 0.5 * room };
                self.write_across(PAD, middle, Align::Left, capital, room - beside, &item.label, first);
                self.write_across(right, middle, Align::Right, TEXT, beside - 16.0, &item.state, QUIET);
            }
            Kind::Tile { map, about, marks } => {
                if let Some(map) = map {
                    let grid = self.place.grid;
                    let scale = grid.scale * TILE_MAP / MAP_SIZE;
                    let (x, y) = (grid.x + grid.scale * (PAD + 8.0 + 0.5 * TILE_MAP), grid.y + grid.scale * middle);
                    let line = if has_focus && can_be_used { ORANGE } else { colour };
                    map.draw(&mut self.canvas, x - 0.5 * scale * map.width, y - 0.5 * scale * map.height, scale, line, line);
                }
                let left = PAD + TILE_LABEL;
                let end = right - MARK * marks.len() as f64;
                self.write_across(left, middle - 14.0, Align::Left, LARGE, end - left - 12.0, &item.label, first);
                self.write_across(left, middle + 17.0, Align::Left, TEXT, end - left - 12.0, about, QUIET);
                for (i, (icon, word)) in marks.iter().enumerate() {
                    let at = end + MARK * i as f64;
                    let tint = match icon {
                        _ if !can_be_used => QUIET,
                        Icon::Day => SUNNY,
                        Icon::Low => ORANGE,
                        Icon::Night => MOONLIT,
                        Icon::Person => INK,
                    };
                    let grid = self.place.grid;
                    let (x, y) = (grid.x + grid.scale * (at + 0.5 * ICON), grid.y + grid.scale * middle);
                    self.canvas.icon(*icon, x, y, grid.scale * ICON, tint);
                    self.write_across(at + ICON + 10.0, middle, Align::Left, TEXT, MARK - ICON - 14.0, word, colour);
                }
            }
            Kind::Switch(is_on) => {
                let (wide, high) = SWITCH;
                self.write_across(PAD, middle, Align::Left, TEXT, half, &item.label, colour);
                let word = if *is_on { "On" } else { "Off" };
                self.write_across(right - wide - 14.0, middle, Align::Right, TEXT, 80.0, word, colour);
                let back = if can_be_used { mixed(faded(INK, 0.2), faded(ORANGE, 0.8), knob) } else { faded(INK, 0.2) };
                self.panel(right - wide, middle - 0.5 * high, wide, high, 0.5 * high, back);
                let at = right - wide + 0.5 * high + knob * (wide - high);
                let grid = self.place.grid;
                let (x, y) = (grid.x + grid.scale * at, grid.y + grid.scale * middle);
                self.canvas.disc(x, y, grid.scale * (0.5 * high - 3.0), colour);
            }
            Kind::Choice { options, at } => {
                self.write_across(PAD, middle, Align::Left, TEXT, half, &item.label, colour);
                let word = if *at < options.len() { options[*at].as_str() } else { "" };
                let end = |is_there: bool| if is_there && can_be_used { ORANGE } else { faded(QUIET, 0.5) };
                self.write_across(right, middle, Align::Right, TEXT, 20.0, ">", end(at + 1 < options.len()));
                self.write_across(right - ARROW, middle, Align::Right, TEXT, word_room(width), word, colour);
                self.write_across(row.before, middle, Align::Right, TEXT, 20.0, "<", end(*at > 0));
            }
            Kind::Slider { value, step, unit, .. } => {
                let left = bar_left(width);
                self.write_across(PAD, middle, Align::Left, TEXT, left - PAD - 16.0, &item.label, colour);
                self.panel(left, middle - 4.0, BAR, 8.0, 4.0, faded(INK, 0.2));
                let filled = if can_be_used { ORANGE } else { QUIET };
                self.panel(left, middle - 4.0, BAR * knob, 8.0, 4.0, filled);
                let grid = self.place.grid;
                let (x, y) = (grid.x + grid.scale * (left + BAR * knob), grid.y + grid.scale * middle);
                self.canvas.disc(x, y, grid.scale * 9.0, colour);
                let text = written(*value, *step, unit);
                self.write_across(right, middle, Align::Right, TEXT, right - left - BAR - 16.0, &text, colour);
            }
            Kind::Field { text, empty, .. } => {
                let (left, wide) = column(width, 1, 0);
                self.write_across(PAD, middle, Align::Left, TEXT, left - PAD - 16.0, &item.label, colour);
                self.panel(left - 10.0, top + 5.0, wide + 10.0, height - 10.0, 5.0, faded(INK, if has_focus { 0.16 } else { 0.08 }));
                let room = wide - 20.0;
                let (word, colour) = if text.is_empty() { (empty, faded(QUIET, 0.7)) } else { (text, colour) };
                self.write_across(left, middle, Align::Left, TEXT, room, word, colour);
                if has_focus && can_be_used {
                    // The next character comes here.
                    let grid = self.place.grid;
                    let capital = self.canvas.fitting(text, grid.scale * TEXT, grid.scale * room);
                    let end = left + self.canvas.measure(text, capital) / grid.scale + 3.0;
                    let mark = grid.area(end, middle - 10.0, 2.0, 20.0);
                    self.canvas.fill(Area { w: grid.line(2.0), ..mark }, ORANGE);
                }
            }
            Kind::Row(columns) => self.columns(&item.label, columns, middle, TEXT, first, colour),
            Kind::Cells(cells) => {
                if has_focus && !cells.is_empty() {
                    let (left, wide) = column(width, cells.len(), cell.min(cells.len() - 1));
                    self.panel(left - 10.0, top + 7.0, wide - 4.0, height - 14.0, 5.0, faded(INK, 0.16));
                }
                self.columns(&item.label, cells, middle, TEXT, colour, colour);
            }
            Kind::Heading(columns) => {
                self.columns(&item.label, columns, middle + 6.0, SMALL, QUIET, QUIET);
                self.rule(top + height - 3.0);
            }
            Kind::Fact(value) => {
                let (at, _) = column(width, 1, 0);
                let (label, value_colour) = if item.is_own { (ORANGE, ORANGE) } else { (QUIET, INK) };
                self.write_across(PAD, middle, Align::Left, SMALL, at - PAD - 12.0, &item.label, label);
                self.write_across(at, middle, Align::Left, SMALL, right - at, value, value_colour);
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
        let (start, _) = column(width, others.len(), 0);
        self.write_across(PAD, y, Align::Left, capital, start - PAD - 12.0, label, first);
        for i in 0..others.len() {
            let (left, wide) = column(width, others.len(), i);
            self.write_across(left, y, Align::Left, capital, wide - 12.0, &others[i], colour);
        }
    }

    /// Of the item with the focus.
    fn help(&mut self, item: Option<&Item>) {
        let (Some(top), Some(item)) = (self.place.help_top, item) else { return };
        let (text, colour) = match &item.why_not {
            Some(reason) => (reason, ORANGE),
            None => (&item.help, QUIET),
        };
        let scale = self.place.grid.scale;
        let room = self.place.width - 2.0 * PAD;
        let lines = wrapped(&self.canvas, text, scale * SMALL, scale * room, 2);
        for i in 0..lines.len() {
            self.write(PAD, top + 18.0 + 24.0 * i as f64, Align::Left, SMALL, room, &lines[i], colour);
        }
    }

    /// Which buttons do what now.
    fn hints(&mut self) {
        let top = self.place.hints_top;
        self.rule(top);
        let middle = top + 28.0;
        for hint in std::mem::take(&mut self.place.hints) {
            self.panel(hint.x, middle - 0.5 * CHIP, hint.chip, CHIP, 5.0, faded(INK, 0.16));
            self.write_across(hint.x + 8.0, middle, Align::Left, SMALL, hint.chip, &hint.button, INK);
            self.write_across(hint.x + hint.chip + 10.0, middle, Align::Left, SMALL, hint.width, &hint.what, QUIET);
        }
    }

    /// What there is to read beside the page.
    fn card(&mut self, page: &Page, top: f64) {
        let Some((grid, width, height)) = card_of(&self.canvas.window(), page, top) else { return };
        (self.place.grid, self.place.width) = (grid, width);
        self.panel(0.0, 0.0, width, height, CORNER, faded(DARK, 0.96));
        let mut top = CARD_PAD;
        for item in &page.card {
            let height = height_of(item);
            if let Kind::Fact(value) = &item.kind {
                let middle = top + 0.5 * height;
                self.write_across(CARD_EDGE, middle, Align::Left, SMALL, CARD_COLUMN - CARD_EDGE - 12.0, &item.label, QUIET);
                self.write_across(CARD_COLUMN, middle, Align::Left, SMALL, width - CARD_EDGE - CARD_COLUMN, value, INK);
            } else {
                self.write(CARD_EDGE, top + 30.0, Align::Left, CARD_TITLE, width - 2.0 * CARD_EDGE, &item.label, INK);
            }
            top += height;
        }
    }

    /// News, at the upper right. `breath` is how strongly it glows, from 0 to 1.
    fn banner(&mut self, page: &Page, focused: Option<usize>, breath: f64) {
        let Some((place, grid)) = self.place.banner else { return };
        let (item, (width, height)) = (&page.items[place], BANNER);
        let has_focus = focused == Some(place);
        (self.place.grid, self.place.width) = (grid, width);
        // Each lies over the ones that are larger, so together they are the brightest at the edge.
        for i in (1..=GLOWS).rev() {
            let by = GLOW * i as f64;
            let share = 1.0 - i as f64 / (GLOWS + 1) as f64;
            self.panel(-by, -by, width + 2.0 * by, height + 2.0 * by, CORNER + by, faded(ORANGE, (0.09 * share * breath) as f32));
        }
        self.panel(-2.0, -2.0, width + 4.0, height + 4.0, CORNER + 2.0, if has_focus { CREAM } else { ORANGE });
        self.panel(0.0, 0.0, width, height, CORNER, DARK);
        self.write_across(CARD_EDGE, 42.0, Align::Left, BANNER_TITLE, width - 2.0 * CARD_EDGE, &item.label, INK);
        let (top, high) = (height - 70.0, 48.0);
        self.panel(CARD_EDGE, top, width - 2.0 * CARD_EDGE, high, 6.0, if has_focus { CREAM } else { ORANGE });
        self.write_across(0.5 * width, top + 0.5 * high, Align::Centre, CARD_TITLE, width - 3.0 * CARD_EDGE, &item.state, DARK);
    }

    /// Which part of a long list is in sight, at its right.
    fn scroll_bar(&mut self) {
        let Some((from, to)) = self.place.part else { return };
        let (top, height) = (self.place.list_top + 4.0, self.place.list_height - 8.0);
        let left = self.place.width - 0.5 * (PAD - REACH) - 3.0;
        self.panel(left, top, 6.0, height, 3.0, faded(INK, 0.1));
        self.panel(left, top + from * height, 6.0, (to - from) * height, 3.0, faded(INK, 0.45));
    }
}

/// A slider's value, with as many decimals as its step or the value itself needs, up to two. A slider that begins at 26.5
/// has steps of 1 and still ends in a half.
pub(super) fn written(value: f64, step: f64, unit: &str) -> String {
    let is_even = |number: f64, tens: f64| (number * tens - (number * tens).round()).abs() < 0.01;
    let number = if is_even(value, 1.0) && is_even(step, 1.0) {
        format!("{value:.0}")
    } else if is_even(value, 10.0) && is_even(step, 10.0) {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    };
    if unit.is_empty() || unit == "%" { format!("{number}{unit}") } else { format!("{number} {unit}") }
}
