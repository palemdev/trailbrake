//! Racing against drivers of the computer.
//!
//! `race` has the rules and wants an order for each car. Here is who gives them: a `Contest` asks its people for theirs,
//! and works out those of the opponents. So a race depends only on its `Start` and on what its people did, and that is
//! all that a recording needs.
//!
//! An opponent sees what a person could: where the others were 0.2 s ago, moved on by their speed. So far each follows
//! the practised line at its own share of the grip, and brakes for whoever is ahead of it. It doesn't pass anybody yet.
//!
//! Nothing here reads a clock or a file, and equal orders give equal races, which `Contest::hash` compares. If a change
//! makes opponents or rules behave differently, `ci.sh` says so and `races rules write` gives it another `RULES`. Older
//! recordings of races can't be played then.

mod circuit;
mod contest;
mod field_of;
mod pilot;
mod rules;
mod sights;
#[cfg(test)]
mod tests;

pub use circuit::Circuit;
pub use contest::{Contest, Seat, Start, Tyres};
pub use field_of::field_of;
pub use rules::RULES;

/// A car's outline in m. All opponents drive the same car, and a player's setup doesn't change it.
const LENGTH: f64 = 3.96;
const WIDTH: f64 = 1.74;
