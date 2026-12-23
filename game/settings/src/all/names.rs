//! What the keys and buttons of the controls are called now.

use input::{button_name, key_name, Control, Controls};
use tb_types::PadKind;

/// In place of a key or a button that isn't there.
const NONE: &str = "-";

/// It goes by the keyboard's layout and the gamepad, so it has to be made anew when one of them may have changed.
#[derive(Clone, PartialEq, Debug)]
pub struct Names {
    /// For each of `Control::ALL` its two keys and its button.
    cells: Vec<[String; 3]>,
    /// The button that always pauses.
    start: String,
}

impl Names {
    /// `on_layout` tells what the keyboard's layout calls a key, by SDL's number for its place.
    pub fn of(controls: &Controls, kind: PadKind, on_layout: impl Fn(u32) -> Option<String>) -> Names {
        let mut cells = Vec::new();
        for control in Control::ALL {
            let binding = controls.on(control);
            let mut names = [String::from(NONE), String::from(NONE), String::from(NONE)];
            for i in 0..2 {
                if let Some(key) = binding.keys[i] {
                    names[i] = key_name(key, on_layout(key).as_deref());
                }
            }
            if let Some(button) = binding.button {
                names[2] = button_name(button, kind);
            }
            cells.push(names);
        }
        Names { cells, start: button_name(START, kind) }
    }

    /// The first key.
    pub fn key(&self, control: Control) -> &str {
        let [first, second, _] = self.cells_of(control);
        if first == NONE { second } else { first }
    }

    /// Both keys, such as `W or Up arrow`.
    pub fn keys(&self, control: Control) -> String {
        let [first, second, _] = self.cells_of(control);
        if first == NONE || second == NONE {
            return String::from(self.key(control));
        }
        format!("{first} or {second}")
    }

    /// `-` if there is none.
    pub fn button(&self, control: Control) -> &str {
        &self.cells_of(control)[2]
    }

    /// The button that always pauses.
    pub fn start(&self) -> &str {
        &self.start
    }

    pub(super) fn cells_of(&self, control: Control) -> &[String; 3] {
        let mut place = 0;
        for i in 0..Control::ALL.len() {
            if Control::ALL[i] == control {
                place = i;
            }
        }
        &self.cells[place]
    }
}

const START: u32 = 6;
