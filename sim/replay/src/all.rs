//! Recordings of a drive, which play back bit for bit.
//!
//! A recording holds what the car was given, not what it did: the first state, the input of every tick, and the new
//! state after every reset, recovery and reload. Whoever has the same program, car file and track file steps the car
//! again and gets the same drive. The state's hash is in the recording once a second, so a drive that comes out
//! differently is noticed in the second in which it parts.
//!
//! **To record,** make a `Recorder`, give it every tick and every jump, and append the blocks that it hands over to a
//! file, in their order and on another thread. A block comes once a second. Nothing here opens a file, waits or takes
//! longer for a longer drive.
//!
//! **To play,** open a `Recording` and make a `Player`. Recordings are untrusted: any bytes are fine. One that stops
//! in the middle, because the program crashed, is good up to there.
//!
//! `format.rs` says what the bytes are, and `fields.rs` how a state becomes bytes. **After adding a field to the
//! state,** add its name to the list in `fields.rs`. The crate doesn't compile before that.
//!
//! Ticks are counted from the start of the recording. `State::tick` isn't that count, since a reset sets it to 0.
//! Pauses and ticks that the session dropped aren't recorded, since the car doesn't notice them.

mod fields;
mod format;
mod inputs;
mod player;
mod recorder;
mod recording;
#[cfg(test)]
mod tests;

pub use player::{Divergence, PlayError, Played, Player};
pub use recorder::Recorder;
pub use recording::{End, OpenError, Recording};

/// Says which file a car or a track came from, by its bytes. It tells files apart, and isn't safe against forgery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileHash(pub u64);

impl FileHash {
    /// For a road that comes from no file, such as a plane.
    pub const NO_FILE: FileHash = FileHash(0);

    pub fn of(bytes: &[u8]) -> FileHash {
        let mut hash = format::Checksum::new();
        hash.add(bytes);
        FileHash(hash.value())
    }
}

/// What was driven, and by which program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The car at the start. A reload names another one.
    pub car: FileHash,
    pub track: FileHash,
    /// The version of the program that recorded. Only the same program surely gives the same bits. At most 64 bytes
    /// are kept.
    pub program: String,
}

/// Why the car was put into another state between two ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    /// The driver asked for it.
    Reset,
    /// After a fault.
    Recovery,
    /// The car file was read again. From here on the car is the one of this file.
    Reload(FileHash),
}
