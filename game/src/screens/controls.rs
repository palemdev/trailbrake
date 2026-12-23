//! What each control does.

use super::side;
use menu::{Device, Id, Item, Kind, Page, Place};

/// A control, and where it is on a gamepad and on the keyboard.
const CONTROLS: [[&str; 3]; 15] = [
    ["Steer", "Left stick", "A and D, or left and right"],
    ["Throttle", "Right trigger", "W or up"],
    ["Brake", "Left trigger", "S or down"],
    ["Shift up, down", "Right, left shoulder", "E, Q"],
    ["Back on the track", "X", "T"],
    ["Pause", "Start (menu)", "Escape or P"],
    ["Back to the start", "Back (view)", "R"],
    ["Next camera", "Y", "C"],
    ["ABS", "D-pad left", "1, on and off"],
    ["Traction control", "D-pad right", "2, on and off"],
    ["Automatic shifting", "D-pad up", "3, on and off"],
    ["Mouse steering", "-", "M, on and off"],
    ["Reload car file", "-", "F5"],
    ["Fullscreen", "-", "F11"],
    ["Quit", "-", "F10, in a pause"],
];
/// The first ones are what one needs to drive off.
const NEEDED: usize = 6;
const NOTES: [&str; 2] = [
    "The cameras are behind the car, in its cockpit, on its bonnet and above it.",
    "The car starts in first gear. For reverse, stop and shift down twice.",
];

pub(super) fn page() -> Page {
    let mut items =
        vec![Item::new(0, "", Kind::Heading(vec![String::from("Gamepad"), String::from("Keyboard")]))];
    for (i, [control, pad, keys]) in CONTROLS.iter().enumerate() {
        items.push(Item::new(1 + i as Id, control, Kind::Row(vec![String::from(*pad), String::from(*keys)])));
    }
    for note in NOTES {
        items.push(Item::text(note));
    }
    Page { place: Place::Centre, ..side("Controls", items) }
}

/// The most important ones on this device.
pub(super) fn in_brief(device: Device) -> Vec<Item> {
    let mut items = vec![Item::heading("Controls")];
    for [control, pad, keys] in &CONTROLS[..NEEDED] {
        items.push(Item::fact(control, if let Device::Gamepad(_) = device { pad } else { keys }));
    }
    items
}
