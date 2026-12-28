//! A racing driver, in two halves that share only plain data.
//!
//! Planning happens once for a car and a track: `Course` is the track's centreline, `Limits` is what the car can do,
//! and `Plan` is the line to drive with a speed at each place. Control happens in every tick: `Driver` sees what a
//! person could see and feel, which is a `Snapshot`, and answers with a `ControlInput`.
//!
//! What practice has found is kept in a file, as a `PractisedLine`. For a part of the lap, away from that line or behind
//! another car, `window` works out the speeds.
//!
//! Nothing here reads a clock or a file, and equal arguments give equal answers.

mod control;
mod course;
mod learn;
mod limits;
mod line;
mod plan;
mod practised;
mod profile;
mod window;
#[cfg(test)]
mod tests;

pub use control::{Driver, Hands, Launch, Mode};
pub use course::{Course, Station};
pub use learn::{axle_used, Feel};
pub use limits::{Gear, Limits, Row, Slope};
pub use line::{even_out, racing_line};
pub use plan::{Mark, Plan, Style};
pub use practised::{Origin, PractisedLine};
pub use profile::Spot;
pub use window::{braked_caps, window, Entry};
