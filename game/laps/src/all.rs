//! The laps that were driven, and the one that the player drives against: its car as a ghost, the gap to it, and how each
//! sector went.
//!
//! Once a frame, first read the session, then give `Laps::hear` its notes, and then ask `Laps::follow` with that reading.
//! In this order, a lap that has ended in the reading is always known already.
//!
//! **What the player drives against is chosen as a lap begins, and stays until it ends.** So a lap has one ghost, and its
//! gap, its sectors and its end are all compared with the same times. The ghost is where its car was after the same time,
//! so whatever stops the lap's clock stops the ghost too.

mod race;
mod table;
#[cfg(test)]
mod tests;

pub use race::{solidity, Laps, SectorEnd, Shown};

/// The number of a car's file. Laps of cars with different numbers aren't compared.
pub fn number_of_car(text: &str) -> u64 {
    tb_text::digest(text, &[])
}
