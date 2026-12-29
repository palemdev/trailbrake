//! The parser of our data files, such as cars and tracks, and the writer of those that the game keeps, such as the
//! settings.
//!
//! A line is `name = value`, a `[section]`, a row of numbers, or blank. A comment goes from `#` to the end of its line.
//! A name stands in one section and only once there, and a section begins only once. Units are SI, and a comment tells
//! them. A value is one of these:
//!
//! ```text
//! [example]
//! mass = 880                   # A number.
//! gears = 3.30, 2.25, 1.68     # A list of numbers.
//! torque = 0 : 60, 576 : 215   # A table: pairs whose first numbers increase.
//! title = Old Harbour          # Words.
//! columns = x, y, width        # The names of the columns, and below it a row of numbers for each line.
//! 0.0, 0.0, 12
//! 10.0, 0.5, 12
//! ```
//!
//! The code that reads a file asks a `Reader` for each field once, by its name. What it never asks for is unknown, so a
//! typing mistake can't go unnoticed, and there is no second list of names to keep.
//!
//! `read` refuses a file for one mistake. `read_leniently` is for files of the player's own: it makes the best of any text,
//! tells every mistake, and gives what it doesn't know to a `Writer`, so that an older version of the game loses nothing.

mod digest;
mod parse;
mod patch;
mod reader;
mod section;
#[cfg(test)]
mod tests;
mod writer;

pub use digest::digest;
pub use patch::with_number;
pub use reader::{read, read_leniently, Lenient, Reader, Row, Unknown};
pub use section::without_section;
pub use writer::Writer;

/// What is wrong with a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextError {
    /// From 1, or 0 if it isn't about one line.
    pub line: usize,
    /// Without the line.
    pub message: String,
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: ", self.line)?;
        }
        write!(f, "{}", self.message)
    }
}
