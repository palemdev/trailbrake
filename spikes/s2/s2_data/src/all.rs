//! The car's data file. STUB: the types and signatures are fixed, the bodies are not written.
//!
//! A line is `name = value`, a `[section]`, blank, or a comment from `#`. A value is a number, or a
//! list of numbers separated by commas; a table is a list of `x : y` pairs. Units are SI.

use s2_sim::Car;

#[derive(Clone, Debug, PartialEq)]
pub struct DataError {
    /// From 1, or 0 if the error isn't about one line.
    pub line: usize,
    pub message: String,
}

/// Fails on a missing, unknown, repeated or malformed field, and if the car isn't valid. It takes
/// any text without panicking.
pub fn parse_car(_text: &str) -> Result<Car, DataError> {
    Err(DataError { line: 0, message: String::from("not written yet") })
}
