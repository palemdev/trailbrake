//! The root that stock Rust compiles. Rattle uses `lib.rt`, which does the same, but with the proved crate in place of
//! `clock.rs`.

mod all;
mod clock;
pub use all::*;
