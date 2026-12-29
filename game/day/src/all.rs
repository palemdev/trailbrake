//! The time of day: where the sun stands, and what light it and the sky give.
//!
//! It is always the same day, in the August of a made-up place at 48 degrees north. The sun rises at about 5:00 and sets at
//! about 19:00. Nothing here is for the physics, which knows no hour.

mod light;
mod sun;
#[cfg(test)]
mod tests;

pub use light::{at, Day};
pub use sun::{sun_at, AFTERNOON};
