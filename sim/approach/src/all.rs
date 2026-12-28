//! Gets a car to a wished place at a wished speed, driven by the computer's driver, without a picture.
//!
//! An exercise begins in a moving car, whose state nobody can make up. So the driver goes for a lap, and from some seconds
//! before the place on it drives a changed plan: over to the wished side, and as fast as is wished. What it misses by goes
//! into the next try, and a try takes some hundredths of a second. The result is a state and the inputs from there on, which
//! lead to the same place again, to the last bit.
//!
//! `docs/PRACTICE-AGENT.md` has the reasons, and `simlab/wishes` measures how often it works.
//!
//! Nothing here reads a clock or a file, and equal arguments give equal answers.

mod changed;
mod search;
#[cfg(test)]
mod tests;

pub use search::{approach, approach_in_any_gear, usual_at};

use sim::State;
use tb_types::{Aids, ControlInput};
use tyre::Tread;

/// Where the car should be, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// Along the track in m, from the start line.
    pub place: f64,
    /// From the centreline in m, positive to the left.
    pub offset: f64,
    /// In m/s.
    pub speed: f64,
    /// From 1 on, or as the driver likes it.
    pub gear: Option<i32>,
    /// How far the driver goes on after it, in m along the track.
    pub length: f64,
    /// Of the tyres, as the changed way there begins.
    pub treads: [Tread; 4],
    pub aids: Aids,
}

/// How the car was at the place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reached {
    pub offset: f64,
    pub speed: f64,
    pub gear: i32,
}

/// The way there and on to the end.
#[derive(Clone, Debug)]
pub struct Way {
    pub state: State,
    /// One for each tick from that state on.
    pub inputs: Vec<ControlInput>,
    /// After so many ticks the car is at the place.
    pub start: usize,
    pub reached: Reached,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoWay {
    /// The car would be off the road there.
    NoRoom,
    /// The best that the driver came to.
    Missed(Reached),
    /// It didn't get there at all, or not on to the end.
    Lost,
    /// It needs more than 90 s from the place to the end, and no exercise is longer.
    TooLong,
    /// Nobody wants it any more.
    GivenUp,
}

/// So near counts as there, in m and in m/s.
pub const NEAR: f64 = 0.5;
