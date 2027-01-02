//! What the parts of the game hand to one another. It is plain data, and it depends on no window, no thread and no
//! part of the physics.
//!
//! `input` makes a `RawInput` out of `Event`s and a `ControlInput` out of that. `sim` steps a car with it on a `Road`,
//! and makes the `Snapshot`s and the `CarInfo` that everything outside the physics goes by. `view` and `hud` turn those
//! into a `Scene`, which `tb_backend` draws.
//!
//! Axes, signs, units and names are those of docs/CONVENTIONS.md: x forward, y left, z up, SI units and radians. Arrays
//! of four are wheels, in the order front left, front right, rear left, rear right.

mod car;
mod device;
mod driver;
mod laps;
mod picture;
mod road;
#[cfg(test)]
mod tests;
mod units;
mod weather;

pub use car::{AidsReport, AxleInfo, Blow, Body, CarInfo, Fault, GripLeft, Ribs, Snapshot, Wheel};
pub use device::{AllWheelAxes, Event, PadId, PadKind, WheelAxes, WheelId, WHEEL_BUTTONS_END, WHEEL_HATS};
pub use driver::{Aids, Command, ControlInput, Phase, RawInput, Source, StickFeel};
pub use laps::{Lap, LapTime, LapTimes, TrackInfo};
pub use picture::{
    Camera, Draw, EyeView, Finish, Graphics, HeadEye, Headset, Images, Light, LineVertex, Material, Mesh, Mirror, Quad, Quality, Scene, Side, Shape, Texture,
    Vertex,
    WHITE,
};
pub use road::{Barrier, Ground, Plane, Road, Segment, Surface, SurfaceKind, TrackPoint, Under};
pub use units::{DT, GRAVITY, KMH_PER_M_S, RPM_PER_RAD_S};
pub use weather::Weather;
