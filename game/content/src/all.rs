//! What the game reads from files: cars, tracks and what belongs to them, on threads of their own.

pub mod angles;
pub mod bodywork;
pub mod cars;
pub mod files;
pub mod guide;
pub mod pictures;
pub mod places;
pub mod puddles;
pub mod qualifying;
pub mod racing;
pub mod starts;
pub mod tracks;
pub mod worn;

use std::io::Write;

/// `eprintln!` would panic if nobody reads the output any more.
pub fn complain(text: &str) {
    let _ = writeln!(std::io::stderr(), "trailbrake: {text}");
}
