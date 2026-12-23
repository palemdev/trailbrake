//! What the driver does.

/// What the driver does with the devices, before the steering filter. All values are finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawInput {
    /// -1 to 1, positive to the left, with the dead zone taken out.
    pub steering: f64,
    /// 0 to 1.
    pub throttle: f64,
    /// 0 to 1.
    pub brake: f64,
    /// How often a shift was asked for so far. The counts wrap, and what counts is the difference to the last one.
    pub shift_up: u32,
    pub shift_down: u32,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Keys are all or nothing, so their filter has to build up steering and pedals over time.
    Keyboard,
    Gamepad,
    /// The mouse turns a wheel, so the steering is where the driver put it. The pedals are buttons or keys, which are
    /// all or nothing.
    Mouse,
}

impl RawInput {
    /// Hands off everything.
    pub const NONE: RawInput =
        RawInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0, source: Source::Keyboard };
}

/// What the car gets for one tick, after the steering filter. The simulation clamps each value to its range, and takes
/// one that isn't finite as 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlInput {
    /// -1 to 1, positive to the left. It is the share of the car's steering lock.
    pub steering: f64,
    /// 0 to 1.
    pub throttle: f64,
    /// 0 to 1.
    pub brake: f64,
    /// Counts, as in `RawInput`. They are not levels, so that a tick neither drops nor repeats a shift.
    pub shift_up: u32,
    pub shift_down: u32,
}

impl ControlInput {
    /// Hands off everything.
    pub const NONE: ControlInput =
        ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 };
}

/// What the driver asks for apart from driving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Quit,
    /// Quit too, but only if the car doesn't drive.
    Leave,
    /// Between a window and one that covers the monitor.
    ToggleFullscreen,
    /// Back to the start, at rest.
    Reset,
    /// To where the car was last on the track, at rest.
    Recover,
    TogglePause,
    /// The devices are gone or the window lost its focus.
    Pause,
    NextCamera,
    /// Read the car's file again and go on with it.
    ReloadCar,
}

/// What the session does with the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    /// Three faults came within ten seconds. Only a reset goes on from here.
    Faulted,
}
