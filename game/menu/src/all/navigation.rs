//! Which item has the focus, and what an event means for the page.

use super::page::{Answer, Id, Item, Kind, Page};
use canvas::Sheet;
use math::clamp_finite;
use tb_types::{Event, PadId, Texture};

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

/// What was used last, which the hints go by. The game may still be driven with another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Up,
    Down,
    Left,
    Right,
    Choose,
    Second,
    Back,
    TabBefore,
    TabAfter,
}

/// What a held direction comes from, so that only its own end counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Key(u32),
    Button(PadId, u32),
    Stick(PadId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    press: Press,
    from: Origin,
    /// Seconds until it repeats.
    wait: f64,
}

/// The left stick of a gamepad, positive to the right and down.
#[derive(Clone, Copy, Debug)]
struct Stick {
    pad: PadId,
    x: f64,
    y: f64,
    /// It was near its middle since the page opened, or before it did.
    is_ready: bool,
}

impl Stick {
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

/// What lasts from page to page. It has to hear of every event, also while no page is open.
pub struct Menu {
    pub(super) letters: Texture,
    pub(super) sheet: Sheet,
    pub(super) device: Device,
    focus: Option<Id>,
    /// The place of the focus in the page, for when its item is gone.
    place: usize,
    held: Option<Held>,
    sticks: Vec<Stick>,
    /// Seconds since the page opened.
    age: f64,
}

impl Menu {
    /// `letters` is the texture made from `canvas::letters()`.
    pub fn new(letters: Texture, device: Device) -> Menu {
        let sheet = Sheet::new();
        Menu { letters, sheet, device, focus: None, place: 0, held: None, sticks: Vec::new(), age: 0.0 }
    }

    pub fn device(&self) -> Device {
        self.device
    }

    /// Another page is there now, with the focus on `focus`, or on its first item. What is still held doesn't count for
    /// it.
    pub fn open(&mut self, focus: Option<Id>) {
        self.focus = focus;
        self.place = 0;
        self.held = None;
        self.age = 0.0;
        for i in 0..self.sticks.len() {
            self.sticks[i].is_ready = self.sticks[i].is_near_the_middle();
        }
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
            Event::Key { down: true, .. } => self.device = Device::Keyboard,
            Event::PadButton { down: true, .. } => self.device = Device::Gamepad,
            Event::PadAxis { pad, axis, value } => {
                self.see_axis(pad, axis, value as f64);
            }
            Event::PadRemoved(pad) => self.forget(pad),
            _ => {}
        }
    }

    /// Takes in one event, and adds what it asks for to `answers`. True if it was a press that the page had a use for,
    /// so that it must have no other effect.
    pub fn handle(&mut self, event: &Event, page: &Page, answers: &mut Vec<Answer>) -> bool {
        match *event {
            Event::Focus(false) | Event::Minimised(true) => {
                self.let_go(page, answers);
                false
            }
            Event::PadRemoved(pad) => {
                let is_held = self.held.is_some_and(|held| match held.from {
                    Origin::Button(its, _) | Origin::Stick(its) => its == pad,
                    Origin::Key(_) => false,
                });
                if is_held {
                    self.let_go(page, answers);
                }
                self.forget(pad);
                false
            }
            Event::Key { scancode, down: true } => {
                self.device = Device::Keyboard;
                press_of_key(scancode).is_some_and(|press| self.press(press, Origin::Key(scancode), page, answers))
            }
            Event::PadButton { pad, button, down: true } => {
                self.device = Device::Gamepad;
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
            _ => false,
        }
    }

    /// Once per frame while a page is open. What is held repeats.
    pub fn pass(&mut self, seconds: f64, page: &Page, answers: &mut Vec<Answer>) {
        let seconds = clamp_finite(seconds, 0.0, 1.0);
        self.age += seconds;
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

    fn forget(&mut self, pad: PadId) {
        self.sticks.retain(|stick| stick.pad != pad);
        if self.device == Device::Gamepad {
            self.device = Device::Keyboard;
        }
    }

    /// True if it was one of the left stick.
    fn see_axis(&mut self, pad: PadId, axis: u32, value: f64) -> bool {
        if axis > 1 {
            return false;
        }
        let value = clamp_finite(value, -1.0, 1.0);
        let mut place = self.sticks.len();
        for i in 0..self.sticks.len() {
            if self.sticks[i].pad == pad {
                place = i;
            }
        }
        if place == self.sticks.len() {
            self.sticks.push(Stick { pad, x: 0.0, y: 0.0, is_ready: true });
        }
        let stick = &mut self.sticks[place];
        if axis == 0 {
            stick.x = value;
        } else {
            stick.y = value;
        }
        stick.is_ready = stick.is_ready || stick.is_near_the_middle();
        true
    }

    fn follow_stick(&mut self, pad: PadId, page: &Page, answers: &mut Vec<Answer>) {
        let Some(&stick) = self.sticks.iter().find(|stick| stick.pad == pad) else { return };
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
        self.device = Device::Gamepad;
        self.press(press, from, page, answers);
    }

    /// True if the page had a use for it.
    fn press(&mut self, press: Press, from: Origin, page: &Page, answers: &mut Vec<Answer>) -> bool {
        // Of two directions, the last one counts.
        if matches!(press, Press::Up | Press::Down | Press::Left | Press::Right) {
            self.let_go(page, answers);
            self.held = Some(Held { press, from, wait: FIRST_REPEAT });
        }
        self.act(press, false, page, answers)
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
                answers.push(Answer::Tab((page.tab.min(count - 1) + by) % count));
                return true;
            }
            _ => {}
        }
        let Some(place) = self.focused(page) else { return false };
        let item = &page.items[place];
        match press {
            Press::Up | Press::Down => {
                self.move_focus(place, press == Press::Down, is_repeat, page);
                true
            }
            Press::Left | Press::Right => {
                if item.why_not.is_none() {
                    answers.extend(changed(item, press == Press::Right, is_repeat));
                }
                item.has_value()
            }
            Press::Choose => {
                if item.why_not.is_none() && !is_too_early {
                    answers.extend(chosen(item));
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

    /// The ends of the list are joined, but whoever holds the key stops there.
    fn move_focus(&mut self, from: usize, is_down: bool, is_repeat: bool, page: &Page) {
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

fn chosen(item: &Item) -> Option<Answer> {
    match &item.kind {
        Kind::Button | Kind::Row(_) => Some(Answer::Chosen(item.id)),
        Kind::Switch(is_on) => Some(Answer::Switched(item.id, !*is_on)),
        Kind::Choice { options, at } if !options.is_empty() => Some(Answer::Picked(item.id, (*at + 1) % options.len())),
        _ => None,
    }
}

/// By left and right. A held key moves a slider, and changes nothing else again and again.
fn changed(item: &Item, is_up: bool, is_repeat: bool) -> Option<Answer> {
    match &item.kind {
        Kind::Switch(is_on) if *is_on != is_up => Some(Answer::Switched(item.id, is_up)),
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
