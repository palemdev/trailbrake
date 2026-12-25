//! How a car's state becomes bytes, for recordings and for the connection to a server: the fields one after another, in
//! the order of the lists in `state.rs`.
//!
//! **A new field** of `State`, or of a struct inside it, goes into its list there by its name, and that is all. Until
//! then this crate doesn't compile: the compiler says that a pattern doesn't mention the field. A field of a new struct
//! needs a list of its own for that struct, and one of a new enum needs a `choices!`. Old recordings are then refused
//! as `OpenError::OtherFields`, since `describe` says something else, so there is no version to count up.
//!
//! This is ordinary code. What is proved is the codec below it: see `sim/codec`.

mod checksum;
mod state;

pub use checksum::{Checksum, Stop};
pub use state::{description, Field};
