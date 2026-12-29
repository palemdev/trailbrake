//! Where a car was: the path of a drive or a lap, for ghosts and for watching it again.
//!
//! A path holds what the car did, not what it was given, so it survives every change of the physics. `replay` has the
//! opposite, for reports and tests. It is a row of samples, about 50 a second, each with all that the picture, the
//! display and the sound see of a car. Between two samples, `View::at` blends.
//!
//! **To record,** give every tick and every jump to a `Sampler`, and what it keeps to a `Recorder`.
//!
//! **To read,** open bytes with `file::read`, which takes any bytes, make a `View` of the path, and ask it for any
//! moment. It remembers the block that it looked at last.
//!
//! **After adding a field to `Snapshot`,** add it in `channels.rs` and `blend.rs`. The crate doesn't compile before
//! that. Files list their channels by name, so older ones still open, and give the new field its value in
//! `Sample::NOTHING`. Never give a name another meaning.
//!
//! Times are ticks since the start of the drive, which no reset sets back. `Snapshot::tick` isn't that count.

mod blend;
mod block;
mod channels;
pub mod file;
mod path;
mod sampler;
#[cfg(test)]
mod tests;

use math::{IDENTITY, ZERO};
use tb_types::{AidsReport, Body, ControlInput, Lap, Ribs, Snapshot, SurfaceKind, Wheel};

pub use path::{Path, Recorder, View};
pub use sampler::{Sampler, EVERY};

/// The car at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// In ticks since the start of the drive.
    pub time: u64,
    /// What a path gives back has epochs of its own: 0 at its beginning, and one more after each jump.
    pub snapshot: Snapshot,
    pub lap: Lap,
    /// Whether the gears changed by themselves.
    pub is_automatic: bool,
}

const WHEEL: Wheel = Wheel {
    centre: ZERO,
    steer: 0.0,
    lean: 0.0,
    angle: 0.0,
    spin: 0.0,
    load: 0.0,
    slip_ratio: 0.0,
    slip_tangent: 0.0,
    grip_used: 0.0,
    tread_temperature: 0.0,
    wear: 0.0,
    condition: 1.0,
    surface: SurfaceKind::Asphalt,
    ribs: Ribs::NONE,
    bumps: 0.0,
};

impl Sample {
    /// What a field is if a file doesn't have its channel.
    pub const NOTHING: Sample = Sample {
        time: 0,
        snapshot: Snapshot {
            tick: 0,
            epoch: 0,
            fault: None,
            body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
            acceleration: ZERO,
            wheels: [WHEEL; 4],
            engine_speed: 0.0,
            engine_torque: 0.0,
            is_stalled: false,
            gear: 0,
            next_gear: 0,
            control: ControlInput::NONE,
            aids: AidsReport::NONE,
            rack_force: 0.0,
            place: None,
            last_blow: None,
            wall_speed: 0.0,
        },
        lap: Lap::None,
        is_automatic: false,
    };
}
