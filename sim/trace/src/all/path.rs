//! Samples in a row, in blocks that can be found and copied without looking into them.

use std::sync::Arc;
use tb_types::Lap;

use super::blend;
use super::block::{Block, Rows, Table, MOST_SAMPLES};
use super::Sample;

/// A block ends after so many ticks, which are a second.
const TICKS_PER_BLOCK: u64 = 1000;

/// Where a car was during a drive or a part of it. A copy shares the memory.
#[derive(Clone, Debug)]
pub struct Path {
    pub(super) table: Arc<Table>,
    /// In order, and at least one. Each stands alone.
    pub(super) blocks: Vec<Arc<Block>>,
}

impl Path {
    /// The time of the first sample.
    pub fn start(&self) -> u64 {
        self.blocks[0].start
    }

    /// The time of the last one.
    pub fn end(&self) -> u64 {
        self.blocks[self.blocks.len() - 1].end
    }

    /// When the car jumped, or where samples are lost.
    pub fn breaks(&self) -> Vec<u64> {
        let mut times = Vec::new();
        for i in 1..self.blocks.len() {
            if self.blocks[i].is_break {
                times.push(self.blocks[i].start);
            }
        }
        times
    }

    /// The bytes of all samples.
    pub fn size(&self) -> usize {
        self.blocks.iter().map(|block| block.bytes.len()).sum()
    }

    /// The piece between two times. A lap can be cut out like this, since a block begins and ends at the line. `None`
    /// if no blocks begin and end there, or if there is a break in between.
    pub fn piece(&self, from: u64, to: u64) -> Option<Path> {
        // After a jump that took no time, the later block counts.
        let first = self.blocks.iter().rposition(|block| block.start == from && block.end > from)?;
        let mut blocks: Vec<Arc<Block>> = Vec::new();
        for i in first..self.blocks.len() {
            let block = &self.blocks[i];
            if block.end > to || (i > first && block.is_break) {
                return None;
            }
            blocks.push(block.clone());
            if block.end == to {
                return Some(Path { table: self.table.clone(), blocks });
            }
        }
        None
    }

    /// The last block that begins by then, or the first one.
    fn block_at(&self, time: f64) -> usize {
        let (mut low, mut high) = (0, self.blocks.len());
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.blocks[middle].start as f64 <= time {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    }

    fn epoch_of(&self, block: usize) -> u64 {
        let mut epoch = 0;
        for i in 1..block + 1 {
            if self.blocks[i].is_break {
                epoch += 1;
            }
        }
        epoch
    }

    /// Whether every block can be read, follows the one before, and all of it is no longer than `most` ticks.
    pub(super) fn is_good(&self, most: u64) -> bool {
        if self.blocks.is_empty() || self.end().wrapping_sub(self.start()) > most {
            return false;
        }
        for i in 0..self.blocks.len() {
            let block = &self.blocks[i];
            if i > 0 {
                let before = self.blocks[i - 1].end;
                if block.start < before || (!block.is_break && block.start != before) {
                    return false;
                }
            }
            if block.samples(&self.table, 0).is_none() {
                return false;
            }
        }
        true
    }
}

/// Looks at a path, at any moment and in any order. Going on from moment to moment takes the least work.
#[derive(Clone, Debug)]
pub struct View {
    path: Path,
    block: usize,
    /// Of that block.
    samples: Vec<Sample>,
}

impl View {
    pub fn new(path: Path) -> View {
        let mut view = View { path, block: 0, samples: Vec::new() };
        view.open(0);
        view
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The car at a time in ticks since the start of the drive, which may be between two ticks. Before the path it
    /// stands at its beginning, after it at its end, and where samples are lost at the last one before.
    pub fn at(&mut self, time: f64) -> Sample {
        let block = self.path.block_at(time);
        if block != self.block || self.samples.is_empty() {
            self.open(block);
        }
        let samples = &self.samples;
        let last = samples.len() - 1;
        if !(time > samples[0].time as f64) {
            return samples[0];
        }
        if time >= samples[last].time as f64 {
            return samples[last];
        }
        let (mut low, mut high) = (0, last);
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if samples[middle].time as f64 <= time {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (a, b) = (&samples[low], &samples[high]);
        blend::between(a, b, (time - a.time as f64) / (b.time - a.time) as f64)
    }

    fn open(&mut self, block: usize) {
        self.block = block;
        let epoch = self.path.epoch_of(block);
        // The path was looked through when it was made, so the other way can't happen.
        self.samples = self.path.blocks[block].samples(&self.path.table, epoch).unwrap_or(vec![Sample::NOTHING]);
    }
}

/// Makes a path of samples as they come.
#[derive(Clone, Debug)]
pub struct Recorder {
    table: Arc<Table>,
    blocks: Vec<Arc<Block>>,
    /// Those of the block that isn't finished.
    rows: Rows,
    is_break: bool,
    lap: Lap,
}

impl Recorder {
    pub fn new() -> Recorder {
        Recorder {
            table: Arc::new(Table::own()),
            blocks: Vec::new(),
            rows: Rows::new(),
            is_break: false,
            lap: Lap::None,
        }
    }

    /// `is_break` says that the car jumped since the last sample, or that some are lost. A sample that isn't later than
    /// the last one is left out, unless there was a jump. A jump takes no time, but time never goes back.
    pub fn push(&mut self, sample: &Sample, is_break: bool) {
        let before = self.rows.times.last().copied();
        if let Some(before) = before {
            if sample.time < before || (sample.time == before && !is_break) {
                return;
            }
        }
        if is_break {
            self.finish_block();
            self.rows.clear();
            self.is_break = true;
        }
        self.rows.push(sample);
        let is_full = sample.time - self.rows.times[0] >= TICKS_PER_BLOCK || self.rows.times.len() >= MOST_SAMPLES;
        if self.rows.times.len() > 1 && (is_full || begins(self.lap, sample.lap)) {
            self.finish_block();
            self.rows.keep_last();
            self.is_break = false;
        }
        self.lap = sample.lap;
    }

    fn finish_block(&mut self) {
        if self.has_more() {
            self.blocks.push(Arc::new(Block::of(&self.rows, self.is_break)));
        }
    }

    /// Whether the rows hold anything that isn't in the blocks. A single one is only the last sample of the block
    /// before, unless there is none or the car just jumped.
    fn has_more(&self) -> bool {
        let count = self.rows.times.len();
        count > 1 || (count == 1 && (self.blocks.is_empty() || self.is_break))
    }

    /// All so far, or `None` before the first sample.
    pub fn path(&self) -> Option<Path> {
        let mut blocks = self.blocks.clone();
        if self.has_more() {
            blocks.push(Arc::new(Block::of(&self.rows, self.is_break)));
        }
        if blocks.is_empty() { None } else { Some(Path { table: self.table.clone(), blocks }) }
    }

    /// How long the path so far is, in ticks.
    pub fn length(&self) -> u64 {
        let first = self.blocks.first().map(|block| block.start).or(self.rows.times.first().copied());
        let last = self.rows.times.last().copied().or(self.blocks.last().map(|block| block.end));
        last.unwrap_or(0).saturating_sub(first.unwrap_or(0))
    }

    /// Lets go of what ended before this time, except for the block that isn't finished.
    pub fn forget_before(&mut self, time: u64) {
        let gone = self.blocks.iter().take_while(|block| block.end < time).count();
        self.blocks.drain(..gone);
    }
}

/// Whether a lap begins with the later one of two samples.
fn begins(before: Lap, now: Lap) -> bool {
    match (before, now) {
        (Lap::Timed { ticks: before, .. }, Lap::Timed { ticks, .. }) => ticks < before,
        (_, Lap::Timed { .. }) => true,
        _ => false,
    }
}
