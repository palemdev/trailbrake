//! A race of up to 16 cars, from the grid to the results.
//!
//! `Race` is what is fixed once it begins: the track, the cars, the laps and the grid. `Field` is all that changes, and
//! `Race::step` takes it one tick on. Each place among the cars has a number that stays the same, may be empty, and gets
//! an `Order` in each tick: what its driver does, and whether they want to be put back or to leave. Who gives the orders
//! is none of this crate's business. A person, a driver of `sim/racecraft` and a player on the net are the same to it.
//!
//! **The phases.** `Ready` lasts until the first tick. During the `Lights`, which are 3 to 5 s by the seed, all cars are
//! held on the brakes. In `Racing` the clock runs. It is `Over` once all who are awaited, the people, have finished or
//! are out, or 60 s after the first of them has finished. The rest then goes on for up to 60 s, until the race has
//! `Ended` and no more tick runs.
//!
//! **In a tick,** these come one after the other: wishes, who is see-through, the cars' step, faults, progress and
//! finishes, the judge and the points, putting back, phase, order. So a car that faults, or asks to be put back, can't finish in that tick.
//!
//! **Laps.** A lap counts once the car has gone through the starts of all sectors in order, also with its wheels off the
//! track or after being put back. Who misses one stays at that place in the order until they drive through it. The first
//! car to do all laps ends the race for the others too: each finishes when it next crosses the line.
//!
//! **Put back** is a car on the centreline, at rest and with its tyres as worn as they were, never ahead of where it was
//! last on the road. Until there is a free place it waits off the road, where nobody sees or touches it.
//!
//! **The rules** are off unless `Race::with_rules` or `with_reference` asks for them. Then the judge of `sim/stewards`
//! watches each tick, and whoever it calls see-through drives through the others from the next tick on. Without them there
//! is no judge, and the race is the same to the last bit as if there had never been one. `Race::with_penalties` adds
//! seconds for time gained off the road. They change nothing on the road, and count between cars that have finished.
//! Incident points are counted with the rules on. With penalties, too many bring the black flag: the car can't be touched any
//! more, nor finish, and is taken off the road after `BLACK_FLAG`.
//!
//! Nothing here reads a clock or a file, and equal orders give equal races. `Field::hash` covers all that the next tick
//! goes by.

mod back;
mod dice;
mod digest;
mod field;
mod order;
mod progress;
mod race;
mod rules;
#[cfg(test)]
mod tests;

pub use dice::Dice;
pub use digest::Digest;
pub use field::{Fate, Field, Finish, Phase, Runner};
pub use progress::Progress;
pub use race::{Entry, Race, Refusal};
pub use rules::{penalty_for, Counted, Judged, Level, BLACK_FLAG};
/// What the judge shows a driver, and how it judged.
pub use stewards::{Account, Against, Flag, Kind, Measure, Outing, Reference, Ruling};
/// Incident points, and what gave them.
pub use stewards::{limit_for, Charge, Points, What};

use tb_types::ControlInput;

/// More cars don't fit, neither on the grid nor among the places where one may be put back.
pub const MOST_CARS: usize = 16;
pub const MOST_LAPS: u32 = 100;
/// Between two cars on the grid, and from the line to the first one, in m.
pub const GRID_GAP: f64 = 8.0;

/// What a driver asks for besides driving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    None,
    /// Onto the road again. It counts only for a car that races.
    PutBack,
    /// Off the road for as long as the wish lasts, as for a player whose connection is gone. It keeps its laps and its
    /// progress, and is put back afterwards.
    Away,
    /// Out of the race, for good. A car that has finished keeps its place.
    Leave,
    /// Nobody steers it just now, as when a player's connection stalls. With the rules on, it is see-through meanwhile.
    /// Otherwise it is like `None`.
    Unsteered,
}

/// For one car and one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    /// The shifts go on being counted while the car is held or waits, so what is pressed then does nothing.
    pub input: ControlInput,
    pub wish: Wish,
}

impl Order {
    pub const NONE: Order = Order { input: ControlInput::NONE, wish: Wish::None };
}
