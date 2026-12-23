//! What changes in the input from tick to tick.
//!
//! The steering filter moves steering and pedals at rates that change slowly, so each number is expected to go on as
//! it did in the last tick, and only the difference to that is recorded. All of this is arithmetic on the bits of the
//! floats as whole numbers, which wraps, so nothing is rounded and any bits come back, those of a NaN too. Between
//! floats of about the same size, equal steps are nearly equal steps of the bits.

use tb_types::{Aids, ControlInput};

/// How an input differs from the expected one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Change {
    /// Of steering, throttle and brake: the difference of the bits, folded so that small ones to either side are
    /// small numbers.
    pub(super) numbers: [u64; 3],
    /// How many shifts were asked for since the last tick.
    pub(super) shift_up: u32,
    pub(super) shift_down: u32,
    /// The new setting, if it changed.
    pub(super) aids: Option<Aids>,
}

impl Change {
    pub(super) const NONE: Change = Change { numbers: [0; 3], shift_up: 0, shift_down: 0, aids: None };
}

/// The bits of one number, and by how much they went up in the last tick.
#[derive(Clone, Copy, Debug)]
struct Course {
    bits: u64,
    step: u64,
}

/// The last input and what is expected next. Recorder and player each keep one, and both begin with hands off and
/// without aids.
#[derive(Clone, Copy, Debug)]
pub(super) struct Inputs {
    courses: [Course; 3],
    shift_up: u32,
    shift_down: u32,
    aids: Aids,
}

impl Inputs {
    pub(super) fn new() -> Inputs {
        Inputs { courses: [Course { bits: 0, step: 0 }; 3], shift_up: 0, shift_down: 0, aids: Aids::NONE }
    }

    /// Takes in the next input, and says how it differs.
    pub(super) fn change_to(&mut self, input: &ControlInput) -> Change {
        // It names every field, so that a new one can't be forgotten.
        let ControlInput { steering, throttle, brake, shift_up, shift_down, aids } = *input;
        let new = [steering.to_bits(), throttle.to_bits(), brake.to_bits()];
        let mut change = Change {
            numbers: [0; 3],
            shift_up: shift_up.wrapping_sub(self.shift_up),
            shift_down: shift_down.wrapping_sub(self.shift_down),
            aids: if aids == self.aids { None } else { Some(aids) },
        };
        for i in 0..3 {
            let Course { bits, step } = self.courses[i];
            change.numbers[i] = folded(new[i].wrapping_sub(bits.wrapping_add(step)));
            self.courses[i] = Course { bits: new[i], step: new[i].wrapping_sub(bits) };
        }
        self.shift_up = shift_up;
        self.shift_down = shift_down;
        self.aids = aids;
        change
    }

    /// The next input, from how it differs.
    pub(super) fn changed_by(&mut self, change: &Change) -> ControlInput {
        for i in 0..3 {
            let Course { bits, step } = self.courses[i];
            let step = step.wrapping_add(unfolded(change.numbers[i]));
            self.courses[i] = Course { bits: bits.wrapping_add(step), step };
        }
        self.shift_up = self.shift_up.wrapping_add(change.shift_up);
        self.shift_down = self.shift_down.wrapping_add(change.shift_down);
        self.aids = change.aids.unwrap_or(self.aids);
        ControlInput {
            steering: f64::from_bits(self.courses[0].bits),
            throttle: f64::from_bits(self.courses[1].bits),
            brake: f64::from_bits(self.courses[2].bits),
            shift_up: self.shift_up,
            shift_down: self.shift_down,
            aids: self.aids,
        }
    }
}

/// 0, -1, 1, -2, 2 and so on become 0, 1, 2, 3, 4.
fn folded(difference: u64) -> u64 {
    if difference >> 63 == 0 { difference << 1 } else { !(difference << 1) }
}

fn unfolded(number: u64) -> u64 {
    if number & 1 == 0 { number >> 1 } else { !(number >> 1) }
}
