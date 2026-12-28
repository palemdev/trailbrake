//! The rules of an exercise: one piece of the track, driven again and again from the same moving start.
//!
//! `Maker` watches a drive until the driver has chosen where the piece begins and ends, and `Drill` then says what each
//! attempt is and what comes next. Both are told each tick's snapshot, and know no car, no input and no picture.
//! `docs/PRACTICE.md` has the reasons.
//!
//! # An attempt
//!
//! | `Stage` | In a tick | Becomes |
//! |---|---|---|
//! | `LeadIn` | The car drives by itself | `Driving`, after as many ticks as the lead-in has |
//! | `Driving` | A reason to fail | `Over`, for `FAILED` ticks |
//! | `Driving` | The car gets to the end point | `Over`, for `DONE` ticks |
//! | `Over` | The driver keeps the car | `LeadIn`, once its ticks are over |
//!
//! If one tick has both a reason to fail and the end point, the attempt has failed. The making of the exercise ends in
//! `Over` too, with the first drive through as its outcome.
//!
//! # What the rules mean
//!
//! - **The end point** is a distance from the start along the track, counted on over the line. The attempt is done in the
//!   first tick in which the car is that far. Going back and forth doesn't bring it closer.
//! - **The first drive through** is timed by the same rule, so its time compares with those of the attempts.
//! - **Off the track** is the same as for laps. A place that jumps by more than `REACH` in a tick counts as that too, since
//!   the car is then nearer to another stretch of the track.
//! - **A time is in ticks,** from the last tick of the lead-in on.

mod drill;
mod maker;
mod run;
#[cfg(test)]
mod tests;

pub use drill::{Drill, End, Next, Outcome, Stage, DONE, FAILED, NO_FORCE_YET};
pub use maker::{Forgotten, Made, Maker, Press, Refusal, LEAD};
pub use run::{Braking, Keys, Mark, Reason};
