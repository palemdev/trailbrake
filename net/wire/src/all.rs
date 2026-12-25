//! What goes over the net between a game and a server, as bytes and back.
//!
//! Each packet stands alone, has at most `MOST_BYTES`, and is one of `ToServer` or `ToPlayer`. Any bytes are fine to
//! read: `read` gives `None` for what no writer writes, takes no memory by what a count in them says, and leaves no byte
//! unread. A tick, an epoch or a place that comes out of it can still be anything, so whoever uses it has to look.
//!
//! **The first bytes of `Hello` and `Proof` never change,** so that programs of different versions can tell each other
//! theirs. All else may change with each version, since only equal ones play together.
//!
//! Nothing here knows a socket or a clock.

mod board;
mod car;
mod content;
mod input;
mod packet;
mod text;
#[cfg(test)]
mod tests;

pub use board::{Board, Entry, Fate, Parts, Phase, Stage, Values};
pub use car::{car_bytes, car_of, CarBytes, CAR_BYTES};
pub use content::content_of;
pub use input::{hands_off, rounded, Block, BLOCK};
pub use packet::{Inputs, Kept, Margin, News, Other, Own, Play, Proof, Refusal, ToPlayer, ToServer, Wish, BLOCKS};
pub use text::clean_name;

/// Whether a number that is counted up is after another one, also where they begin again from 0.
pub fn is_newer(number: u32, than: u32) -> bool {
    number.wrapping_sub(than) as i32 > 0
}

/// Larger packets get lost on some connections.
pub const MOST_BYTES: usize = 1200;
/// Places on a server.
pub const MOST_PLAYERS: usize = 12;
/// Ticks between two packets to a player.
pub const PERIOD: u64 = 32;
/// Of a player's name, in characters.
pub const MOST_NAME: usize = 16;
/// Of a server's name and of a version, in bytes.
pub const MOST_TEXT: usize = 64;
