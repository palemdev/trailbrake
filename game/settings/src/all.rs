//! What the player can set: the values, the file that keeps them, and the page on the screen.
//!
//! `table.rs` lists all settings, and says how to add one. The game reads `Settings::present` in each frame and does what
//! has changed. A setting that the player changes takes effect at once, and is saved a second after the last change.

mod brief;
mod cars;
mod file;
mod hours;
mod keeper;
mod liveries;
mod names;
mod sheet;
mod table;
mod tracks;
#[cfg(test)]
mod tests;
mod values;
mod weathers;

pub use brief::{controls_in_brief, controls_in_exercise, presses};
pub use cars::{name_of_car, Car, CARS};
pub use keeper::{Keeper, Opened};
pub use liveries::LIVERIES;
pub use names::Names;
pub use sheet::{change, cockpit_items, headset_items, hour_item, leave_out_photo, weather_item, monitor_items, pad_items, race_items, screen_items, Sheet, COCKPIT, FIRST_DRIVE, GRAPHICS_TEST, HEADSET, MONITORS, PAD, SCREEN, WHEEL};
pub use table::Setting;
pub use tracks::{name_of_track, Track, TRACKS};
pub use values::{PlaceOfPart, Settings, Values, PLACES};
