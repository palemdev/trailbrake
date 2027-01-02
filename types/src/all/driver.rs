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
    pub aids: Aids,
    /// Whether the forward gears change by themselves. A shift by hand still counts.
    pub is_automatic: bool,
    /// Counts only with a gamepad.
    pub stick: StickFeel,
}

/// How the player wants the stick of a gamepad to steer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StickFeel {
    /// The share of its curve that is a straight line. The rest is flat around the centre.
    pub linear: f64,
    /// How quickly the car turns in, where 1 is usual.
    pub speed: f64,
}

impl StickFeel {
    pub const USUAL: StickFeel = StickFeel { linear: 0.35, speed: 1.0 };
}

/// Which of the car's aids the driver has switched on. They only ever take away from what the pedals ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aids {
    /// Keeps braked wheels from locking.
    pub has_abs: bool,
    /// Keeps driven wheels from spinning.
    pub has_traction_control: bool,
}

impl Aids {
    pub const NONE: Aids = Aids { has_abs: false, has_traction_control: false };
    pub const ALL: Aids = Aids { has_abs: true, has_traction_control: true };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Keys are all or nothing, so their filter has to build up steering and pedals over time.
    Keyboard,
    Gamepad,
    /// The mouse turns a wheel, so the steering is where the driver put it. The pedals are buttons or keys, which are
    /// all or nothing.
    Mouse,
    /// A steering wheel and pedals, which are a car's own. Everything is where the driver put it.
    Wheel,
}

impl RawInput {
    /// Hands off everything, without aids.
    pub const NONE: RawInput = RawInput {
        steering: 0.0,
        throttle: 0.0,
        brake: 0.0,
        shift_up: 0,
        shift_down: 0,
        source: Source::Keyboard,
        aids: Aids::NONE,
        is_automatic: false,
        stick: StickFeel::USUAL,
    };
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
    pub aids: Aids,
}

impl ControlInput {
    /// Hands off everything, without aids.
    pub const NONE: ControlInput =
        ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0, aids: Aids::NONE };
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
    /// The piece of the track to practise begins here, and with the next one it ends here.
    Practise,
    TogglePause,
    /// The devices are gone or the window lost its focus.
    Pause,
    NextCamera,
    /// In a headset: straight ahead is where the player looks now, and the seat is where the head is.
    Centre,
    ToggleAbs,
    ToggleTractionControl,
    /// Between shifting by hand and by itself.
    ToggleAutomatic,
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
