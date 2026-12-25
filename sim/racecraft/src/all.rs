//! Racing against drivers of the computer.
//!
//! `race` has the rules and wants an order for each car. Here is who gives them: a `Contest` asks its people for theirs,
//! and works out those of the opponents. So a race depends only on its `Start` and on what its people did, and that is
//! all that a recording needs.
//!
//! An opponent sees what a person could: where the others were 0.2 s ago, moved on by their speed. Ten times a second it
//! compares the ways through the next seconds, which are the practised line and five lanes, and takes the best one. In
//! every tick it brakes for whoever is in its way.
//!
//! Nothing here reads a clock or a file, and equal orders give equal races, which `Contest::hash` compares. If a change
//! makes opponents or rules behave differently, `ci.sh` says so and `races rules write` gives it another `RULES`. Older
//! recordings of races can't be played then.

mod circuit;
mod contest;
mod field_of;
mod future;
mod pilot;
mod rules;
mod sights;
#[cfg(test)]
mod tests;
mod ways;

pub use circuit::Circuit;
pub use contest::{Contest, Seat, Start, Tyres};
pub use field_of::field_of;
pub use rules::RULES;

/// A car's outline in m. All opponents drive the same car, and a player's setup doesn't change it.
const LENGTH: f64 = 3.96;
const WIDTH: f64 = 1.74;

/// How hard a follower counts on braking in m/s^2, and what it keeps from the car ahead, in m and in s.
const FOLLOW_BRAKES: f64 = 5.0;
const FOLLOW_GAP: f64 = 0.9;
const FOLLOW_TIME: f64 = 0.3;

/// The most speed behind a car with this speed, whose middle is `gap` m ahead.
fn follow(gap: f64, speed: f64, own: f64) -> f64 {
    let room = gap - LENGTH - FOLLOW_GAP - FOLLOW_TIME * own;
    if room > 0.0 { (speed * speed + 2.0 * FOLLOW_BRAKES * room).sqrt() } else { (speed + 1.5 * room).max(0.0) }
}
