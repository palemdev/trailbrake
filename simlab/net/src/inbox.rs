//! The inputs of one player: how they are sent, and how the server keeps them until their turn.

use codec::{Reader, Writer};
use tb_types::ControlInput;

use crate::wire::{read_block, write_block, BLOCK};

/// Blocks in a packet: the newest and those before it, in case that a packet gets lost.
const BLOCKS: u64 = 3;
/// Ticks for which a car keeps the last input that is known of it.
const KEEPS: u64 = 250;
const ROOM: usize = 1024;

/// The block that begins with `first`, and those before it.
pub fn write_inputs(first: u64, wants_exact: bool, input: impl Fn(u64) -> ControlInput) -> Vec<u8> {
    let blocks = BLOCKS.min(first / BLOCK as u64 + 1);
    let mut to = Writer::new();
    to.write_u32(first as u32);
    to.write_u8((blocks as u8) << 1 | wants_exact as u8);
    for age in 0..blocks {
        let begin = first - age * BLOCK as u64;
        write_block(&mut to, &std::array::from_fn(|i| input(begin + i as u64)));
    }
    to.finish()
}

pub struct Inbox {
    /// By tick, each with the tick that it is for.
    inputs: Vec<Option<(u64, ControlInput)>>,
    pub last: ControlInput,
    last_tick: u64,
    /// How many ticks before its turn the newest block came, at the least since the last news, and its first tick.
    pub margin: Option<(i64, u64)>,
    pub wants_exact: bool,
}

impl Inbox {
    pub fn new(first: ControlInput) -> Inbox {
        Inbox { inputs: vec![None; ROOM], last: first, last_tick: 0, margin: None, wants_exact: false }
    }

    /// `now` is the tick that comes next. `None` if the packet is damaged.
    pub fn read(&mut self, packet: &[u8], now: u64) -> Option<()> {
        let mut from = Reader::new(packet);
        let first = from.read_u32()? as u64;
        let flags = from.read_u8()?;
        self.wants_exact |= flags & 1 != 0;
        // The newest block comes first.
        for age in 0..flags as u64 >> 1 {
            let begin = first.checked_sub(age * BLOCK as u64)?;
            let block = read_block(&mut from)?;
            if age == 0 {
                let margin = (begin as i64 - now as i64, begin);
                self.margin = Some(self.margin.map_or(margin, |least| least.min(margin)));
            }
            for (tick, input) in (begin..).zip(block) {
                if tick >= now && tick < now + ROOM as u64 / 2 {
                    self.inputs[tick as usize % ROOM] = Some((tick, input));
                }
            }
        }
        from.finish()
    }

    /// The input for a tick, and whether it had to be made up.
    pub fn take(&mut self, tick: u64) -> (ControlInput, bool) {
        if let Some((of, input)) = self.inputs[tick as usize % ROOM] {
            if of == tick {
                (self.last, self.last_tick) = (input, tick);
                return (input, false);
            }
        }
        self.wants_exact = true;
        if tick - self.last_tick > KEEPS {
            self.last = ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, ..self.last };
        }
        (self.last, true)
    }
}
