//! What a car did, as numbers and as pictures.
//!
//! A `Recorder` keeps a `Sample` of a car's `Snapshot` every few ticks, in a memory that doesn't grow. `csv` writes
//! samples as a table, and the plots draw them as SVG: channels by distance or time, two laps over each other, the track
//! coloured by speed, the accelerations against each other, and what each wheel does. Everything here only makes text,
//! and the caller writes the files.

mod canvas;
mod csv;
mod diagram;
mod laps;
mod map;
mod record;
mod sample;
mod strips;
#[cfg(test)]
mod tests;
mod wheels;

pub use csv::{csv_head, csv_row};
pub use diagram::acceleration_diagram;
pub use laps::{time_difference, value_at};
pub use map::{track_map, Place};
pub use record::Recorder;
pub use sample::{Channel, Sample, CHANNELS};
pub use strips::{comparison, overview, strips, Corner, Strip, Trace};
pub use wheels::wheel_plot;
