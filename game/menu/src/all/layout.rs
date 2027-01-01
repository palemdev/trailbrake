//! Where everything on a page is, in units of the design. Drawing and pointing both go by it.

use super::navigation::{wheel_button_name, Device, Press, WheelHints};
use super::page::{Item, Kind, Page, Place, Weight};
use canvas::{wrapped, Area, Canvas, Grid};
use math::{clamp_finite, divide_or};
use tb_types::PadKind;

/// Heights of a capital.
pub(super) const TITLE: f64 = 26.0;
pub(super) const TEXT: f64 = 15.0;
pub(super) const SMALL: f64 = 12.0;
pub(super) const LARGE: f64 = 20.0;
pub(super) const LESS: f64 = 13.5;
/// Between the panel's edge and what is in it.
pub(super) const PAD: f64 = 36.0;
/// From one line of a text to the next.
pub(super) const LINE: f64 = 26.0;
/// How far the mark of the focus reaches beyond the texts.
pub(super) const REACH: f64 = 20.0;
/// The way of a slider.
pub(super) const BAR: f64 = 200.0;
/// Between a slider's bar and the right edge, for its value.
pub(super) const VALUE: f64 = 84.0;
/// Of an arrow beside the value of a choice.
pub(super) const ARROW: f64 = 24.0;
/// Of a tab, with the line below it.
pub(super) const TAB: f64 = 41.0;
/// Of a hint.
pub(super) const CHIP: f64 = 26.0;

const DESIGN_HEIGHT: f64 = 1080.0;
/// Between the panel and the window's edge.
const MARGIN: f64 = 48.0;
const HEAD: f64 = 88.0;
const TABS: f64 = 56.0;
const ROW: f64 = 46.0;
const LARGE_ROW: f64 = 62.0;
const QUIET_ROW: f64 = 42.0;
const TILE_ROW: f64 = 92.0;
/// Between items of two weights, with a line in its middle.
pub(super) const GAP: f64 = 18.0;
const HEADING: f64 = 48.0;
const FACT: f64 = 32.0;
const HELP: f64 = 68.0;
const HINTS: f64 = 60.0;
/// The card is at least so wide, and so far from the page.
const CARD: f64 = 410.0;
const BESIDE: f64 = 24.0;
/// Above and below what is on it.
pub(super) const CARD_PAD: f64 = 14.0;
/// The width and height of a button with the weight of a banner.
pub(super) const BANNER: (f64, f64) = (460.0, 148.0);
/// Text that is still larger than this share of its design is read well in a small window.
const LEAST_SCALE: f64 = 0.75;
/// A page that is a bit too long gets smaller, down to this share. A longer one keeps its size, and its list scrolls.
const LEAST_SHRINKING: f64 = 0.8;
/// The most that an item takes which is neither a text nor a tile.
const MOST_ROW: f64 = LARGE_ROW + GAP;
/// A list that scrolls has at least room for this, so that a small window shows a text and an item below it.
const LEAST_LIST: f64 = MOST_ROW + LINES as f64 * LINE + BELOW_TEXT;
/// The most lines of a text and of an item that is one.
const LINES: usize = 3;
/// Of a text among the items, if the window is high enough for it.
const MOST_LINES: usize = 7;
const BELOW_TEXT: f64 = 8.0;
/// The share of the panel's width at which a table's second column and a fact's value begin.
const COLUMN: f64 = 0.36;
/// How far from a slider's bar a click still counts for it.
const NEAR_BAR: f64 = 12.0;

/// What the layout goes by, besides the page.
#[derive(Clone, Copy, Debug)]
pub(super) struct View {
    /// How much of the window is taken above, in pixels.
    pub(super) top: f64,
    /// The same beside the page.
    pub(super) aside: f64,
    /// The first item of the list to show, if it scrolls.
    pub(super) first: usize,
    pub(super) focus: Option<usize>,
    /// Whether the list scrolls to the focus.
    pub(super) follows: bool,
    pub(super) device: Device,
}

/// An item's place, over the panel's whole width.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub(super) item: usize,
    pub(super) top: f64,
    pub(super) height: f64,
    /// Whether a line is in the gap above it.
    pub(super) has_line: bool,
    /// Of an item that is a text.
    pub(super) lines: Vec<String>,
    /// The right end of the arrow to the choice before this one.
    pub(super) before: f64,
}

/// What a button does now, at the bottom of the page. A click on it does the same.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hint {
    pub(super) x: f64,
    /// Of the button's name with what is around it.
    pub(super) chip: f64,
    /// Of all of it.
    pub(super) width: f64,
    pub(super) button: String,
    /// Beside the button's name. Empty if that says it all.
    pub(super) what: String,
    pub(super) press: Option<Press>,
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
    /// Of what scrolls.
    pub(super) list_top: f64,
    pub(super) list_height: f64,
    /// Only those in sight.
    pub(super) rows: Vec<Row>,
    /// The first item in sight that scrolls.
    pub(super) first: usize,
    /// Which part of the list is in sight, from 0 to 1, if not all of it.
    pub(super) part: Option<(f64, f64)>,
    /// `None` for a page whose items have no help.
    pub(super) help_top: Option<f64>,
    pub(super) hints_top: f64,
    pub(super) hints: Vec<Hint>,
    /// The item that stands beside the page, and where.
    pub(super) banner: Option<(usize, Grid)>,
}

/// What is at a place in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spot {
    Tab(usize),
    Item(usize, Part),
    Hint(Press),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    Whole,
    /// A slider's bar, with the share of its way.
    Bar(f64),
    /// The arrow to the choice before this one.
    Before,
    Cell(usize),
}

fn width_of(place: Place) -> f64 {
    match place {
        Place::Side => 620.0,
        Place::Wide | Place::Centre | Place::Low => 860.0,
        // Between the gauges in the lower corners.
        Place::Bar => 1000.0,
    }
}

fn has_help(item: &Item) -> bool {
    item.is_selectable() && (!item.help.is_empty() || item.why_not.is_some())
}

/// Where a table's other column begins and how wide it is.
pub(super) fn column(width: f64, count: usize, at: usize) -> (f64, f64) {
    let start = COLUMN * width;
    let wide = (width - PAD - start) / count.max(1) as f64;
    (start + wide * at as f64, wide)
}

/// The most that the value of a choice takes.
pub(super) fn word_room(width: f64) -> f64 {
    0.5 * (width - 2.0 * PAD) - 72.0
}

/// The left end of a slider's bar.
pub(super) fn bar_left(width: f64) -> f64 {
    width - PAD - VALUE - BAR
}

/// The size of everything, if the page isn't too long for it.
fn largest_scale(window: &Area, width: f64) -> f64 {
    (window.h / DESIGN_HEIGHT).max(LEAST_SCALE).min(window.w.max(1.0) / (width + 2.0 * MARGIN))
}

pub(super) fn height_of(item: &Item) -> f64 {
    match (&item.kind, item.weight) {
        (_, Weight::Banner) => 0.0,
        (Kind::Heading(_), _) => HEADING,
        (Kind::Fact(_), _) => FACT,
        (Kind::Tile { .. }, _) => TILE_ROW,
        (_, Weight::Large) => LARGE_ROW,
        (_, Weight::Quiet) => QUIET_ROW,
        (_, Weight::Normal) => ROW,
    }
}

/// Where the page's card is in the window, and its height in units of the design. `None` if it has none, or if there is no
/// room beside the page.
pub(super) fn card_of(window: &Area, page: &Page, top: f64) -> Option<(Grid, f64, f64)> {
    let is_beside = matches!(page.place, Place::Side | Place::Wide);
    if page.card.is_empty() || !is_beside {
        return None;
    }
    let scale = largest_scale(window, width_of(page.place));
    let height = 2.0 * CARD_PAD + page.card.iter().map(height_of).sum::<f64>();
    let grid = Grid { x: window.w - scale * (MARGIN + CARD), y: window.h - scale * (MARGIN + height), scale };
    let taken = scale * (2.0 * MARGIN + width_of(page.place) + BESIDE);
    (grid.x >= taken && grid.y >= top).then_some((grid, CARD, height))
}

/// Which item is the page's banner, and where that is in the window. `None` if it has none, or if there is no room for it
/// beside the page and above the card.
pub(super) fn banner_of(window: &Area, page: &Page, top: f64, aside: f64) -> Option<(usize, Grid)> {
    let item = page.items.iter().position(|item| item.weight == Weight::Banner)?;
    if !matches!(page.place, Place::Side | Place::Wide) {
        return None;
    }
    let scale = largest_scale(window, width_of(page.place));
    let grid = Grid { x: window.w - scale * (MARGIN + BANNER.0), y: aside + scale * if aside > 0.0 { BESIDE } else { MARGIN }, scale };
    let taken = scale * (2.0 * MARGIN + width_of(page.place) + BESIDE);
    let end = card_of(window, page, top).map_or(window.h, |(card, _, _)| card.y);
    (grid.x >= taken && grid.y + scale * (BANNER.1 + BESIDE) <= end).then_some((item, grid))
}

/// With what is on the card below the items, if there is no room for the card, and the same for a banner.
pub(super) fn folded(mut page: Page, window: &Area, top: f64, aside: f64) -> Page {
    if banner_of(window, &page, top, aside).is_none() {
        for item in page.items.iter_mut().filter(|item| item.weight == Weight::Banner) {
            item.weight = Weight::Large;
        }
    }
    if card_of(window, &page, top).is_none() {
        page.items.append(&mut page.card);
    }
    page
}

/// The page in the window. The list scrolls if it is too long.
pub(super) fn layout(canvas: &Canvas<'_>, page: &Page, view: &View) -> Layout {
    let window = canvas.window();
    let top = view.top;
    let width = width_of(page.place);
    let high = (window.h - top).max(1.0);
    let largest = largest_scale(&window, width);
    let sized = |most_lines: usize| {
        let mut scale = largest;
        let mut made = Stack::of(canvas, page, width, scale, most_lines);
        // Lines may break in other places at another size, so it is tried again.
        for _ in 0..4 {
            let whole = high / (made.around() + made.list() + 2.0 * MARGIN);
            let least = high / (made.around() + made.list().min(LEAST_LIST) + 2.0 * MARGIN);
            let fitting = if whole < LEAST_SHRINKING * largest { largest } else { whole }.min(least);
            if scale <= fitting {
                break;
            }
            scale = fitting;
            made = Stack::of(canvas, page, width, scale, most_lines);
        }
        let room = high / scale - 2.0 * MARGIN - made.around();
        (scale, made, room)
    };
    let (mut scale, mut made, mut room) = sized(MOST_LINES);
    // The list scrolls by whole items, so none may be higher than what is to be seen of it.
    if made.list() > room && made.highest_text() > room - MOST_ROW {
        (scale, made, room) = sized(LINES);
    }
    let mut place = made.with_list(page, view, width, room);
    for row in &mut place.rows {
        if let Kind::Choice { options, at } = &page.items[row.item].kind {
            let word = options.get(*at).map_or("", |option| option.as_str());
            let wide = divide_or(canvas.measure(word, scale * TEXT), scale, 0.0);
            row.before = width - PAD - ARROW - wide.min(word_room(width)) - 12.0;
        }
    }
    let (w, h) = (scale * width, scale * place.height);
    let middle = top + 0.5 * (window.h - top - h);
    // Title and tabs stay where they are, however long each page is.
    let highest = middle.min(top + scale * MARGIN);
    let middle = if page.tabs.is_empty() { middle } else { highest };
    let (x, y) = match page.place {
        Place::Side | Place::Wide => (2.0 * scale * MARGIN, highest),
        Place::Centre => (0.5 * (window.w - w), middle),
        Place::Bar | Place::Low => (0.5 * (window.w - w), window.h - h - scale * MARGIN),
    };
    // A narrow window has no room for the larger distance.
    place.grid = Grid { x: x.min(window.w - w - scale * MARGIN).max(0.0), y: y.max(0.0), scale };
    let item = view.focus.and_then(|focus| page.items.get(focus));
    place.banner = banner_of(&window, page, top, view.aside);
    place.hints = hints(canvas, scale, width, page, item, view.device);
    place
}

/// One thing below the other, before it is known how much of the list is in sight.
struct Stack {
    text: Vec<String>,
    tabs_top: f64,
    list_top: f64,
    /// Where each item begins, from the first one, and where the last one ends.
    tops: Vec<f64>,
    /// The part of each that is a gap, at its top.
    gaps: Vec<f64>,
    /// Of the items that are texts, with their places.
    texts: Vec<(usize, Vec<String>)>,
    has_help: bool,
}

impl Stack {
    fn of(canvas: &Canvas<'_>, page: &Page, width: f64, scale: f64, most_lines: usize) -> Stack {
        let room = scale * (width - 2.0 * PAD);
        let text = if page.text.is_empty() {
            Vec::new()
        } else {
            wrapped(canvas, &page.text, scale * TEXT, room, LINES)
        };
        let mut y = HEAD;
        if !text.is_empty() {
            y += LINE * text.len() as f64 + 16.0;
        }
        let tabs_top = y;
        if !page.tabs.is_empty() {
            y += TABS;
        }
        let list_top = y;
        let mut tops = vec![0.0];
        let mut texts = Vec::new();
        let mut gaps = Vec::new();
        let mut end = 0.0;
        // Of the item before that can have the focus, if no heading has come since.
        let mut weight = None;
        for (i, item) in page.items.iter().enumerate() {
            if item.weight == Weight::Banner {
                gaps.push(0.0);
                tops.push(end);
                continue;
            }
            if let Kind::Heading(_) = item.kind {
                weight = None;
            }
            let before = weight;
            if item.is_selectable() {
                weight = Some(item.weight);
            }
            let gap = if item.is_selectable() && before.is_some_and(|before| before != item.weight) { GAP } else { 0.0 };
            gaps.push(gap);
            end += gap + match &item.kind {
                Kind::Text => {
                    let lines = wrapped(canvas, &item.label, scale * SMALL, room, most_lines);
                    let height = LINE * lines.len() as f64 + BELOW_TEXT;
                    texts.push((i, lines));
                    height
                }
                _ => height_of(item),
            };
            tops.push(end);
        }
        Stack { text, tabs_top, list_top, tops, gaps, texts, has_help: page.items.iter().any(has_help) }
    }

    fn highest_text(&self) -> f64 {
        self.texts.iter().map(|(i, _)| self.tops[i + 1] - self.tops[*i]).fold(0.0, f64::max)
    }

    /// The height of the whole list.
    fn list(&self) -> f64 {
        self.tops[self.tops.len() - 1]
    }

    /// The height of all but the list.
    fn around(&self) -> f64 {
        self.list_top + if self.has_help { 12.0 + HELP } else { 0.0 } + 8.0 + HINTS
    }

    /// `room` is the height that the list may have.
    fn with_list(mut self, page: &Page, view: &View, width: f64, room: f64) -> Layout {
        let count = page.items.len();
        // Numbers that should be equal may differ a little.
        let room = room + 0.01;
        let is_whole = count == 0 || self.list() <= room;
        // The headings of a table stay above it.
        let fixed = match page.items.first() {
            Some(Item { kind: Kind::Heading(columns), .. }) if !is_whole && count > 1 && !columns.is_empty() => 1,
            _ => 0,
        };
        let below = self.tops[fixed];
        let (first, end) = if is_whole { (0, count) } else { self.in_sight(page, view, fixed, room - below) };
        let mut rows = Vec::new();
        for item in (0..fixed).chain(first..end) {
            if page.items[item].weight == Weight::Banner {
                continue;
            }
            let mut lines = Vec::new();
            for (place, its) in &mut self.texts {
                if *place == item {
                    lines = std::mem::take(its);
                }
            }
            let above = if item < fixed { 0.0 } else { self.tops[first] - below };
            let gap = self.gaps[item];
            let top = self.list_top + self.tops[item] - above + gap;
            let has_line = gap > 0.0 && item != first;
            rows.push(Row { item, top, height: self.tops[item + 1] - self.tops[item] - gap, has_line, lines, before: 0.0 });
        }
        let whole = self.list();
        let list_height = if is_whole { whole } else { room };
        let part = if is_whole {
            None
        } else {
            let share = |at: usize| divide_or(self.tops[at] - below, whole - below, 0.0);
            Some((share(first), share(end)))
        };
        let mut y = self.list_top + list_height;
        let help_top = if self.has_help { Some(y + 12.0) } else { None };
        if help_top.is_some() {
            y += 12.0 + HELP;
        }
        let hints_top = y + 8.0;
        Layout {
            grid: Grid { x: 0.0, y: 0.0, scale: 1.0 },
            width,
            height: hints_top + HINTS,
            text: self.text,
            text_top: HEAD,
            tabs_top: self.tabs_top,
            list_top: self.list_top + below,
            list_height: list_height - below,
            rows,
            first,
            part,
            help_top,
            hints_top,
            hints: Vec::new(),
            banner: None,
        }
    }

    /// Whether the items from `first` to `last` fit.
    fn fits(&self, first: usize, last: usize, room: f64) -> bool {
        self.tops[last + 1] - self.tops[first] <= room
    }

    /// The first item to show, and the one after the last. The first `fixed` ones don't scroll.
    fn in_sight(&self, page: &Page, view: &View, fixed: usize, room: f64) -> (usize, usize) {
        let count = page.items.len();
        let mut first = view.first.clamp(fixed, count - 1);
        if let (Some(focus), true) = (view.focus, view.follows) {
            // The headings above the focus are to be seen with it, and so is what comes after the last one of all.
            let mut from = focus;
            while from > fixed && !page.items[from - 1].is_selectable() {
                from -= 1;
            }
            let mut to = focus;
            while to + 1 < count && !page.items[to + 1].is_selectable() {
                to += 1;
            }
            if to + 1 < count {
                to = focus;
            }
            while first < from && !self.fits(first, to, room) {
                first += 1;
            }
            first = first.min(from);
            while first < focus && !self.fits(first, focus, room) {
                first += 1;
            }
        }
        // No empty place below the last item.
        while first > fixed && self.fits(first - 1, count - 1, room) {
            first -= 1;
        }
        // A banner has no height here, so it is no step of the wheel.
        if first + 1 < count && page.items[first].weight == Weight::Banner {
            first += 1;
        }
        let mut end = first + 1;
        while end < count && self.fits(first, end, room) {
            end += 1;
        }
        (first, end)
    }
}

/// Which buttons do what now, by the device in use. The mouse needs none, but for what it can click on.
fn hints(canvas: &Canvas<'_>, scale: f64, width: f64, page: &Page, item: Option<&Item>, device: Device) -> Vec<Hint> {
    // The keys, a pad for the Xbox, one for the PlayStation, and what a wheel has for it. `None` is no hint.
    let by_device = |names: [&str; 3], on_wheel: Option<u32>| match device {
        Device::Keyboard => Some(String::from(names[0])),
        Device::Gamepad(PadKind::Xbox) => Some(String::from(names[1])),
        Device::Gamepad(PadKind::PlayStation) => Some(String::from(names[2])),
        Device::Wheel(_) => on_wheel.map(wheel_button_name),
        Device::Mouse => Some(String::new()),
    };
    let on_wheel = match device {
        Device::Wheel(hints) => hints,
        _ => WheelHints { choose: None, second: None, back: None, tabs: [None; 2] },
    };
    let is_mouse = device == Device::Mouse;
    let mut found: Vec<(Option<String>, &str, Option<Press>)> = Vec::new();
    if let Some(item) = item {
        if item.why_not.is_none() {
            if !is_mouse {
                let choose = by_device(["Enter", "A", "Cross"], on_wheel.choose);
                let (button, what) = match item.kind {
                    Kind::Switch(_) => (choose, "Switch"),
                    Kind::Slider { .. } => (Some(String::from("< >")), "Change"),
                    Kind::Choice { .. } => (choose, "Next"),
                    _ => (choose, "Choose"),
                };
                found.push((button, what, None));
            }
            if let Some(second) = &item.second {
                found.push(if is_mouse {
                    (Some(String::from("Right click")), second, None)
                } else {
                    (by_device(["Delete", "X", "Square"], on_wheel.second), second, Some(Press::Second))
                });
            }
        }
    }
    if let Some(back) = &page.back {
        found.push((by_device(["Escape", "B", "Circle"], on_wheel.back), back, Some(Press::Back)));
    }
    if page.tabs.len() > 1 && !is_mouse {
        let button = match (device, on_wheel.tabs) {
            (Device::Wheel(_), [Some(before), Some(after)]) => {
                Some(format!("{}, {}", wheel_button_name(before), wheel_button_name(after)))
            }
            (_, [before, after]) => by_device(["Page up, down", "LB RB", "L1 R1"], before.or(after)),
        };
        found.push((button, "Tabs", None));
    }
    let measured = |text: &str| divide_or(canvas.measure(text, scale * SMALL), scale, 0.0);
    let mut hints = Vec::new();
    let mut x = PAD;
    for (button, what, press) in found {
        let Some(button) = button else { continue };
        let (button, what) = if button.is_empty() { (String::from(what), "") } else { (button, what) };
        let chip = measured(&button) + 16.0;
        let whole = if what.is_empty() { chip } else { chip + 10.0 + measured(what) };
        // What doesn't fit is left out. The most useful ones come first.
        if x + whole > width - PAD + 1.0 {
            break;
        }
        hints.push(Hint { x, chip, width: whole, button, what: String::from(what), press });
        x += whole + 28.0;
    }
    hints
}

impl Layout {
    /// What is at a place in the window's pixels.
    pub(super) fn spot(&self, page: &Page, at: [i32; 2]) -> Option<Spot> {
        if let Some((item, grid)) = self.banner {
            let area = grid.area(0.0, 0.0, BANNER.0, BANNER.1);
            let (x, y) = (at[0] as f64 + 0.5, at[1] as f64 + 0.5);
            if x >= area.x && x < area.x + area.w && y >= area.y && y < area.y + area.h {
                return Some(Spot::Item(item, Part::Whole));
            }
        }
        // The middle of the pixel.
        let x = divide_or(at[0] as f64 + 0.5 - self.grid.x, self.grid.scale, -1.0);
        let y = divide_or(at[1] as f64 + 0.5 - self.grid.y, self.grid.scale, -1.0);
        let is_in = |from: f64, size: f64, value: f64| value >= from && value < from + size;
        let right = self.width - PAD;
        let count = page.tabs.len();
        if count > 0 && is_in(self.tabs_top - 8.0, TAB + 8.0, y) && is_in(PAD, right - PAD, x) {
            let tab = ((x - PAD) / (right - PAD) * count as f64) as usize;
            return Some(Spot::Tab(tab.min(count - 1)));
        }
        if is_in(PAD - REACH, right - PAD + 2.0 * REACH, x) {
            for row in &self.rows {
                if is_in(row.top, row.height, y) {
                    // The rows of a card that had no room beside the page aren't among its items, and nothing on them can be chosen.
                    let item = page.items.get(row.item)?;
                    if !item.is_selectable() {
                        return None;
                    }
                    return Some(Spot::Item(row.item, self.part_of(row, item, x)));
                }
            }
        }
        if is_in(self.hints_top + 28.0 - 0.7 * CHIP, 1.4 * CHIP, y) {
            for hint in &self.hints {
                if is_in(hint.x, hint.width, x) {
                    return hint.press.map(Spot::Hint);
                }
            }
        }
        None
    }

    fn part_of(&self, row: &Row, item: &Item, x: f64) -> Part {
        match &item.kind {
            Kind::Slider { .. } => {
                let left = bar_left(self.width);
                if x >= left - NEAR_BAR && x <= left + BAR + NEAR_BAR { Part::Bar(self.share_at(x)) } else { Part::Whole }
            }
            Kind::Choice { .. } if x >= row.before - 1.5 * ARROW && x < row.before + 6.0 => Part::Before,
            Kind::Cells(cells) => {
                for i in 0..cells.len() {
                    let (left, wide) = column(self.width, cells.len(), i);
                    if x >= left - 8.0 && x < left + wide - 8.0 {
                        return Part::Cell(i);
                    }
                }
                Part::Whole
            }
            _ => Part::Whole,
        }
    }

    /// The share of a slider's way that is at `x`.
    fn share_at(&self, x: f64) -> f64 {
        clamp_finite((x - bar_left(self.width)) / BAR, 0.0, 1.0)
    }

    /// The same for a pixel of the window, while a slider is dragged.
    pub(super) fn dragged(&self, at: [i32; 2]) -> f64 {
        self.share_at(divide_or(at[0] as f64 + 0.5 - self.grid.x, self.grid.scale, 0.0))
    }
}
