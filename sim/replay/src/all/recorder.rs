//! Writes a recording as the car drives.

use sim::State;
use tb_types::ControlInput;

use fields::Checksum;

use super::format::{self, TICKS_PER_CHECK};
use super::inputs::{Change, Inputs};
use super::{Header, Jump};

/// A block is handed over at each check, or earlier once it has this many bytes.
const FULL: usize = 32 * 1024;
/// What a block has room for. A car file that doesn't fit makes the block grow, which only costs time.
const ROOM: usize = FULL + 2 * 1024;

/// Takes every tick and gives blocks of bytes, which make up the file in the order in which they came.
///
/// A call does a bounded amount of work, however long the recording is. It never waits, opens no file, and allocates
/// only when it hands over a block while it has no used one: see `reuse`. If the program crashes, what was handed over
/// is a good recording, and at most a second is missing.
#[derive(Clone, Debug)]
pub struct Recorder {
    block: Vec<u8>,
    /// A used block, to write into next.
    spare: Option<Vec<u8>>,
    /// Of all bytes up to the last check.
    checksum: Checksum,
    /// Where in `block` the bytes begin that the checksum doesn't have yet.
    unsummed: usize,
    inputs: Inputs,
    /// The state after the last tick or jump.
    latest: State,
    /// The last ticks, whose input was as expected. They aren't written yet.
    same: u32,
    since_check: u32,
    ticks: u64,
}

impl Recorder {
    /// `first` is the state before the first tick.
    pub fn new(header: &Header, first: &State) -> Recorder {
        let mut block = Vec::with_capacity(ROOM);
        let checksum = format::write_header(&mut block, header, first);
        let unsummed = block.len();
        Recorder {
            block,
            spare: None,
            checksum,
            unsummed,
            inputs: Inputs::new(),
            latest: *first,
            same: 0,
            since_check: 0,
            ticks: 0,
        }
    }

    /// After each `sim::step`, also after one that ended in a fault: the input that the car got, and the state that
    /// came out. If it gives a block, that is the next part of the file.
    pub fn tick(&mut self, input: &ControlInput, after: &State) -> Option<Vec<u8>> {
        let change = self.inputs.change_to(input);
        self.latest = *after;
        self.ticks = self.ticks.wrapping_add(1);
        self.since_check += 1;
        if change == Change::NONE {
            self.same += 1;
        } else {
            self.write_same();
            format::write_tick(&mut self.block, &change);
        }
        if self.since_check == TICKS_PER_CHECK {
            self.write_check(false);
            self.since_check = 0;
            return Some(self.hand_over());
        }
        self.hand_over_if_full()
    }

    /// Whenever the car is put into another state between two ticks. `state` is the new one. A reload copies the car
    /// file's text.
    pub fn jump(&mut self, why: Jump, state: &State) -> Option<Vec<u8>> {
        self.write_same();
        format::write_jump(&mut self.block, sim::hash(&self.latest), &why, state);
        self.latest = *state;
        self.hand_over_if_full()
    }

    /// What there is so far, to be written before a longer pause. It may be empty.
    pub fn flush(&mut self) -> Vec<u8> {
        self.write_same();
        self.hand_over()
    }

    /// The last block. A recording without it is good too, but counts as cut off.
    pub fn finish(mut self) -> Vec<u8> {
        self.write_same();
        self.write_check(true);
        self.block
    }

    /// Takes a block back once it has been written, so that the next one needs no new memory.
    pub fn reuse(&mut self, mut block: Vec<u8>) {
        block.clear();
        self.spare = Some(block);
    }

    /// How many ticks were recorded.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    fn write_same(&mut self) {
        if self.same > 0 {
            format::write_same(&mut self.block, self.same);
            self.same = 0;
        }
    }

    fn write_check(&mut self, is_end: bool) {
        self.write_same();
        self.sum();
        format::write_check(&mut self.block, is_end, sim::hash(&self.latest), &mut self.checksum);
        self.unsummed = self.block.len();
    }

    /// Brings the checksum up to the end of the block.
    fn sum(&mut self) {
        self.checksum.add(&self.block[self.unsummed..]);
        self.unsummed = self.block.len();
    }

    fn hand_over_if_full(&mut self) -> Option<Vec<u8>> {
        if self.block.len() < FULL {
            return None;
        }
        self.write_same();
        Some(self.hand_over())
    }

    fn hand_over(&mut self) -> Vec<u8> {
        self.sum();
        self.unsummed = 0;
        let next = self.spare.take().unwrap_or_else(|| Vec::with_capacity(ROOM));
        std::mem::replace(&mut self.block, next)
    }
}
