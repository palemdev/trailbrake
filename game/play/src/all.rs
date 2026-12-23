//! What the parts of the game hand to one another. It is plain data, and depends on no window and no thread.
//!
//! `input` makes a `RawInput` on the main thread, `session` steps the car with it on its own thread and publishes
//! `Snapshot`s, and `view` and `hud` turn those into something to draw.

use s2_sim::{ControlInput, Feedback, State};

/// What the driver does with the devices, before the steering filter. All values are finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawInput {
    /// -1 to 1, positive to the left as everywhere, with the dead zone taken out.
    pub steering: f64,
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// Counts of the requests so far, which wrap.
    pub shift_up: u32,
    pub shift_down: u32,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Keys are all or nothing, so their filter has to build up steering and pedals over time.
    Keyboard,
    Gamepad,
}

impl RawInput {
    /// Hands off everything.
    pub const NONE: RawInput =
        RawInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0, source: Source::Keyboard };
}

/// What the driver asks for apart from driving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Quit,
    /// Back to the start, at rest.
    Reset,
    TogglePause,
    /// The devices are gone or the window lost its focus.
    Pause,
    NextCamera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    /// Three faults came within ten seconds. Only a reset goes on from here.
    Faulted,
}

/// The car at the end of one tick, with all that a picture of it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    pub state: State,
    /// Changes with every discontinuity: a reset or a recovery. Never blend across two epochs.
    pub epoch: u64,
    /// How far each wheel has turned in radians, from 0 to 2 pi, positive when rolling forward.
    pub wheel_angle: [f64; 4],
    /// After the steering filter.
    pub control: ControlInput,
    pub feedback: Feedback,
}
