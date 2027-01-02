//! What is set.

use super::{hours, weathers};
use super::table::{Setting, COUNT};
use input::{Controls, PadTuning};
use tb_types::{Graphics, Quality, StickFeel, Weather};

/// The choices of `Setting::Scale` after the first one, in percent.
const LEAST_SCALE: u32 = 50;
const SCALE_STEP: u32 = 10;

/// A part of the display that the player can move.
pub const PLACES: usize = 8;

/// Where they have put it: how far across and down in the free room, and how large, all in percent. `None` is its usual
/// place.
pub type PlaceOfPart = Option<[f64; 3]>;

/// What each of the three can be.
pub(super) const LIMITS: [(f64, f64); 3] = [(0.0, 100.0), (0.0, 100.0), (60.0, 150.0)];

/// A value for each setting, always one that it can have.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Values {
    numbers: [f64; COUNT],
    controls: Controls,
    /// In the window, and for whoever wears a headset.
    places: [[PlaceOfPart; PLACES]; 2],
}

impl Values {
    /// As the game comes.
    pub fn standard() -> Values {
        let mut numbers = [0.0; COUNT];
        for i in 0..COUNT {
            numbers[i] = Setting::ALL[i].row().default;
        }
        Values { numbers, controls: Controls::standard(), places: [[None; PLACES]; 2] }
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

    /// Divided and not multiplied, so that the standard is `PadTuning::USUAL` to the last bit.
    pub fn pad_tuning(&self) -> PadTuning {
        let share = |setting: Setting| self.number(setting) / 100.0;
        PadTuning {
            stick_from: share(Setting::StickDead),
            trigger_from: share(Setting::TriggerDead),
            soft_brake: share(Setting::PadBrake),
            stick: StickFeel { linear: share(Setting::StickCentre), speed: share(Setting::StickSpeed) },
        }
    }

    pub fn has_three_monitors(&self) -> bool {
        self.choice(Setting::Monitors) == 1
    }

    /// Where the player sits in the cockpit, on a monitor: how far forward and up from the car's driver in m, and the field of
    /// view in degrees.
    pub fn cockpit(&self) -> (f64, f64, f64) {
        let metres = |setting| 0.01 * self.number(setting);
        (metres(Setting::CockpitForward), metres(Setting::CockpitHeight), self.number(Setting::CockpitField))
    }

    /// The time of day, from 0 to 24.
    pub fn hour(&self) -> f64 {
        hours::hour_of(self.choice(Setting::Hour))
    }

    /// Whether to show the air as lines, and as stripes. Never on a server, so that nobody has an advantage from it there.
    pub fn air(&self, is_online: bool) -> (bool, bool) {
        (self.is_on(Setting::Air) && !is_online, self.is_on(Setting::AirStripes) && !is_online)
    }

    pub fn weather(&self) -> Weather {
        weathers::weather_of(self.choice(Setting::Weather))
    }

    pub fn graphics(&self) -> Graphics {
        let quality = match self.choice(Setting::Quality) {
            0 => None,
            number => Quality::ALL.get(number - 1).copied(),
        };
        let scale = match self.choice(Setting::Scale) {
            0 => None,
            number => Some(LEAST_SCALE + SCALE_STEP * (number as u32 - 1)),
        };
        Graphics { quality, scale }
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

    /// Of all parts of the display, in the order of `hud::Part::ALL`.
    pub fn places(&self, is_in_vr: bool) -> &[PlaceOfPart; PLACES] {
        &self.places[if is_in_vr { 1 } else { 0 }]
    }

    /// To a tenth of a percent. A part that isn't there, and a place with something that is no number, change nothing.
    pub(super) fn set_place(&mut self, is_in_vr: bool, part: usize, place: PlaceOfPart) {
        let Some(own) = self.places[if is_in_vr { 1 } else { 0 }].get_mut(part) else { return };
        let Some(mut place) = place else {
            *own = None;
            return;
        };
        for i in 0..place.len() {
            let (least, most) = LIMITS[i];
            if !place[i].is_finite() {
                return;
            }
            place[i] = (10.0 * place[i].clamp(least, most)).round() / 10.0;
        }
        *own = Some(place);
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

    /// The player puts a part of the display there, or back to its usual place with `None`.
    pub fn choose_place(&mut self, is_in_vr: bool, part: usize, place: PlaceOfPart) {
        let before = self.saved;
        self.present.set_place(is_in_vr, part, place);
        self.saved.set_place(is_in_vr, part, place);
        self.count_change(&before);
    }

    /// For this run only.
    pub fn suppose(&mut self, setting: Setting, number: f64) {
        self.present.set(setting, number);
    }

    /// The same for what isn't left to the game. A scale that isn't in the list becomes the next lower one.
    pub fn suppose_graphics(&mut self, graphics: Graphics) {
        if let Some(quality) = graphics.quality {
            self.suppose(Setting::Quality, quality as u32 as f64);
        }
        if let Some(scale) = graphics.scale {
            let above = scale.max(LEAST_SCALE) - LEAST_SCALE;
            self.suppose(Setting::Scale, (1 + above / SCALE_STEP) as f64);
        }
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
        for is_in_vr in [false, true] {
            for part in 0..PLACES {
                if self.saved.places(is_in_vr)[part] == before.places(is_in_vr)[part] {
                    let place = now.places(is_in_vr)[part];
                    self.saved.set_place(is_in_vr, part, place);
                    self.present.set_place(is_in_vr, part, place);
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
