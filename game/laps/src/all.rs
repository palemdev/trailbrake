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
//! **An exercise** goes the same way: its attempts go against the best one, which is chosen as the driver gets the car. Only
//! that one is kept, and none is a file. See `piece.rs`.
//!
//! **Valid laps are files** in the player's folder, which `Laps::pass` reads and writes through the store. `lap_head` says
//! what is in one besides the path, and `table.rs` which laps are kept. `list.rs` is for the pages.

mod list;
mod piece;
mod playing;
mod race;
mod table;
#[cfg(test)]
mod tests;

pub use lap_head::{number_of_car, number_of_track, Car, Rules};
pub use list::{Film, Line, List, Opening, Timed};
pub use piece::Stretch;
pub use playing::Playing;
pub use race::{solidity, Laps, Now, Road, SectorEnd, Shown};
pub use table::Rival;
