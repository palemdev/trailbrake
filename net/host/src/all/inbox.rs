//! The inputs of one player, until their turn comes.

use tb_types::ControlInput;
use wire::{hands_off, Inputs, Margin, BLOCK};

/// Ticks for which a car keeps the last input that is known of it.
const KEEPS: u64 = 250;
/// Inputs for later ticks than so many aren't kept. A game is never that far ahead, but for a while after a stall.
const ROOM: usize = 2048;

pub(super) struct Inbox {
    /// By tick, each with the tick that it is for.
    inputs: Vec<Option<(u64, ControlInput)>>,
    /// What the car was last driven with.
    last: ControlInput,
    /// When it last was the one that had come for that tick. `None` if none has come for this epoch yet.
    last_tick: Option<u64>,
    /// Of the block with the least since it was last asked for.
    margin: Option<Margin>,
}

/// What `take` found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Taken {
    pub(super) input: ControlInput,
    /// Its input hasn't come, so the car goes on with the last one. The game believes something else.
    pub(super) is_late: bool,
}

impl Inbox {
    pub(super) fn new() -> Inbox {
        Inbox { inputs: vec![None; ROOM], last: ControlInput::NONE, last_tick: None, margin: None }
    }

    /// For a new epoch, which goes on from here until the first input comes.
    pub(super) fn restart(&mut self, from: &ControlInput) {
        self.inputs.fill(None);
        self.last = hands_off(from);
        self.last_tick = None;
    }

    pub(super) fn last(&self) -> &ControlInput {
        &self.last
    }

    pub(super) fn take_margin(&mut self) -> Option<Margin> {
        self.margin.take()
    }

    /// How early they came. `now` is the tick that comes next. It counts for inputs of an old epoch too.
    pub(super) fn measure(&mut self, inputs: &Inputs, now: u64) {
        let ticks = (inputs.first as i64 - now as i64).clamp(-1_000_000, 1_000_000) as i32;
        if self.margin.is_none_or(|least| ticks < least.ticks) {
            self.margin = Some(Margin { first: inputs.first, ticks });
        }
    }

    pub(super) fn add(&mut self, inputs: &Inputs, now: u64) {
        for (age, block) in inputs.blocks.iter().flatten().enumerate() {
            let begin = inputs.first - (age * BLOCK) as u64;
            for (tick, input) in (begin..).zip(block) {
                if tick >= now && tick < now + ROOM as u64 {
                    self.inputs[tick as usize % ROOM] = Some((tick, *input));
                }
            }
        }
    }

    /// For the tick that comes next.
    pub(super) fn take(&mut self, tick: u64) -> Taken {
        if let Some((of, input)) = self.inputs[tick as usize % ROOM] {
            if of == tick {
                (self.last, self.last_tick) = (input, Some(tick));
                return Taken { input, is_late: false };
            }
        }
        let Some(last_tick) = self.last_tick else { return Taken { input: self.last, is_late: false } };
        if tick - last_tick > KEEPS {
            self.last = hands_off(&self.last);
        }
        Taken { input: self.last, is_late: true }
    }
}
