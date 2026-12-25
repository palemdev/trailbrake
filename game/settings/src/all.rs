//! What the player can set: the values, the file that keeps them, and the page on the screen.
//!
//! `table.rs` lists all settings, and says how to add one. The game reads `Settings::present` in each frame and does what
//! has changed. A setting that the player changes takes effect at once, and is saved a second after the last change.

mod file;
mod keeper;
mod names;
mod sheet;
mod table;
#[cfg(test)]
mod tests;
mod values;

pub use keeper::{Keeper, Opened};
pub use names::Names;
pub use sheet::{change, race_items, Sheet, WHEEL};
pub use table::Setting;
pub use values::{Settings, Values};
