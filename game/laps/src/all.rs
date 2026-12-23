//! The laps that were driven, and the one that the player drives against: its car as a ghost, the gap to it, and how each
//! sector went.
//!
//! Once a frame, first read the session, then give `Laps::hear` its notes, and then ask `Laps::follow` with that reading.
//! In this order, a lap that has ended in the reading is always known already.
//!
//! **What the player drives against is chosen as a lap begins, and stays until it ends.** So a lap has one ghost, and its
//! gap, its sectors and its end are all compared with the same times. The ghost is where its car was after the same time,
//! so whatever stops the lap's clock stops the ghost too.

//!
//! **Valid laps are files** in the player's folder, which `Laps::pass` reads and writes through the store. `head.rs` says
//! what is in one besides the path, and `table.rs` which laps are kept. `list.rs` is for the pages.

mod head;
mod list;
mod playing;
mod race;
mod table;
#[cfg(test)]
mod tests;

pub use head::{Car, Rules};
pub use list::{Film, Line, List, Opening, Timed};
pub use playing::Playing;
pub use race::{solidity, Laps, Now, Road, SectorEnd, Shown};
pub use table::Rival;

/// The number of a car's file, before any setup. Laps of cars with different numbers aren't compared.
pub fn number_of_car(text: &str) -> u64 {
    // What a setup may change, and the setups that come with the car. They don't change the car without one.
    tb_text::digest(text, &[("setup", ""), ("steady", ""), ("lively", "")])
}

/// The number of a track's file, without what a lap doesn't notice.
pub fn number_of_track(text: &str) -> u64 {
    tb_text::digest(text, &[("track", "name"), ("track", "start"), ("stands", ""), ("trees", "")])
}
