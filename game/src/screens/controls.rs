//! What one needs to drive off, in brief. The settings have all controls.

use input::Control;
use menu::{Device, Item};
use settings::Names;

/// The most important ones on this device.
pub(super) fn in_brief(device: Device, names: &Names) -> Vec<Item> {
    let mut items = vec![Item::heading("Controls")];
    let lines = if let Device::Gamepad(_) = device {
        [
            ("Steer", String::from("Left stick")),
            ("Throttle", String::from("Right trigger")),
            ("Brake", String::from("Left trigger")),
            ("Shift up, down", format!("{}, {}", names.button(Control::ShiftUp), names.button(Control::ShiftDown))),
            ("Back on the track", String::from(names.button(Control::Recover))),
            ("Pause", String::from(names.start())),
        ]
    } else {
        [
            ("Steer", format!("{} and {}", names.key(Control::Left), names.key(Control::Right))),
            ("Throttle", names.keys(Control::Throttle)),
            ("Brake", names.keys(Control::Brake)),
            ("Shift up, down", format!("{}, {}", names.key(Control::ShiftUp), names.key(Control::ShiftDown))),
            ("Back on the track", names.keys(Control::Recover)),
            ("Pause", format!("Escape or {}", names.key(Control::Pause))),
        ]
    };
    for (control, place) in &lines {
        items.push(Item::fact(control, place));
    }
    items
}
