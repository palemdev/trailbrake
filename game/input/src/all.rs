//! From device events to `RawInput`, and from that to the simulation's `ControlInput`.
//!
//! `Devices` belongs to the main thread, and `Filter` to the simulation's.

use play::{Command, RawInput};
use tb_backend::{Event, PadId};

mod hands;
#[cfg(test)]
mod tests;

pub use feel::{rumble, Filter};

use hands::{Axis, Button, Change, Hands};

/// The state of the keyboard and the gamepads. It lives on the main thread.
pub struct Devices {
    hands: Hands<PadId>,
}

impl Devices {
    pub fn new() -> Devices {
        Devices { hands: Hands::new() }
    }

    /// Takes in one event, and adds what it asks for to `commands`.
    pub fn handle(&mut self, event: &Event, commands: &mut Vec<Command>) {
        if let Some(change) = change_of(event) {
            self.hands.handle(change, commands);
        }
    }

    pub fn raw(&self) -> RawInput {
        self.hands.raw()
    }

    /// The gamepad that is used now, for rumble.
    pub fn pad(&self) -> Option<PadId> {
        self.hands.pad()
    }
}

/// `None` for an event that has nothing to do with driving.
fn change_of(event: &Event) -> Option<Change<PadId>> {
    Some(match *event {
        Event::Quit => Change::Quit,
        Event::Focus(false) => Change::FocusLost,
        Event::Key { scancode, down } => Change::Key { scancode, down },
        Event::PadAdded(pad) => Change::Added(pad),
        Event::PadRemoved(pad) => Change::Removed(pad),
        Event::PadButton { pad, button, down } => Change::Button { pad, button: button_of(button)?, down },
        Event::PadAxis { pad, axis, value } => Change::Axis { pad, axis: axis_of(axis)?, value: value as f64 },
        _ => return None,
    })
}

/// By SDL's numbers, which go by the place of a button and not by what is printed on it.
fn button_of(button: u32) -> Option<Button> {
    Some(match button {
        3 => Button::North,
        4 => Button::Back,
        6 => Button::Start,
        9 => Button::LeftShoulder,
        10 => Button::RightShoulder,
        _ => return None,
    })
}

/// By SDL's numbers.
fn axis_of(axis: u32) -> Option<Axis> {
    Some(match axis {
        0 => Axis::StickRight,
        4 => Axis::LeftTrigger,
        5 => Axis::RightTrigger,
        _ => return None,
    })
}
