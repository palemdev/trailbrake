//! The settings on the screen.

use super::names::Names;
use super::table::{Range, Setting, Tab};
use super::values::Settings;
use input::{Control, Controls, Refusal};
use menu::{Answer, Id, Item, Kind, Page, Place};
use tb_types::Event;

/// The ids of the settings and of the controls count from here, in the order of their lists.
const SETTINGS: Id = 1;
const CONTROLS: Id = 100;
const DEFAULTS: Id = 200;

/// How long a new key may take, in seconds.
const PATIENCE: f64 = 5.0;
/// Which cell of a control is its button.
const BUTTON: usize = 2;

/// By SDL's numbers.
const ESCAPE: u32 = 41;
const EAST: u32 = 1;
const START: u32 = 6;

const CHOOSE: &str = "Choose a key or a button to change it.";

/// The next key or button is for this place.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Waiting {
    control: Control,
    cell: usize,
    /// In seconds.
    left: f64,
}

/// The page with the settings: what is open there, and which key is being changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    tab: Tab,
    waiting: Option<Waiting>,
    /// What became of the last change of a key.
    message: Option<String>,
}

impl Sheet {
    pub fn new() -> Sheet {
        Sheet { tab: Tab::Driving, waiting: None, message: None }
    }

    /// Whether the next key or button gets a job, whatever it did before.
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn page(&self, settings: &Settings, names: &Names) -> Page {
        let mut items = Vec::new();
        add_settings(&mut items, self.tab, settings);
        if self.tab == Tab::Controls {
            self.add_controls(&mut items, names);
        }
        let mut tabs = Vec::new();
        let mut place = 0;
        for i in 0..Tab::ALL.len() {
            tabs.push(String::from(Tab::ALL[i].label()));
            if Tab::ALL[i] == self.tab {
                place = i;
            }
        }
        Page {
            title: String::from("Settings"),
            subtitle: String::new(),
            text: String::new(),
            tabs,
            tab: place,
            items,
            place: Place::Wide,
            darkness: 0.5,
            is_sudden: false,
            back: Some(String::from("Back")),
        }
    }

    fn add_controls(&self, items: &mut Vec<Item>, names: &Names) {
        let columns = vec![String::from("Key"), String::from("Second key"), String::from("Gamepad")];
        items.push(Item::new(0, "", Kind::Heading(columns)));
        let help = self.help(names);
        for i in 0..Control::ALL.len() {
            let control = Control::ALL[i];
            let mut cells = names.cells_of(control).to_vec();
            if let Some(waiting) = &self.waiting {
                if waiting.control == control {
                    cells[waiting.cell] = String::from("...");
                }
            }
            items.push(Item::new(CONTROLS + i as Id, label(control), Kind::Cells(cells)).with_help(&help));
        }
        items.push(Item::heading("Always the same"));
        items.push(Item::fact("Steer", "Left stick"));
        items.push(Item::fact("Throttle, brake", "Right trigger, left trigger"));
        items.push(Item::fact("Pause", &format!("Escape, {}", names.start())));
        items.push(Item::fact("Fullscreen", "F11"));
        items.push(Item::fact("Read the car's file", "F5"));
        items.push(Item::fact("Quit from a page", "F10"));
        items.push(Item::text("The car starts in first gear. For reverse, stop and shift down twice."));
        items.push(Item::button(DEFAULTS, "All keys and buttons as they were").with_help("Each control gets its default."));
    }

    /// The line at the bottom while the focus is on a control.
    fn help(&self, names: &Names) -> String {
        match (&self.waiting, &self.message) {
            (Some(Waiting { control, cell, left }), _) => {
                let (what, stop) = if *cell == BUTTON { ("button", names.start()) } else { ("key", "Escape") };
                let seconds = left.ceil().max(1.0);
                format!("Press the new {what} for \"{}\", or {stop} to leave it. {seconds} s", label(*control))
            }
            (None, Some(message)) => message.clone(),
            (None, None) => String::from(CHOOSE),
        }
    }

    /// Does what the player wants. False if that is up to the caller, such as going back. `has_pad` says whether there is a
    /// gamepad.
    pub fn answer(&mut self, answer: &Answer, settings: &mut Settings, has_pad: bool) -> bool {
        self.message = None;
        if change(answer, settings) {
            return true;
        }
        match *answer {
            Answer::Tab(tab) => {
                if let Some(tab) = Tab::ALL.get(tab) {
                    self.tab = *tab;
                }
            }
            Answer::Chosen(DEFAULTS) => settings.choose_controls(Controls::standard()),
            Answer::Cell(id, cell) if cell <= BUTTON => {
                let Some(control) = control_of(id) else { return true };
                if cell == BUTTON && !has_pad {
                    self.message = Some(String::from("Connect a gamepad to change its buttons."));
                } else {
                    self.waiting = Some(Waiting { control, cell, left: PATIENCE });
                }
            }
            Answer::Back | Answer::Go | Answer::Asked(_) => return false,
            _ => {}
        }
        true
    }

    /// Once per frame.
    pub fn pass(&mut self, frame_time: f64) {
        if let Some(waiting) = &mut self.waiting {
            waiting.left -= frame_time;
            if !(waiting.left > 0.0) {
                self.waiting = None;
                self.message = Some(String::from("Nothing was pressed, so it stays as it was."));
            }
        }
    }

    /// Has to hear of every event first. True if nothing else may.
    pub fn handle(&mut self, event: &Event, settings: &mut Settings) -> bool {
        let Some(Waiting { control, cell, .. }) = self.waiting else { return false };
        let is_button = cell == BUTTON;
        let new = match *event {
            // Whoever comes back doesn't know any more what the page waits for.
            Event::Focus(false) | Event::Minimised(true) | Event::PadRemoved(_) => {
                self.waiting = None;
                return false;
            }
            Event::Key { scancode, down: true } if scancode == ESCAPE => None,
            Event::Key { scancode, down: true } if !is_button => Some(scancode),
            Event::PadButton { button, down: true, .. } if button == START || (button == EAST && !is_button) => None,
            Event::PadButton { button, down: true, .. } if is_button => Some(button),
            // The other device: it may be hit by chance.
            Event::Key { down: true, .. } | Event::PadButton { down: true, .. } => return true,
            Event::MouseButton { down: true, .. } => None,
            _ => return false,
        };
        self.waiting = None;
        if let Some(new) = new {
            self.message = Some(assign(control, cell, new, settings));
        }
        true
    }
}

/// What a race is like, for its own page. The ids are those of the settings, from 1 to 99.
pub fn race_items(settings: &Settings) -> Vec<Item> {
    let mut items = Vec::new();
    add_settings(&mut items, Tab::Race, settings);
    items
}

fn add_settings(items: &mut Vec<Item>, tab: Tab, settings: &Settings) {
    for i in 0..Setting::ALL.len() {
        let setting = Setting::ALL[i];
        if setting.row().tab == tab {
            items.push(item(SETTINGS + i as Id, setting, settings));
        }
    }
}

/// Changes the setting that the answer is about. False if it is about something else.
pub fn change(answer: &Answer, settings: &mut Settings) -> bool {
    let (id, value) = match *answer {
        Answer::Switched(id, is_on) => (id, if is_on { 1.0 } else { 0.0 }),
        Answer::Picked(id, at) => (id, at as f64),
        Answer::Moved(id, value) => (id, value),
        Answer::Second(id) => (id, setting_of(id).map_or(0.0, |setting| setting.row().default)),
        _ => return false,
    };
    if let Some(setting) = setting_of(id) {
        settings.choose(setting, value);
    }
    true
}

/// Gives what became of it, for the player.
fn assign(control: Control, cell: usize, new: u32, settings: &mut Settings) -> String {
    let what = if cell == BUTTON { "button" } else { "key" };
    let mut controls = *settings.present().controls();
    let (other, result) = if cell == BUTTON {
        (controls.of_button(new), controls.assign_button(control, new))
    } else {
        (controls.of_key(new), controls.assign_key(control, cell == 1, new))
    };
    match result {
        Ok(()) => {
            let had_one = match settings.present().controls().on(control) {
                binding if cell == BUTTON => binding.button.is_some(),
                binding => binding.keys[if cell == 1 { 1 } else { 0 }].is_some(),
            };
            settings.choose_controls(controls);
            match other {
                Some(other) if other != control && had_one => {
                    format!("\"{}\" and \"{}\" have swapped their {what}s.", label(control), label(other))
                }
                Some(other) if other != control => {
                    format!("\"{}\" has that {what} now, and \"{}\" doesn't.", label(control), label(other))
                }
                _ => format!("\"{}\" has a new {what}.", label(control)),
            }
        }
        Err(Refusal::Fixed) => format!("That {what} always does the same, so nothing has changed."),
        Err(Refusal::OnlyKeyOf(other)) => {
            format!("That is the only key of \"{}\", so nothing has changed.", label(other))
        }
    }
}

fn item(id: Id, setting: Setting, settings: &Settings) -> Item {
    let row = setting.row();
    let value = settings.present().number(setting);
    let kind = match row.range {
        Range::Switch => Kind::Switch(settings.present().is_on(setting)),
        Range::Choice { labels, .. } => {
            let mut options = Vec::new();
            for label in labels {
                options.push(String::from(*label));
            }
            Kind::Choice { options, at: settings.present().choice(setting) }
        }
        Range::Percent { least, most, step } => Kind::Slider { value, least, most, step, unit: String::from("%") },
        Range::Count { least, most } => Kind::Slider { value, least, most, step: 1.0, unit: String::new() },
    };
    let second = if let Range::Switch = row.range { None } else { Some(String::from("Default")) };
    Item { second, ..Item::new(id, row.label, kind).with_help(row.help) }
}

fn setting_of(id: Id) -> Option<Setting> {
    if id < SETTINGS { None } else { Setting::ALL.get((id - SETTINGS) as usize).copied() }
}

fn control_of(id: Id) -> Option<Control> {
    if id < CONTROLS { None } else { Control::ALL.get((id - CONTROLS) as usize).copied() }
}

/// What the player calls it.
fn label(control: Control) -> &'static str {
    match control {
        Control::Left => "Steer left",
        Control::Right => "Steer right",
        Control::Throttle => "Throttle",
        Control::Brake => "Brake",
        Control::ShiftUp => "Shift up",
        Control::ShiftDown => "Shift down",
        Control::Recover => "Back on the track",
        Control::Reset => "Back to the start",
        Control::Pause => "Pause",
        Control::NextCamera => "Next camera",
        Control::Abs => "ABS on, off",
        Control::TractionControl => "Traction control on, off",
        Control::Automatic => "Automatic on, off",
        Control::Mouse => "Mouse steering on, off",
    }
}
