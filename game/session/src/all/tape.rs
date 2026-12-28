//! The place where a recording goes.

use replay::CarFile;
use sim::State;
use tb_types::ControlInput;

/// Why the car is somewhere else than its last tick led to. All but the very first and `Spoilt` begin a new epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    /// A new drive begins, which is the first one or takes the place of the one before.
    Start,
    /// The driver asked to go back to the start.
    Reset,
    /// The simulation failed.
    Fault,
    /// The driver asked to be put back on the road.
    Recovery,
    /// The car's file was read again. A tape also hears it as an exercise brings its own car, and as that one goes.
    Reload,
    /// The lead-in of an exercise begins, once more or for the first time. There is no note of it, since what is driven in
    /// an exercise isn't part of the drive.
    Attempt,
    /// For tests: the state was spoilt so that the next step fails.
    Spoilt,
}

/// Hears all that a run follows from, in order and on the car's thread. Whoever begins with each jump's state and steps
/// with each tick's control gets the same run again, bit for bit.
///
/// The thread has 1 ms for a tick, so none of this may touch a file or wait for long. A tape that fills blocks hands
/// them to another thread itself, through a lock that is held only to move a block.
pub trait Tape {
    /// The next tick starts from `state`, with the car of `file`. The first call has `Jump::Start`, and a later one ends
    /// the recording and begins the next. `file` changes only with `Jump::Reload`, and it is `None` if a recording can't
    /// hold it.
    fn jump(&mut self, why: Jump, file: &Option<CarFile>, state: &State);

    /// A step got `control`, which is what the filter made of the driver's input, and led to `after`. If the step
    /// failed, `Jump::Fault` follows.
    fn tick(&mut self, control: &ControlInput, after: &State);

    /// The car waits from here on, so somebody may want to read what there is.
    fn rest(&mut self) {}
}

/// Records nothing.
impl Tape for () {
    fn jump(&mut self, _why: Jump, _file: &Option<CarFile>, _state: &State) {}

    fn tick(&mut self, _control: &ControlInput, _after: &State) {}
}
