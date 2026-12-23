//! Up to a second of samples as bytes.
//!
//! ```text
//! times     for each sample after the first, how many ticks after the one before, short
//! columns   one for each channel, in the order of the table:
//!   0       the number in the first sample, short. It is the same in all.
//!   1       the first number, and for each later one the difference to the one before, short
//!   2       the first number, and for each later one how much it differs from going on as before, short
//! ```
//!
//! The numbers are whole multiples of the channel's step. "Short" is the codec's `write_short_u64`, with signed numbers
//! folded so that small ones to either side are small. Each column has the kind that takes the fewest bytes.

use codec::{Reader, Writer};
use math::wrap_turn;

use super::channels::{visit, Channel, Visitor, REQUIRED};
use super::Sample;

/// So many samples in a block at most.
pub(super) const MOST_SAMPLES: usize = 1024;

const SAME: u8 = 0;
const STEPS: u8 = 1;
const BENDS: u8 = 2;

/// The channels of a file, and where those of a sample are among them.
#[derive(Clone, Debug)]
pub(super) struct Table {
    pub(super) names: Vec<String>,
    pub(super) steps: Vec<f64>,
    /// For each number of a sample, in the order in which `visit` shows them. `None` if the file doesn't have it.
    places: Vec<Option<usize>>,
}

impl Table {
    /// Of this version.
    pub(super) fn own() -> Table {
        let channels = own_channels();
        let mut table = Table { names: Vec::new(), steps: Vec::new(), places: Vec::new() };
        for i in 0..channels.len() {
            table.names.push(channels[i].full_name());
            table.steps.push(channels[i].step);
            table.places.push(Some(i));
        }
        table
    }

    /// Out of a file. `None` if a name comes twice, if a step isn't above 0, or if a path can't do without what is
    /// missing.
    pub(super) fn of(names: Vec<String>, steps: Vec<f64>) -> Option<Table> {
        if names.len() != steps.len() {
            return None;
        }
        for i in 0..names.len() {
            if !(steps[i] > 0.0 && steps[i] < 1e9) || place_of(&names[..i], &names[i]).is_some() {
                return None;
            }
        }
        if REQUIRED.iter().any(|name| place_of(&names, name).is_none()) {
            return None;
        }
        let places = own_channels().iter().map(|channel| place_of(&names, &channel.full_name())).collect();
        Some(Table { names, steps, places })
    }
}

fn place_of(names: &[String], name: &str) -> Option<usize> {
    names.iter().position(|other| other.as_str() == name)
}

struct Lister {
    channels: Vec<Channel>,
}

impl Visitor for Lister {
    fn number(&mut self, channel: Channel, _value: &mut f64) {
        self.channels.push(channel);
    }
}

fn own_channels() -> Vec<Channel> {
    let mut lister = Lister { channels: Vec::new() };
    visit(&mut Sample::NOTHING.clone(), &mut lister);
    lister.channels
}

/// Samples as whole numbers, one column for each channel. It always has the channels of this version.
#[derive(Clone, Debug)]
pub(super) struct Rows {
    pub(super) times: Vec<u64>,
    columns: Vec<Vec<i64>>,
}

struct Taker<'a> {
    columns: &'a mut Vec<Vec<i64>>,
    at: usize,
}

impl Visitor for Taker<'_> {
    fn number(&mut self, channel: Channel, value: &mut f64) {
        if self.at == self.columns.len() {
            self.columns.push(Vec::new());
        }
        let held = math::clamp_finite(*value, channel.low, channel.high);
        self.columns[self.at].push((held / channel.step).round() as i64);
        self.at += 1;
    }
}

impl Rows {
    pub(super) fn new() -> Rows {
        Rows { times: Vec::new(), columns: Vec::new() }
    }

    pub(super) fn push(&mut self, sample: &Sample) {
        self.times.push(sample.time);
        let mut copy = *sample;
        visit(&mut copy, &mut Taker { columns: &mut self.columns, at: 0 });
    }

    /// All but the last one go.
    pub(super) fn keep_last(&mut self) {
        keep_last(&mut self.times);
        for column in &mut self.columns {
            keep_last(column);
        }
    }

    pub(super) fn clear(&mut self) {
        self.times.clear();
        for column in &mut self.columns {
            column.clear();
        }
    }
}

fn keep_last<T: Copy>(items: &mut Vec<T>) {
    if let Some(&last) = items.last() {
        items.clear();
        items.push(last);
    }
}

/// Some samples in a row, with no jump between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Block {
    pub(super) start: u64,
    pub(super) end: u64,
    /// The car jumped just before, or the samples in between are lost. Else the block begins with the last sample of
    /// the one before.
    pub(super) is_break: bool,
    /// At least 1.
    pub(super) count: usize,
    pub(super) bytes: Vec<u8>,
}

impl Block {
    /// `rows` has at least one, and their times increase.
    pub(super) fn of(rows: &Rows, is_break: bool) -> Block {
        let count = rows.times.len();
        let mut to = Writer::new();
        for i in 1..count {
            to.write_short_u64(rows.times[i].wrapping_sub(rows.times[i - 1]));
        }
        for column in &rows.columns {
            write_column(&mut to, column);
        }
        let (start, end) = if count > 0 { (rows.times[0], rows.times[count - 1]) } else { (0, 0) };
        Block { start, end, is_break, count, bytes: to.finish() }
    }

    /// Its samples, all of this epoch. `None` if no `Block::of` made these bytes.
    pub(super) fn samples(&self, table: &Table, epoch: u64) -> Option<Vec<Sample>> {
        if self.count == 0 || self.count > MOST_SAMPLES {
            return None;
        }
        let mut from = Reader::new(&self.bytes);
        let mut times = Vec::with_capacity(self.count);
        times.push(self.start);
        for i in 1..self.count {
            let step = from.read_short_u64()?;
            if step == 0 {
                return None;
            }
            times.push(times[i - 1].checked_add(step)?);
        }
        if times[self.count - 1] != self.end {
            return None;
        }
        let mut columns = Vec::with_capacity(table.names.len());
        for _ in 0..table.names.len() {
            columns.push(read_column(&mut from, self.count)?);
        }
        from.finish()?;
        let mut samples = Vec::with_capacity(self.count);
        for (row, time) in times.iter().enumerate() {
            let mut sample = Sample { time: *time, ..Sample::NOTHING };
            visit(&mut sample, &mut Filler { table, columns: &columns, row, at: 0 });
            let snapshot = &mut sample.snapshot;
            snapshot.epoch = epoch;
            // Rounding may have taken them out of their ranges.
            snapshot.body.orientation = snapshot.body.orientation.normalized();
            for wheel in &mut snapshot.wheels {
                wheel.angle = wrap_turn(wheel.angle);
            }
            samples.push(sample);
        }
        Some(samples)
    }
}

struct Filler<'a> {
    table: &'a Table,
    columns: &'a [Vec<i64>],
    row: usize,
    at: usize,
}

impl Visitor for Filler<'_> {
    fn number(&mut self, channel: Channel, value: &mut f64) {
        if let Some(place) = self.table.places[self.at] {
            let number = self.columns[place][self.row] as f64 * self.table.steps[place];
            *value = math::clamp(number, channel.low, channel.high);
        }
        self.at += 1;
    }
}

/// 0, -1, 1, -2, 2 and so on become 0, 1, 2, 3, 4.
fn folded(number: i64) -> u64 {
    let bits = number as u64;
    if number < 0 { !(bits << 1) } else { bits << 1 }
}

fn unfolded(number: u64) -> i64 {
    let half = number >> 1;
    (if number & 1 == 0 { half } else { !half }) as i64
}

/// How many bytes the codec needs for it.
fn length_of(number: u64) -> usize {
    let mut length = 1;
    let mut rest = number >> 7;
    while rest > 0 {
        length += 1;
        rest >>= 7;
    }
    length
}

/// What is stored for the number at `i`, which isn't the first.
fn change(column: &[i64], i: usize, kind: u8) -> u64 {
    let step = column[i].wrapping_sub(column[i - 1]);
    if kind == BENDS && i > 1 {
        folded(step.wrapping_sub(column[i - 1].wrapping_sub(column[i - 2])))
    } else {
        folded(step)
    }
}

fn write_column(to: &mut Writer, column: &[i64]) {
    if column.is_empty() {
        return;
    }
    let (mut steps, mut bends, mut is_same) = (0, 0, true);
    for i in 1..column.len() {
        is_same = is_same && column[i] == column[0];
        steps += length_of(change(column, i, STEPS));
        bends += length_of(change(column, i, BENDS));
    }
    let kind = if is_same {
        SAME
    } else if steps <= bends {
        STEPS
    } else {
        BENDS
    };
    to.write_u8(kind);
    to.write_short_u64(folded(column[0]));
    if kind != SAME {
        for i in 1..column.len() {
            to.write_short_u64(change(column, i, kind));
        }
    }
}

fn read_column(from: &mut Reader<'_>, count: usize) -> Option<Vec<i64>> {
    let kind = from.read_u8()?;
    let first = unfolded(from.read_short_u64()?);
    if kind == SAME {
        return Some(vec![first; count]);
    }
    if kind != STEPS && kind != BENDS {
        return None;
    }
    let mut column = Vec::with_capacity(count);
    column.push(first);
    let mut step: i64 = 0;
    for i in 1..count {
        let change = unfolded(from.read_short_u64()?);
        step = if kind == BENDS && i > 1 { step.wrapping_add(change) } else { change };
        column.push(column[i - 1].wrapping_add(step));
    }
    Some(column)
}
