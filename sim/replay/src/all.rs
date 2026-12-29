//! Recordings of a drive, which play back bit for bit.
//!
//! A recording holds what the car was given, not what it did: the first state, the input of every tick, and the new
//! state after every reset, recovery and reload. It holds the whole car file too, also that of each reload, so it still
//! plays after somebody has edited the car. Of the track file it holds only the name and the hash. Whoever has the same
//! program and track file steps the car again and gets the same drive. A program in which the car drives differently,
//! by `sim::physics` of the weather, refuses it. The state's hash is in the recording once a second, so a drive that comes out
//! differently is noticed in the second in which it parts.
//!
//! **To record,** make a `Recorder`, give it every tick and every jump, and append the blocks that it hands over to a
//! file, in their order and on another thread. A block comes once a second. Nothing here opens a file, waits or takes
//! longer for a longer drive.
//!
//! **To play,** open a `Recording` and make a `Player`. Recordings are untrusted: any bytes are fine. One that stops
//! in the middle, because the program crashed, is good up to there.
//!
//! `format.rs` says what the bytes are, and `sim/fields` how a state becomes bytes. **After adding a field to the
//! state,** add its name to the list there. The crate doesn't compile before that.
//!
//! `parts` has what recordings of races, in `sim/race/tape`, share with these.
//!
//! Ticks are counted from the start of the recording. `State::tick` isn't that count, since a reset sets it to 0.
//! Pauses and ticks that the session dropped aren't recorded, since the car doesn't notice them.

mod files;
mod format;
mod inputs;
pub mod parts;
mod player;
mod recorder;
mod recording;
#[cfg(test)]
mod tests;

pub use files::{CarFile, FileHash, TrackFile};
pub use player::{Divergence, PlayError, Played, Player};
pub use recorder::Recorder;
pub use recording::{End, OpenError, Recording};

use tb_types::Weather;

/// What was driven, and by which program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The car at the start. A reload brings another one.
    pub car: CarFile,
    pub track: TrackFile,
    /// On a wet road, all cars of the recording have their rain tyres on.
    pub weather: Weather,
    /// The version of the program that recorded. Only the same program surely gives the same bits. At most 64 bytes
    /// are kept.
    pub program: String,
}

/// Why the car was put into another state between two ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Jump {
    /// The driver asked for it.
    Reset,
    /// After a fault.
    Recovery,
    /// The car file was read again. From here on the car is the one of this file.
    Reload(CarFile),
}
