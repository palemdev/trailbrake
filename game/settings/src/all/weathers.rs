//! The weathers that the player can choose, in the order of `Weather::ALL`.

use tb_types::Weather;

pub(super) const FILES: [&str; 3] = ["dry", "damp", "rain"];
pub(super) const NAMES: [&str; 3] = ["Dry", "Damp", "Rain"];

/// That of the option with this number, or the usual one.
pub(super) fn weather_of(option: usize) -> Weather {
    Weather::ALL.get(option).copied().unwrap_or(Weather::Dry)
}
