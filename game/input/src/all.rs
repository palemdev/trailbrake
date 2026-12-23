//! From device events to `RawInput`, and from that to the simulation's `ControlInput`. STUB: signatures are fixed.

use play::{Command, RawInput};
use s2_sim::ControlInput;
use tb_backend::{Event, PadId};

/// The state of the keyboard and the gamepads. It lives on the main thread.
pub struct Devices {
    raw: RawInput,
}

impl Devices {
    pub fn new() -> Devices {
        Devices { raw: RawInput::NONE }
    }

    /// Takes in one event, and adds what it asks for to `commands`.
    pub fn handle(&mut self, _event: &Event, _commands: &mut Vec<Command>) {}

    pub fn raw(&self) -> RawInput {
        self.raw
    }

    /// The gamepad that is used now, for rumble.
    pub fn pad(&self) -> Option<PadId> {
        None
    }
}

/// Turns `RawInput` into what the car gets, once per tick on the simulation's thread: speed-dependent
/// steering, limited rates, and pedals that build up for keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    steering: f64,
}

impl Filter {
    pub fn new() -> Filter {
        Filter { steering: 0.0 }
    }

    /// `speed` is the car's speed over the ground in m/s. The result is always in range and finite.
    pub fn step(&mut self, raw: &RawInput, _speed: f64, _dt: f64) -> ControlInput {
        ControlInput {
            steering: self.steering,
            throttle: 0.0,
            brake: 0.0,
            shift_up: raw.shift_up,
            shift_down: raw.shift_down,
        }
    }
}
