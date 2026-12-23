//! What is set.

use super::table::{Setting, COUNT};
use input::Controls;

/// A value for each setting, always one that it can have.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Values {
    numbers: [f64; COUNT],
    controls: Controls,
}

impl Values {
    /// As the game comes.
    pub fn standard() -> Values {
        let mut numbers = [0.0; COUNT];
        for i in 0..COUNT {
            numbers[i] = Setting::ALL[i].row().default;
        }
        Values { numbers, controls: Controls::standard() }
    }

    pub fn number(&self, setting: Setting) -> f64 {
        self.numbers[setting.place()]
    }

    pub fn is_on(&self, setting: Setting) -> bool {
        self.number(setting) > 0.5
    }

    /// Which one of its list a choice is.
    pub fn choice(&self, setting: Setting) -> usize {
        self.number(setting) as usize
    }

    /// Of what is set in percent, with 1 for 100%.
    pub fn share(&self, setting: Setting) -> f64 {
        0.01 * self.number(setting)
    }

    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// What it can't have becomes the nearest value that it can.
    pub(super) fn set(&mut self, setting: Setting, number: f64) {
        self.numbers[setting.place()] = setting.row().fitted(number);
    }

    pub(super) fn set_controls(&mut self, controls: Controls) {
        self.controls = controls;
    }
}

/// The present values, and those that the file is to have.
///
/// The two differ where something else than the player has set a value for this run only, such as an option of the command
/// line or the window system.
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    present: Values,
    saved: Values,
    /// Counts what the player has changed.
    changes: u64,
}

impl Settings {
    pub fn new(values: Values) -> Settings {
        Settings { present: values, saved: values, changes: 0 }
    }

    pub fn present(&self) -> &Values {
        &self.present
    }

    /// For the file.
    pub fn saved(&self) -> &Values {
        &self.saved
    }

    pub(super) fn changes(&self) -> u64 {
        self.changes
    }

    /// The player wants this, now and the next time.
    pub fn choose(&mut self, setting: Setting, number: f64) {
        let before = self.saved;
        self.present.set(setting, number);
        self.saved.set(setting, number);
        self.count_change(&before);
    }

    /// The other way round, for a switch.
    pub fn toggle(&mut self, setting: Setting) {
        self.choose(setting, if self.present.is_on(setting) { 0.0 } else { 1.0 });
    }

    pub fn choose_controls(&mut self, controls: Controls) {
        let before = self.saved;
        self.present.set_controls(controls);
        self.saved.set_controls(controls);
        self.count_change(&before);
    }

    /// For this run only.
    pub fn suppose(&mut self, setting: Setting, number: f64) {
        self.present.set(setting, number);
    }

    /// The file said `before`, and says `now`. What the player hasn't changed since follows it.
    pub(super) fn adopt(&mut self, before: &Values, now: &Values) {
        for setting in Setting::ALL {
            let (old, new) = (before.number(setting), now.number(setting));
            if self.saved.number(setting) == old {
                self.saved.set(setting, new);
                if self.present.number(setting) == old {
                    self.present.set(setting, new);
                }
            }
        }
        if self.saved.controls() == before.controls() {
            self.saved.set_controls(*now.controls());
            self.present.set_controls(*now.controls());
        }
    }

    fn count_change(&mut self, before: &Values) {
        if self.saved != *before {
            self.changes = self.changes.wrapping_add(1);
        }
    }
}
