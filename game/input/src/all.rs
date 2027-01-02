//! What lies between the driver's hands and the car: from device events to `RawInput`, from that to the simulation's
//! `ControlInput`, and from what the car does back to the gamepad's motors.
//!
//! `Devices` belongs to the main thread, and `Filter` and `Shifter` to the simulation's.

mod controls;
mod devices;
mod filter;
mod finder;
mod motion;
mod rig;
mod rumble;
mod shaking;
mod shifter;
#[cfg(test)]
mod tests;

pub use controls::{button_name, key_name, label, Binding, Control, Controls, Refusal};
pub use devices::{Devices, PadTuning};
pub use filter::Filter;
pub use finder::{Again, Ask, RigFinder};
pub use motion::Motion;
pub use rig::{AxisAt, Hands, Lost, PedalAxis, Rig, RigReader, RimAxis, MenuControl, WheelButton, WheelButtons};
pub use rumble::{rumble, Rumbler};
pub use shaking::{Rumble, Shake};
pub use shifter::{Shifter, Shifts};
