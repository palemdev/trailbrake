//! Writes a recording as a race is driven.

use race::{Order, Wish, MOST_CARS};
use racecraft::Contest;
use replay::parts::{Change, Checksum, Inputs};

use super::format::{self, TICKS_PER_CHECK};
use super::Header;

/// A block is handed over at each check, or earlier once it has this many bytes.
const FULL: usize = 32 * 1024;
/// What a block has room for.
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
    /// One for each person.
    inputs: Vec<Inputs>,
    /// The last ticks, whose inputs were as expected. They aren't written yet.
    same: u32,
    since_check: u32,
    ticks: u64,
}

impl Recorder {
    /// Before the first tick of a race that began with `Header::start`.
    pub fn new(header: &Header) -> Recorder {
        let mut block = Vec::with_capacity(ROOM);
        let checksum = format::write_header(&mut block, header);
        let unsummed = block.len();
        let people = header.people().min(MOST_CARS);
        Recorder {
            block,
            spare: None,
            checksum,
            unsummed,
            inputs: vec![Inputs::new(); people],
            same: 0,
            since_check: 0,
            ticks: 0,
        }
    }

    /// After each `Contest::step`: what it was given, and the race as it is now. If it gives a block, that is the next
    /// part of the file.
    pub fn tick(&mut self, people: &[Order], contest: &Contest) -> Option<Vec<u8>> {
        self.ticks = self.ticks.wrapping_add(1);
        self.since_check += 1;
        let mut changes = [Change::NONE; MOST_CARS];
        let order = |person: usize| people.get(person).copied().unwrap_or(Order::NONE);
        for (person, inputs) in self.inputs.iter_mut().enumerate() {
            changes[person] = inputs.change_to(&order(person).input);
        }
        let count = self.inputs.len();
        for person in 0..count {
            let wish = order(person).wish;
            if wish != Wish::None {
                self.write_same();
                format::write_wish(&mut self.block, person, wish);
            }
        }
        if changes[..count].iter().all(|change| *change == Change::NONE) {
            self.same += 1;
        } else {
            self.write_same();
            format::write_tick(&mut self.block, &changes[..count]);
        }
        if self.since_check == TICKS_PER_CHECK {
            self.write_check(false, contest.hash());
            self.since_check = 0;
            return Some(self.hand_over());
        }
        if self.block.len() < FULL {
            return None;
        }
        Some(self.flush())
    }

    /// What there is so far, to be written before a longer pause. It may be empty.
    pub fn flush(&mut self) -> Vec<u8> {
        self.write_same();
        self.hand_over()
    }

    /// The last block, with the race as it was left. A recording without it is good too, but counts as cut off.
    pub fn finish(mut self, contest: &Contest) -> Vec<u8> {
        self.write_check(true, contest.hash());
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

    fn write_check(&mut self, is_end: bool, hash: u64) {
        self.write_same();
        self.sum();
        format::write_check(&mut self.block, is_end, hash, &mut self.checksum);
        self.unsummed = self.block.len();
    }

    /// Brings the checksum up to the end of the block.
    fn sum(&mut self) {
        self.checksum.add(&self.block[self.unsummed..]);
        self.unsummed = self.block.len();
    }

    fn hand_over(&mut self) -> Vec<u8> {
        self.sum();
        self.unsummed = 0;
        let next = self.spare.take().unwrap_or_else(|| Vec::with_capacity(ROOM));
        std::mem::replace(&mut self.block, next)
    }
}
