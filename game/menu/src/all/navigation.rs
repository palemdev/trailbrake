//! Which item has the focus, and what an event means for the page.

use super::drawing::GLOW_WIDTH;
use super::layout::{layout, Layout, Part, Spot, View};
use super::motion::{Entrance, Motion};
use super::page::{Answer, Id, Item, Kind, Page, Weight};
use canvas::{Area, Canvas, Sheet};
use math::clamp_finite;
use tb_types::{Event, PadId, PadKind, Texture, WheelId, WHEEL_HATS};

/// In seconds: until a held direction repeats, and then from one time to the next.
const FIRST_REPEAT: f64 = 0.4;
const NEXT_REPEAT: f64 = 0.1;
/// No frame repeats more often, however long it took.
const MOST_REPEATS: u32 = 3;
/// How long a page that the player didn't expect takes no choice, in seconds.
const READING: f64 = 0.3;
/// The stick counts as pressed from the first share of its way on, and as let go below the second one.
const PRESSED: f64 = 0.6;
const LET_GO: f64 = 0.4;
/// How far the mouse has to move until it counts, in pixels, so that a push against the desk changes nothing.
const AWAKE: i64 = 8;
/// Rows for each notch of the scroll wheel.
const ROWS_PER_NOTCH: f64 = 3.0;
/// SDL's number.
const LEFT_BUTTON: u32 = 1;
const RIGHT_BUTTON: u32 = 3;
/// No window is wider, in pixels.
const MOST_BESIDE: u32 = 1 << 24;

/// What was used last, which the hints go by. The game may still be driven with another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad(PadKind),
    /// The buttons of a steering wheel.
    Wheel(WheelHints),
    /// Only then the pointer is to be seen.
    Mouse,
}

/// Which buttons of a steering wheel the hints name. What is on none has no hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WheelHints {
    pub choose: Option<u32>,
    pub second: Option<u32>,
    pub back: Option<u32>,
    pub tabs: [Option<u32>; 2],
}

/// Counted from 1, as people do.
pub fn wheel_button_name(button: u32) -> String {
    if button < WHEEL_HATS {
        return format!("{}", button + 1);
    }
    let direction = ["up", "right", "down", "left"][(button % 4) as usize];
    format!("D-pad {direction}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Choose,
    Second,
    Back,
    TabBefore,
    TabAfter,
    /// The last character of a field.
    Erase,
}

/// What a held direction comes from, so that only its own end counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Key(u32),
    Button(PadId, u32),
    Stick(PadId),
    Wheel(WheelId, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    press: Press,
    from: Origin,
    /// Seconds until it repeats.
    wait: f64,
}

/// A gamepad with its left stick, positive to the right and down.
#[derive(Clone, Copy, Debug)]
struct Pad {
    id: PadId,
    kind: PadKind,
    x: f64,
    y: f64,
    /// It was near its middle since the page opened, or before it did.
    is_ready: bool,
}

impl Pad {
    fn is_near_the_middle(&self) -> bool {
        self.x.abs() < LET_GO && self.y.abs() < LET_GO
    }
}

/// By SDL's numbers, which stand for places.
fn press_of_key(scancode: u32) -> Option<Press> {
    Some(match scancode {
        82 => Press::Up,
        81 => Press::Down,
        80 => Press::Left,
        79 => Press::Right,
        // Enter, and the one of the number pad.
        40 | 88 => Press::Choose,
        // Delete, Escape, page up and page down.
        76 => Press::Second,
        41 => Press::Back,
        75 => Press::TabBefore,
        78 => Press::TabAfter,
        _ => return None,
    })
}

/// Whether a key may write something, or belongs to that: the letters, digits and signs, those of the number pad, space and
/// backspace.
fn is_for_writing(scancode: u32) -> bool {
    matches!(scancode, 4..=39 | 42 | 44..=56 | 84..=87 | 89..=100)
}

const BACKSPACE: u32 = 42;

fn press_of_button(button: u32) -> Option<Press> {
    Some(match button {
        0 => Press::Choose,
        1 => Press::Back,
        2 => Press::Second,
        9 => Press::TabBefore,
        10 => Press::TabAfter,
        11 => Press::Up,
        12 => Press::Down,
        13 => Press::Left,
        14 => Press::Right,
        _ => return None,
    })
}

/// Where a move or a press of the mouse is, for a page that has more to point at than its items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointing {
    /// In pixels, from the corner that the page's places count from.
    pub at: (f64, f64),
    /// Whether the page is there, as in the last picture.
    pub is_on_page: bool,
}

/// What lasts from page to page. It has to hear of every event, also while no page is open.
pub struct Menu {
    pub(super) letters: Texture,
    pub(super) sheet: Sheet,
    pub(super) device: Device,
    /// The gamepad that was used last.
    pad: Option<PadId>,
    focus: Option<Id>,
    /// The place of the focus in the page, for when its item is gone.
    place: usize,
    held: Option<Held>,
    /// The slider that the mouse holds.
    pub(super) dragged: Option<Id>,
    pads: Vec<Pad>,
    /// Seconds since the page opened.
    pub(super) age: f64,
    /// Which cell has the focus, in an item that has some. It stays from row to row.
    pub(super) cell: usize,
    /// The first item in sight.
    pub(super) first: usize,
    /// Whether the list scrolls to the focus. The wheel leaves it behind.
    follows: bool,
    /// Parts of a row that the wheel has turned.
    turned: f64,
    /// Where the mouse was when it began to move, until it counts.
    rest: Option<[i32; 2]>,
    /// Where the mouse is, from the page's corner.
    pointer: [i32; 2],
    /// Pixels of the window to the left and the right of what the page has.
    pub(super) beside: (u32, u32),
    /// Of the last picture: what the page has, and how much of it was taken above.
    pub(super) size: (u32, u32),
    pub(super) top: f64,
    /// How much a notice takes above what is beside the page.
    pub(super) aside: f64,
    /// The panel of the last picture.
    pub(super) panel: Area,
    pub(super) motion: Motion,
}

impl Menu {
    /// `letters` is the texture made from `canvas::letters()`.
    pub fn new(letters: Texture, device: Device) -> Menu {
        let sheet = Sheet::new();
        Menu {
            letters,
            sheet,
            device,
            pad: None,
            focus: None,
            place: 0,
            held: None,
            dragged: None,
            pads: Vec::new(),
            age: 0.0,
            cell: 0,
            first: 0,
            follows: true,
            turned: 0.0,
            rest: None,
            pointer: [-1, -1],
            beside: (0, 0),
            size: (0, 0),
            top: 0.0,
            aside: 0.0,
            panel: Area { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
            motion: Motion::none(),
        }
    }

    /// `None` for what isn't of the mouse, and while there is no pointer to be seen.
    pub fn pointing(&self, event: &Event) -> Option<Pointing> {
        let (Event::MouseMove { at, .. } | Event::MouseButton { at, .. }) = *event else { return None };
        if self.device != Device::Mouse {
            return None;
        }
        let [x, y] = self.within(at).map(|place| place as f64);
        let Area { x: left, y: top, w, h } = self.panel;
        Some(Pointing { at: (x, y), is_on_page: x >= left && y >= top && x < left + w && y < top + h })
    }

    pub fn device(&self) -> Device {
        self.device
    }

    /// The window goes on by so many pixels to the left and the right of the size that `quads` gets, as over the monitors beside
    /// the middle one. The page darkens that too, and has nothing else there.
    pub fn set_beside(&mut self, left: u32, right: u32) {
        // The mouse stays where it is in the window.
        self.pointer = self.of_window(self.pointer);
        self.rest = self.rest.map(|at| self.of_window(at));
        self.beside = (left.min(MOST_BESIDE), right.min(MOST_BESIDE));
        self.pointer = self.within(self.pointer);
        self.rest = self.rest.map(|at| self.within(at));
    }

    /// How far down a notice reaches that is beside the page and not above it, in pixels, or 0.
    pub fn set_aside(&mut self, aside: f64) {
        self.aside = aside;
    }

    /// Where the page's banner begins with its glow, in pixels from the left, if it is beside the page.
    pub fn banner_left(&self, page: &Page) -> Option<f64> {
        self.seen(page).banner.map(|(_, grid)| grid.across(-GLOW_WIDTH))
    }

    /// From the page's corner instead of the window's.
    fn within(&self, at: [i32; 2]) -> [i32; 2] {
        [at[0].saturating_sub(self.beside.0 as i32), at[1]]
    }

    /// The other way round.
    fn of_window(&self, at: [i32; 2]) -> [i32; 2] {
        [at[0].saturating_add(self.beside.0 as i32), at[1]]
    }

    /// Another page is there now, with the focus on `focus`, or on its first item. What is still held doesn't count for
    /// it.
    pub fn open(&mut self, focus: Option<Id>) {
        self.show_from_the_top(focus);
        self.held = None;
        self.dragged = None;
        self.age = 0.0;
        self.end_sticks();
    }

    /// From now on, what changes on a page glides there. A press counts at once all the same.
    pub fn begin_motion(&mut self) {
        self.motion.begin();
    }

    /// The page that `open` told of comes like this.
    pub fn enter(&mut self, entrance: Entrance) {
        self.motion.enter(entrance);
    }

    /// Those that are held don't count until they were near their middle.
    fn end_sticks(&mut self) {
        for i in 0..self.pads.len() {
            self.pads[i].is_ready = self.pads[i].is_near_the_middle();
        }
    }

    fn show_from_the_top(&mut self, focus: Option<Id>) {
        self.focus = focus;
        self.place = 0;
        self.cell = 0;
        self.first = 0;
        self.follows = true;
        self.turned = 0.0;
    }

    fn use_device(&mut self, device: Device) {
        self.device = device;
        self.rest = None;
    }

    /// The focus, to come back to it.
    pub fn focus(&self) -> Option<Id> {
        self.focus
    }

    /// Whether the page is open for long enough to answer it.
    pub fn takes_choices(&self, page: &Page) -> bool {
        !page.is_sudden || self.age >= READING
    }

    /// The place of the item with the focus. If it is gone, the nearest one that can have it does.
    pub(super) fn focused(&self, page: &Page) -> Option<usize> {
        let items = &page.items;
        if let Some(focus) = self.focus {
            for i in 0..items.len() {
                if items[i].id == focus && items[i].is_selectable() {
                    return Some(i);
                }
            }
        }
        for distance in 0..items.len() + 1 {
            let after = self.place + distance;
            if after < items.len() && items[after].is_selectable() {
                return Some(after);
            }
            if distance <= self.place && self.place - distance < items.len() && items[self.place - distance].is_selectable() {
                return Some(self.place - distance);
            }
        }
        // The page got much shorter.
        items.iter().rposition(|item| item.is_selectable())
    }

    /// For an event while no page is open.
    pub fn watch(&mut self, event: &Event) {
        match *event {
            Event::Key { down: true, .. } => self.use_device(Device::Keyboard),
            Event::PadButton { pad, down: true, .. } => self.use_pad(pad),
            Event::PadAxis { pad, axis, value } => {
                self.see_axis(pad, axis, value as f64);
            }
            Event::PadAdded { pad, kind } => self.meet(pad, kind),
            Event::PadRemoved(pad) => self.forget(pad),
            Event::WheelRemoved(_) => self.forget_wheel(),
            _ => {}
        }
    }

    /// Takes in one event, and adds what it asks for to `answers`. True if it was a press that the page had a use for,
    /// so that it must have no other effect.
    pub fn handle(&mut self, event: &Event, page: &Page, answers: &mut Vec<Answer>) -> bool {
        match *event {
            Event::Focus(false) | Event::Minimised(true) => {
                self.let_go(page, answers);
                self.drop_slider(answers);
                false
            }
            Event::PadAdded { pad, kind } => {
                self.meet(pad, kind);
                false
            }
            Event::PadRemoved(pad) => {
                let is_held = self.held.is_some_and(|held| match held.from {
                    Origin::Button(its, _) | Origin::Stick(its) => its == pad,
                    Origin::Key(_) | Origin::Wheel(..) => false,
                });
                if is_held {
                    self.let_go(page, answers);
                }
                self.forget(pad);
                false
            }
            Event::WheelButton { wheel, button, down: false } => {
                self.release(Origin::Wheel(wheel, button), page, answers);
                false
            }
            Event::WheelRemoved(wheel) => {
                if self.held.is_some_and(|held| matches!(held.from, Origin::Wheel(its, _) if its == wheel)) {
                    self.let_go(page, answers);
                }
                self.forget_wheel();
                false
            }
            Event::Key { scancode, down: true } => {
                self.use_device(Device::Keyboard);
                // While the player writes, no letter means anything else.
                let writes = self.wants_text(page) && is_for_writing(scancode);
                let press = if writes && scancode == BACKSPACE { Some(Press::Erase) } else { press_of_key(scancode) };
                press.is_some_and(|press| self.press(press, Origin::Key(scancode), page, answers)) || writes
            }
            Event::Typed(character) => {
                self.write(character, page, answers);
                true
            }
            Event::PadButton { pad, button, down: true } => {
                self.use_pad(pad);
                press_of_button(button).is_some_and(|press| self.press(press, Origin::Button(pad, button), page, answers))
            }
            Event::Key { scancode, down: false } => {
                self.release(Origin::Key(scancode), page, answers);
                false
            }
            Event::PadButton { pad, button, down: false } => {
                self.release(Origin::Button(pad, button), page, answers);
                false
            }
            Event::PadAxis { pad, axis, value } => {
                if self.see_axis(pad, axis, value as f64) {
                    self.follow_stick(pad, page, answers);
                }
                false
            }
            Event::MouseMove { at, .. } => {
                let at = self.within(at);
                self.pointer = at;
                if self.is_awake(at) {
                    self.point(at, page, answers);
                }
                false
            }
            // A click beside everything has no other effect either, or it would drive the car.
            Event::MouseButton { button: LEFT_BUTTON, down: true, at } => {
                // Nobody clicks on purpose with a pointer that isn't there, so this only shows it.
                let at = self.within(at);
                self.pointer = at;
                if self.device == Device::Mouse {
                    self.click(at, page, answers);
                } else {
                    self.use_device(Device::Mouse);
                }
                true
            }
            Event::MouseButton { button: RIGHT_BUTTON, down: true, at } => {
                let at = self.within(at);
                self.pointer = at;
                if self.device == Device::Mouse {
                    self.click_right(at, page, answers);
                } else {
                    self.use_device(Device::Mouse);
                }
                true
            }
            Event::MouseButton { button: LEFT_BUTTON, down: false, .. } => {
                self.drop_slider(answers);
                false
            }
            Event::MouseWheel { y, .. } => {
                self.scroll(y as f64);
                self.use_device(Device::Mouse);
                if self.dragged.is_none() {
                    self.point(self.pointer, page, answers);
                }
                true
            }
            _ => false,
        }
    }

    /// A button of a steering wheel that means `press` went down. Which one does what is the player's choice, so the caller
    /// has to say it, and what the hints are to name. `handle` takes the end of it.
    pub fn press_on_wheel(
        &mut self,
        (wheel, button): (WheelId, u32),
        press: Press,
        hints: WheelHints,
        page: &Page,
        answers: &mut Vec<Answer>,
    ) {
        self.use_device(Device::Wheel(hints));
        self.press(press, Origin::Wheel(wheel, button), page, answers);
    }

    /// The buttons that the hints name, which the player may have changed since the last press.
    pub fn set_wheel_hints(&mut self, hints: WheelHints) {
        if let Device::Wheel(shown) = &mut self.device {
            *shown = hints;
        }
    }

    /// Whether the focus is on a field, and the backend has to say what is typed.
    pub fn wants_text(&self, page: &Page) -> bool {
        self.focused(page).is_some_and(|place| {
            let item = &page.items[place];
            item.why_not.is_none() && matches!(item.kind, Kind::Field { .. })
        })
    }

    fn write(&mut self, character: char, page: &Page, answers: &mut Vec<Answer>) {
        let Some(place) = self.focused(page) else { return };
        let item = &page.items[place];
        if let (Kind::Field { text, most, .. }, None) = (&item.kind, &item.why_not) {
            let is_printable = character == ' ' || character.is_ascii_graphic();
            if is_printable && text.chars().count() < *most {
                let mut longer = text.clone();
                longer.push(character);
                answers.push(Answer::Typed(item.id, longer));
            }
            self.follows = true;
        }
    }

    /// Once per frame while a page is open. What is held repeats.
    pub fn pass(&mut self, seconds: f64, page: &Page, answers: &mut Vec<Answer>) {
        let seconds = clamp_finite(seconds, 0.0, 1.0);
        self.age += seconds;
        self.motion.pass(seconds);
        if let Some(place) = self.focused(page) {
            self.place = place;
            self.focus = Some(page.items[place].id);
        }
        let Some(mut held) = self.held else { return };
        held.wait -= seconds;
        for _ in 0..MOST_REPEATS {
            if held.wait > 0.0 {
                break;
            }
            held.wait += NEXT_REPEAT;
            self.act(held.press, true, page, answers);
        }
        held.wait = held.wait.max(0.0);
        self.held = Some(held);
    }

    /// Tells of a gamepad that came before the menu heard of events.
    pub fn meet(&mut self, id: PadId, kind: PadKind) {
        for i in 0..self.pads.len() {
            if self.pads[i].id == id {
                self.pads[i].kind = kind;
                return;
            }
        }
        self.pads.push(Pad { id, kind, x: 0.0, y: 0.0, is_ready: true });
    }

    fn use_pad(&mut self, id: PadId) {
        let mut kind = PadKind::Xbox;
        for pad in &self.pads {
            if pad.id == id {
                kind = pad.kind;
            }
        }
        self.pad = Some(id);
        self.use_device(Device::Gamepad(kind));
    }

    fn forget(&mut self, id: PadId) {
        self.pads.retain(|pad| pad.id != id);
        let was_used = self.pad == Some(id);
        if was_used {
            self.pad = None;
        }
        if matches!(self.device, Device::Gamepad(_)) && (was_used || self.pads.is_empty()) {
            self.use_device(Device::Keyboard);
        }
    }

    /// The hints would name buttons that may be gone.
    fn forget_wheel(&mut self) {
        if matches!(self.device, Device::Wheel(_)) {
            self.use_device(Device::Keyboard);
        }
    }

    /// True if it was one of the left stick.
    fn see_axis(&mut self, pad: PadId, axis: u32, value: f64) -> bool {
        if axis > 1 {
            return false;
        }
        let value = clamp_finite(value, -1.0, 1.0);
        let mut place = self.pads.len();
        for i in 0..self.pads.len() {
            if self.pads[i].id == pad {
                place = i;
            }
        }
        if place == self.pads.len() {
            self.meet(pad, PadKind::Xbox);
        }
        let stick = &mut self.pads[place];
        if axis == 0 {
            stick.x = value;
        } else {
            stick.y = value;
        }
        stick.is_ready = stick.is_ready || stick.is_near_the_middle();
        true
    }

    fn follow_stick(&mut self, pad: PadId, page: &Page, answers: &mut Vec<Answer>) {
        let Some(&stick) = self.pads.iter().find(|stick| stick.id == pad) else { return };
        let from = Origin::Stick(pad);
        if let Some(held) = self.held {
            if held.from == from {
                let still = match held.press {
                    Press::Up => -stick.y,
                    Press::Down => stick.y,
                    Press::Left => -stick.x,
                    _ => stick.x,
                };
                if still >= LET_GO {
                    return;
                }
                self.let_go(page, answers);
            }
        }
        if !stick.is_ready || stick.x.abs().max(stick.y.abs()) < PRESSED {
            return;
        }
        let press = if stick.y.abs() >= stick.x.abs() {
            if stick.y < 0.0 { Press::Up } else { Press::Down }
        } else if stick.x < 0.0 {
            Press::Left
        } else {
            Press::Right
        };
        self.use_pad(pad);
        self.press(press, from, page, answers);
    }

    /// True if the page had a use for it.
    fn press(&mut self, press: Press, from: Origin, page: &Page, answers: &mut Vec<Answer>) -> bool {
        self.drop_slider(answers);
        // Of two directions, the last one counts.
        if matches!(press, Press::Up | Press::Down | Press::Left | Press::Right | Press::Erase) {
            self.let_go(page, answers);
            self.held = Some(Held { press, from, wait: FIRST_REPEAT });
        }
        let needs_focus = !matches!(press, Press::Back | Press::TabBefore | Press::TabAfter);
        if needs_focus && !self.follows && !self.is_focus_in_sight(page) {
            // The wheel has left it behind. Nobody chooses what they don't see, so first it comes back.
            self.follows = true;
            return true;
        }
        self.act(press, false, page, answers)
    }

    fn is_focus_in_sight(&self, page: &Page) -> bool {
        let Some(focus) = self.focused(page) else { return true };
        let seen = self.seen(page);
        seen.banner.is_some_and(|(item, _)| item == focus) || seen.rows.iter().any(|row| row.item == focus)
    }

    fn release(&mut self, from: Origin, page: &Page, answers: &mut Vec<Answer>) {
        if self.held.is_some_and(|held| held.from == from) {
            self.let_go(page, answers);
        }
    }

    /// Ends what is held, and tells a slider that it has its value.
    fn let_go(&mut self, page: &Page, answers: &mut Vec<Answer>) {
        let Some(held) = self.held.take() else { return };
        if held.press != Press::Left && held.press != Press::Right {
            return;
        }
        if let Some(item) = self.focused(page).map(|place| &page.items[place]) {
            if item.why_not.is_none() && matches!(item.kind, Kind::Slider { .. }) {
                answers.push(Answer::LetGo(item.id));
            }
        }
    }

    fn act(&mut self, press: Press, is_repeat: bool, page: &Page, answers: &mut Vec<Answer>) -> bool {
        // Back also counts as a choice: it goes on driving, for one.
        let is_too_early = !self.takes_choices(page);
        match press {
            Press::Back => {
                if !is_too_early {
                    answers.push(Answer::Back);
                }
                return true;
            }
            Press::TabBefore | Press::TabAfter => {
                let count = page.tabs.len();
                if count < 2 {
                    return false;
                }
                let by = if press == Press::TabAfter { 1 } else { count - 1 };
                self.open_tab((page.tab.min(count - 1) + by) % count, page, answers);
                return true;
            }
            _ => {}
        }
        let Some(place) = self.focused(page) else {
            // A page to read still scrolls.
            if press == Press::Up || press == Press::Down {
                self.follows = false;
                self.first = if press == Press::Down { self.first + 1 } else { self.first.saturating_sub(1) };
            }
            return false;
        };
        let item = &page.items[place];
        match press {
            Press::Up | Press::Down => {
                self.move_focus(place, press == Press::Down, is_repeat, page);
                true
            }
            Press::Left | Press::Right => {
                self.follows = true;
                if matches!(item.kind, Kind::Button | Kind::Tile { .. }) {
                    return self.go_beside(place, press == Press::Right, page);
                }
                if let Kind::Cells(cells) = &item.kind {
                    let cell = self.cell.min(cells.len().max(1) - 1);
                    let next = if press == Press::Right { cell + 1 } else { cell.saturating_sub(1) };
                    self.cell = next.min(cells.len().max(1) - 1);
                } else if item.why_not.is_none() {
                    answers.extend(changed(item, press == Press::Right, is_repeat));
                }
                item.has_value()
            }
            Press::Erase => {
                if let (Kind::Field { text, .. }, None) = (&item.kind, &item.why_not) {
                    let mut shorter = text.clone();
                    if shorter.pop().is_some() {
                        answers.push(Answer::Typed(item.id, shorter));
                    }
                }
                true
            }
            Press::Choose => {
                if item.why_not.is_none() && !is_too_early {
                    answers.extend(chosen(item, self.cell));
                }
                true
            }
            _ => {
                if item.why_not.is_none() && item.second.is_some() && !is_too_early {
                    answers.push(Answer::Second(item.id));
                }
                item.second.is_some()
            }
        }
    }

    fn open_tab(&mut self, tab: usize, page: &Page, answers: &mut Vec<Answer>) {
        // What is held was meant for an item of this one.
        self.let_go(page, answers);
        self.end_sticks();
        // It has other items, and none of them had the focus.
        self.show_from_the_top(None);
        answers.push(Answer::Tab(tab));
    }

    /// What the layout goes by now.
    pub(super) fn view(&self, page: &Page) -> View {
        View { top: self.top, aside: self.aside, first: self.first, focus: self.focused(page), follows: self.follows, device: self.device }
    }

    /// Where the page is in a window of this size if no notice takes any of it, in pixels.
    pub fn place(&mut self, page: &Page, size: (u32, u32)) -> Area {
        let before = (self.size, self.top);
        (self.size, self.top) = (size, 0.0);
        let place = self.seen(page);
        (self.size, self.top) = before;
        place.grid.area(0.0, 0.0, place.width, place.height)
    }

    /// As in the last picture.
    fn seen(&self, page: &Page) -> Layout {
        let canvas = Canvas::new(&self.sheet, self.letters, self.size.0 as f64, self.size.1 as f64);
        layout(&canvas, &self.placed(page), &self.view(page))
    }

    /// Whether the mouse is what the player uses, now that it is at `at`.
    fn is_awake(&mut self, at: [i32; 2]) -> bool {
        if self.device == Device::Mouse {
            return true;
        }
        let from = *self.rest.get_or_insert(at);
        let (x, y) = (at[0] as i64 - from[0] as i64, at[1] as i64 - from[1] as i64);
        if x * x + y * y < AWAKE * AWAKE {
            return false;
        }
        self.use_device(Device::Mouse);
        true
    }

    /// The pointer is at `at` now. What is below it gets the focus, or the slider that is held follows it.
    fn point(&mut self, at: [i32; 2], page: &Page, answers: &mut Vec<Answer>) {
        let seen = self.seen(page);
        if let Some(id) = self.dragged {
            self.drag(id, seen.dragged(at), page, answers);
        } else if let Some(Spot::Item(place, part)) = seen.spot(page, at) {
            if self.focused(page) != Some(place) {
                // What is held was meant for the item that had the focus.
                self.let_go(page, answers);
                self.end_sticks();
            }
            self.focus_on(place, part, page);
        }
    }

    fn focus_on(&mut self, place: usize, part: Part, page: &Page) {
        self.place = place;
        self.focus = Some(page.items[place].id);
        // It is in sight, and nothing may move away below the pointer.
        self.follows = false;
        if let Part::Cell(cell) = part {
            self.cell = cell;
        }
    }

    fn click(&mut self, at: [i32; 2], page: &Page, answers: &mut Vec<Answer>) {
        self.let_go(page, answers);
        self.drop_slider(answers);
        match self.seen(page).spot(page, at) {
            Some(Spot::Tab(tab)) => {
                if tab != page.tab {
                    self.open_tab(tab, page, answers);
                }
            }
            Some(Spot::Hint(press)) => {
                self.act(press, false, page, answers);
            }
            Some(Spot::Item(place, part)) => {
                self.focus_on(place, part, page);
                let item = &page.items[place];
                match part {
                    Part::Bar(share) if item.why_not.is_none() => {
                        self.dragged = Some(item.id);
                        self.drag(item.id, share, page, answers);
                    }
                    Part::Bar(_) => {}
                    Part::Before => {
                        self.act(Press::Left, false, page, answers);
                    }
                    // Beside the cells there is nothing to choose.
                    Part::Whole if matches!(item.kind, Kind::Cells(_)) => {}
                    Part::Whole | Part::Cell(_) => {
                        self.act(Press::Choose, false, page, answers);
                    }
                }
                // Left moves the list to the focus, which is in sight already.
                self.follows = false;
            }
            None => {}
        }
    }

    /// The second action of what is below the pointer. A hint for it couldn't be clicked: on the way there, the pointer gives
    /// the focus to other items.
    fn click_right(&mut self, at: [i32; 2], page: &Page, answers: &mut Vec<Answer>) {
        self.let_go(page, answers);
        self.drop_slider(answers);
        if let Some(Spot::Item(place, part)) = self.seen(page).spot(page, at) {
            self.focus_on(place, part, page);
            self.act(Press::Second, false, page, answers);
        }
    }

    /// The slider goes to the step that is nearest to this share of its way.
    fn drag(&mut self, id: Id, share: f64, page: &Page, answers: &mut Vec<Answer>) {
        for item in &page.items {
            if let (true, Kind::Slider { value, least, most, step, .. }) = (item.id == id, &item.kind) {
                let next = nearest_step(share, *least, *most, *step);
                if next != *value {
                    answers.push(Answer::Moved(id, next));
                }
            }
        }
    }

    fn drop_slider(&mut self, answers: &mut Vec<Answer>) {
        if let Some(id) = self.dragged.take() {
            answers.push(Answer::LetGo(id));
        }
    }

    /// `away` is in notches, positive away from the player, which shows what is further up.
    fn scroll(&mut self, away: f64) {
        self.turned -= ROWS_PER_NOTCH * clamp_finite(away, -10.0, 10.0);
        let rows = self.turned.trunc();
        self.turned -= rows;
        self.follows = false;
        // The layout knows where the list ends.
        let by = rows.abs() as usize;
        self.first = if rows > 0.0 { self.first.saturating_add(by) } else { self.first.saturating_sub(by) };
    }

    /// From a button to the page's banner, which is at the right of all, and back to the first item. True if that is a way.
    fn go_beside(&mut self, from: usize, is_right: bool, page: &Page) -> bool {
        let page = &self.placed(page);
        let is_banner = |item: &Item| item.weight == Weight::Banner;
        if is_banner(&page.items[from]) == is_right {
            return false;
        }
        let Some(banner) = page.items.iter().position(is_banner) else { return false };
        let first = page.items.iter().position(|item| item.is_selectable() && !is_banner(item));
        let Some(to) = (if is_right { Some(banner) } else { first }) else { return false };
        self.place = to;
        self.focus = Some(page.items[to].id);
        true
    }

    /// The ends of the list are joined, but whoever holds the key stops there.
    fn move_focus(&mut self, from: usize, is_down: bool, is_repeat: bool, page: &Page) {
        self.follows = true;
        let count = page.items.len();
        let mut at = from;
        for _ in 0..count {
            let is_end = if is_down { at + 1 >= count } else { at == 0 };
            if is_end && is_repeat {
                return;
            }
            at = if is_down { (at + 1) % count } else { (at + count - 1) % count };
            if page.items[at].is_selectable() {
                self.place = at;
                self.focus = Some(page.items[at].id);
                return;
            }
        }
    }
}

fn chosen(item: &Item, cell: usize) -> Option<Answer> {
    match &item.kind {
        Kind::Button | Kind::Tile { .. } | Kind::Row(_) | Kind::Field { .. } => Some(Answer::Chosen(item.id)),
        Kind::Cells(cells) if !cells.is_empty() => Some(Answer::Cell(item.id, cell.min(cells.len() - 1))),
        Kind::Switch(is_on) => Some(Answer::Switched(item.id, !*is_on)),
        Kind::Choice { options, at } if !options.is_empty() => Some(Answer::Picked(item.id, (*at + 1) % options.len())),
        _ => None,
    }
}

/// By left and right. A held key moves a slider, and changes nothing else.
fn changed(item: &Item, is_up: bool, is_repeat: bool) -> Option<Answer> {
    match &item.kind {
        Kind::Switch(is_on) if *is_on != is_up && !is_repeat => Some(Answer::Switched(item.id, is_up)),
        Kind::Choice { options, at } if !is_repeat => {
            let next = if is_up { at + 1 } else { at.wrapping_sub(1) };
            if next < options.len() { Some(Answer::Picked(item.id, next)) } else { None }
        }
        Kind::Slider { value, least, most, step, .. } => {
            let next = stepped(*value, *least, *most, *step, is_up);
            if next == *value { None } else { Some(Answer::Moved(item.id, next)) }
        }
        _ => None,
    }
}

/// The value on the slider's steps that is nearest to a share of its way. Its end is one, also between two steps.
pub(super) fn nearest_step(share: f64, least: f64, most: f64, step: f64) -> f64 {
    let value = least + clamp_finite(share, 0.0, 1.0) * (most - least);
    if !(step > 0.0) || !(most > least) || share >= 1.0 {
        return clamp_finite(value, least, most);
    }
    clamp_finite(least + ((value - least) / step).round() * step, least, most)
}

/// The next value on the slider's steps, which count from `least`.
pub(super) fn stepped(value: f64, least: f64, most: f64, step: f64, is_up: bool) -> f64 {
    if !(step > 0.0) || !(most > least) {
        return value;
    }
    // A value between two steps goes to the next one, and not beyond it.
    let steps = (clamp_finite(value, least, most) - least) / step;
    let next = if is_up { (steps + 1e-6).floor() + 1.0 } else { (steps - 1e-6).ceil() - 1.0 };
    clamp_finite(least + next * step, least, most)
}
