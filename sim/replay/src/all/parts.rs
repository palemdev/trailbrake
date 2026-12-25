//! How inputs, texts and checksums are written, for other recordings than those of a single drive.

pub use super::format::{read_car, read_change, read_text, write_car, write_change, write_name, MOST_NAME};
pub use fields::{Checksum, Stop};

pub use super::inputs::{Change, Inputs};
