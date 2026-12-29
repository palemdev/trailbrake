//! The one list of the times of day that the player can choose.

/// A time of day.
struct Hour {
    /// Its name in the settings' file.
    file: &'static str,
    name: &'static str,
    /// From 0 to 24.
    hour: f64,
}

/// What the tracks were painted for.
const AFTERNOON: Hour = Hour { file: "afternoon", name: "Afternoon", hour: 15.0 };
const HOURS: [Hour; 6] = [
    Hour { file: "morning", name: "Morning", hour: 7.0 },
    Hour { file: "midday", name: "Midday", hour: 12.0 },
    AFTERNOON,
    Hour { file: "evening", name: "Evening", hour: 18.0 },
    Hour { file: "dusk", name: "Dusk", hour: 19.25 },
    Hour { file: "night", name: "Night", hour: 23.0 },
];

/// The place of `AFTERNOON`.
pub(super) const USUAL: f64 = 2.0;

/// The hour of the option with this number, or the usual one.
pub(super) fn hour_of(option: usize) -> f64 {
    HOURS.get(option).unwrap_or(&AFTERNOON).hour
}

/// For the row of `Setting::Hour`.
pub(super) const FILES: [&str; 6] = [HOURS[0].file, HOURS[1].file, HOURS[2].file, HOURS[3].file, HOURS[4].file, HOURS[5].file];
pub(super) const NAMES: [&str; 6] = [HOURS[0].name, HOURS[1].name, HOURS[2].name, HOURS[3].name, HOURS[4].name, HOURS[5].name];
