//! What one needs to drive off, in brief. The settings have all controls.

use super::Names;
use input::Control;
use menu::{Device, Item};

const PRACTISE: &str = "Practise from here";

/// The gamepad's button if it has one for this, or the keys.
pub fn presses(device: Device, names: &Names, control: Control) -> String {
    match (device, names.button(control)) {
        (Device::Gamepad(_), button) if button != "-" => String::from(button),
        _ => names.keys(control),
    }
}

/// The most important ones on this device. The website's demo has no exercises.
pub fn controls_in_brief(device: Device, names: &Names, is_demo: bool) -> Vec<Item> {
    let mut items = vec![Item::heading("Controls")];
    let lines = if let Device::Gamepad(_) = device {
        [
            ("Steer", String::from("Left stick")),
            ("Throttle", String::from("Right trigger")),
            ("Brake", String::from("Left trigger")),
            ("Shift up", String::from(names.button(Control::ShiftUp))),
            ("Shift down", String::from(names.button(Control::ShiftDown))),
            ("Back on the track", String::from(names.button(Control::Recover))),
            (PRACTISE, String::from(names.button(Control::Practise))),
            ("Pause", String::from(names.start())),
        ]
    } else {
        [
            ("Steer", format!("{} and {}", names.key(Control::Left), names.key(Control::Right))),
            ("Throttle", names.keys(Control::Throttle)),
            ("Brake", names.keys(Control::Brake)),
            ("Shift up", String::from(names.key(Control::ShiftUp))),
            ("Shift down", String::from(names.key(Control::ShiftDown))),
            ("Back on the track", names.keys(Control::Recover)),
            (PRACTISE, names.keys(Control::Practise)),
            ("Pause", format!("Escape or {}", names.key(Control::Pause))),
        ]
    };
    for (control, place) in &lines {
        if is_demo && *control == PRACTISE {
            continue;
        }
        items.push(Item::fact(control, place));
    }
    items
}

/// The same during an exercise, where the button that made it asks for a review.
pub fn controls_in_exercise(device: Device, names: &Names) -> Vec<Item> {
    let mut items = controls_in_brief(device, names, false);
    for item in items.iter_mut().filter(|item| item.label == PRACTISE) {
        item.label = String::from("Review");
    }
    items
}
