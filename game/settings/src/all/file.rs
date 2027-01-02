//! The settings as the text of a file, and back.

use super::table::{Range, Setting};
use super::values::{Values, LIMITS, PLACES};
use input::{Binding, Control, Controls};
use tb_text::{read_leniently, Lenient, Reader, Unknown, Writer};

const COMMENT: &str = "\
The settings of Trailbrake. The game writes this file anew when you change one of them there.
Keys and buttons go by the numbers of SDL, which stand for places on the keyboard and the gamepad.";

const SWITCH: [&str; 2] = ["off", "on"];
const KEYS: &str = "keys";
const BUTTONS: &str = "buttons";
/// In place of a key or a button.
const NONE: &str = "none";
/// Where the player has put the parts of the display: in the window, and in VR.
const LAYOUTS: [(&str, bool); 2] = [("places", false), ("places_in_vr", true)];
/// In the order of `hud::Part::ALL`.
const PARTS: [&str; PLACES] = ["times", "list", "map", "tyres", "speed", "radar", "mirror", "ping"];
/// How many controls there are. `Controls::new` takes no other number.
const CONTROLS: usize = 16;
/// For a control whose own key has another job: the letters and the digits.
const SPARE_KEYS: std::ops::Range<u32> = 4..40;

/// What a file says.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Found {
    /// With a default for all that the file doesn't say, or says wrong.
    pub(super) values: Values,
    pub(super) unknown: Vec<Unknown>,
    /// What is wrong with the file, for the player.
    pub(super) complaint: Option<String>,
}

impl Found {
    pub(super) fn standard() -> Found {
        Found { values: Values::standard(), unknown: Vec::new(), complaint: None }
    }
}

/// Takes any bytes.
pub(super) fn read(bytes: Vec<u8>) -> Found {
    let Ok(text) = String::from_utf8(bytes) else {
        let complaint = Some(String::from("settings.txt isn't a text, so all settings have their defaults"));
        return Found { complaint, ..Found::standard() };
    };
    // Some editors put this mark at the start.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let Lenient { value, errors, unknown } = read_leniently(text, take);
    let complaint = errors.first().map(|error| {
        let more = if errors.len() > 1 { format!(" ({} more)", errors.len() - 1) } else { String::new() };
        format!("settings.txt, {error}{more}. What can't be read has its default")
    });
    Found { values: value, unknown, complaint }
}

pub(super) fn write(values: &Values, unknown: &[Unknown]) -> Vec<u8> {
    let mut writer = Writer::new();
    for setting in Setting::ALL {
        let row = setting.row();
        let section = row.tab.section();
        match row.range {
            Range::Switch => writer.words(section, row.name, SWITCH[if values.is_on(setting) { 1 } else { 0 }]),
            Range::Choice { names, .. } => {
                if let Some(name) = names.get(values.choice(setting)) {
                    writer.words(section, row.name, name);
                }
            }
            Range::Percent { .. } | Range::Count { .. } | Range::Measure { .. } => writer.number(section, row.name, values.number(setting)),
        }
    }
    for control in Control::ALL {
        let [first, second] = values.controls().on(control).keys;
        let keys = match second {
            Some(second) => format!("{}, {second}", number_or_none(first)),
            None => number_or_none(first),
        };
        writer.words(KEYS, name_of(control), &keys);
    }
    for control in Control::ALL {
        writer.words(BUTTONS, name_of(control), &number_or_none(values.controls().on(control).button));
    }
    // A part at its usual place has no line, so that it follows a newer version.
    for (section, is_in_vr) in LAYOUTS {
        for (name, place) in PARTS.iter().zip(values.places(is_in_vr)) {
            if let Some([across, down, size]) = place {
                writer.words(section, name, &format!("{across}, {down}, {size}"));
            }
        }
    }
    // A control of a newer version whose key has a job here now. Two jobs would cost the player all keys there, and
    // without its line that control gets a free one.
    let mut unknown = unknown.to_vec();
    for unknown in &mut unknown {
        unknown.drop_fields(KEYS, |value| {
            value.split(',').any(|key| key.trim().parse::<u32>().is_ok_and(|key| values.controls().of_key(key).is_some()))
        });
        unknown.drop_fields(BUTTONS, |value| {
            value.trim().parse::<u32>().is_ok_and(|button| values.controls().of_button(button).is_some())
        });
    }
    writer.keep(&unknown);
    writer.finish(COMMENT).into_bytes()
}

fn number_or_none(number: Option<u32>) -> String {
    match number {
        Some(number) => format!("{number}"),
        None => String::from(NONE),
    }
}

/// The other way round. The outer `None` is for what is neither.
fn parsed(words: &str) -> Option<Option<u32>> {
    if words == NONE { Some(None) } else { words.parse::<u32>().ok().map(Some) }
}

fn take(reader: &mut Reader<'_>) -> Values {
    let mut values = Values::standard();
    for setting in Setting::ALL {
        let row = setting.row();
        let section = row.tab.section();
        let number = match row.range {
            Range::Switch => reader.choice_or(section, row.name, &SWITCH, row.default as usize) as f64,
            Range::Choice { names, .. } => reader.choice_or(section, row.name, names, row.default as usize) as f64,
            Range::Percent { least, most, .. } | Range::Count { least, most } | Range::Measure { least, most, .. } => {
                reader.number_or(section, row.name, row.default, least, most)
            }
        };
        values.set(setting, number);
    }
    values.set_controls(take_controls(reader));
    for (section, is_in_vr) in LAYOUTS {
        for (part, name) in PARTS.iter().enumerate() {
            values.set_place(is_in_vr, part, take_place(reader, section, name));
        }
    }
    values
}

fn take_place(reader: &mut Reader<'_>, section: &str, name: &str) -> Option<[f64; 3]> {
    let words = reader.words_if(section, name)?;
    let numbers: Vec<f64> = words.split(',').filter_map(|part| part.trim().parse::<f64>().ok()).collect();
    if let ([across, down, size], 3) = (numbers.as_slice(), words.split(',').count()) {
        let place = [*across, *down, *size];
        // Also false for what isn't a number.
        if place.iter().zip(LIMITS).all(|(number, (least, most))| *number >= least && *number <= most) {
            return Some(place);
        }
    }
    let line = reader.line_of(section, name);
    let message = format!("`{name}` needs how far across and down it is, from 0 to 100, and its size from 60 to 150, found `{words}`");
    reader.refuse(line, message);
    None
}

/// What the file says about one control. `None` for what it doesn't say, or says wrong.
#[derive(Clone, Copy)]
struct Said {
    keys: Option<[Option<u32>; 2]>,
    button: Option<Option<u32>>,
}

/// If what the file says clashes, all have their defaults. A control that it says nothing about, such as a new one, must not
/// take a key from another one, and gets a free key if its own isn't.
fn take_controls(reader: &mut Reader<'_>) -> Controls {
    let mut said = [Said { keys: None, button: None }; CONTROLS];
    let mut keys = Vec::new();
    let mut buttons = Vec::new();
    for i in 0..said.len() {
        let name = name_of(Control::ALL[i]);
        said[i] = Said { keys: take_keys(reader, name), button: take_button(reader, name) };
        if let Some(own) = said[i].keys {
            keys.extend(own.iter().flatten().copied());
        }
        if let Some(Some(button)) = said[i].button {
            buttons.push(button);
        }
    }
    let standard = Controls::standard();
    let mut bindings = [Binding { keys: [None, None], button: None }; CONTROLS];
    for i in 0..said.len() {
        let own = standard.on(Control::ALL[i]);
        bindings[i].keys = match said[i].keys {
            Some(said) => said,
            None => {
                let mut free = own.keys.map(|key| key.filter(|key| !keys.contains(key)));
                if free[0].is_none() && free[1].is_none() {
                    free[0] = SPARE_KEYS.clone().find(|key| !keys.contains(key));
                }
                keys.extend(free.iter().flatten().copied());
                free
            }
        };
        bindings[i].button = match said[i].button {
            Some(said) => said,
            None => own.button.filter(|button| !buttons.contains(button)),
        };
        if said[i].button.is_none() {
            buttons.extend(bindings[i].button);
        }
    }
    match Controls::new(bindings) {
        Some(controls) => controls,
        None => {
            reader.refuse(0, String::from("a key or button has two jobs or can't have one, so all have their defaults"));
            standard
        }
    }
}

/// The first may be missing while the second one is there.
fn take_keys(reader: &mut Reader<'_>, name: &str) -> Option<[Option<u32>; 2]> {
    let words = reader.words_if(KEYS, name)?;
    let mut keys = [None, None];
    let mut count = 0;
    for part in words.split(',') {
        match parsed(part.trim()) {
            Some(key) if count < 2 => keys[count] = key,
            _ => {
                let line = reader.line_of(KEYS, name);
                reader.refuse(line, format!("`{name}` needs the numbers of one or two keys, found `{words}`"));
                return None;
            }
        }
        count += 1;
    }
    Some(keys)
}

fn take_button(reader: &mut Reader<'_>, name: &str) -> Option<Option<u32>> {
    let words = reader.words_if(BUTTONS, name)?;
    let button = parsed(&words);
    if button.is_none() {
        let line = reader.line_of(BUTTONS, name);
        reader.refuse(line, format!("`{name}` needs the number of a button or `{NONE}`, found `{words}`"));
    }
    button
}

/// In the file.
fn name_of(control: Control) -> &'static str {
    match control {
        Control::Left => "left",
        Control::Right => "right",
        Control::Throttle => "throttle",
        Control::Brake => "brake",
        Control::ShiftUp => "shift_up",
        Control::ShiftDown => "shift_down",
        Control::Recover => "back_on_the_track",
        Control::Reset => "back_to_the_start",
        Control::Pause => "pause",
        Control::NextCamera => "next_camera",
        Control::Abs => "abs",
        Control::TractionControl => "traction_control",
        Control::Automatic => "automatic_shifting",
        Control::Mouse => "mouse_steering",
        Control::Practise => "practise_from_here",
        Control::Centre => "centre_the_view",
    }
}
