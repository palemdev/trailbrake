//! The inputs of a driver as bytes.

use codec::{Reader, Writer};
use tb_types::{Aids, ControlInput};

/// Ticks of inputs that are sent together.
pub const BLOCK: usize = 16;
pub type Block = [ControlInput; BLOCK];

pub(super) const STEERING: f64 = 32767.0;
const PEDAL: f64 = 4095.0;

pub(super) fn whole(x: f64, scale: f64, low: i64, high: i64) -> i64 {
    // A number that isn't finite becomes 0.
    ((x * scale).round() as i64).clamp(low, high)
}

/// The input as it arrives. The own car is driven with this too, so that both sides calculate with the same number.
pub fn rounded(input: &ControlInput) -> ControlInput {
    from_whole(to_whole(input), input)
}

/// Steering and pedals at zero, while the counts of shifts and the aids stay as they are. `ControlInput::NONE` would
/// shift gears.
pub fn hands_off(input: &ControlInput) -> ControlInput {
    ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, ..*input }
}

fn to_whole(input: &ControlInput) -> [i64; 3] {
    [
        whole(input.steering, STEERING, -32767, 32767),
        whole(input.throttle, PEDAL, 0, 4095),
        whole(input.brake, PEDAL, 0, 4095),
    ]
}

fn from_whole(of: [i64; 3], rest: &ControlInput) -> ControlInput {
    let [steering, throttle, brake] = of;
    let (steering, throttle, brake) = (steering as f64 / STEERING, throttle as f64 / PEDAL, brake as f64 / PEDAL);
    ControlInput { steering, throttle, brake, ..*rest }
}

fn folded(x: i64) -> u64 {
    ((x << 1) ^ (x >> 63)) as u64
}

fn unfolded(x: u64) -> i64 {
    (x >> 1) as i64 ^ -((x & 1) as i64)
}

pub(super) fn aids_byte(aids: Aids) -> u8 {
    aids.has_abs as u8 | (aids.has_traction_control as u8) << 1
}

pub(super) fn aids_of(byte: u8) -> Aids {
    Aids { has_abs: byte & 1 != 0, has_traction_control: byte & 2 != 0 }
}

/// The changes of shifts and aids first, and then of each axis how its change changes, which mostly is not at all.
pub(super) fn write_block(to: &mut Writer, block: &Block) {
    let rest = |input: &ControlInput| (input.shift_up, input.shift_down, aids_byte(input.aids));
    let changes: Vec<usize> = (1..BLOCK).filter(|i| rest(&block[*i]) != rest(&block[*i - 1])).collect();
    to.write_u8(changes.len() as u8);
    for i in [0].into_iter().chain(changes) {
        let (up, down, aids) = rest(&block[i]);
        to.write_u8((i as u8) << 2 | aids);
        to.write_short_u64(up as u64);
        to.write_short_u64(down as u64);
    }
    for axis in 0..3 {
        let at = |i: usize| to_whole(&block[i])[axis];
        let mut bends = [0; BLOCK];
        for (i, bend) in bends.iter_mut().enumerate().skip(1) {
            let before = if i > 1 { at(i - 1) - at(i - 2) } else { 0 };
            *bend = at(i) - at(i - 1) - before;
        }
        let marks = (1..BLOCK).fold(0, |marks, i| marks | ((bends[i] != 0) as u16) << i);
        to.write_u16(at(0) as i16 as u16);
        to.write_short_u64(marks as u64 >> 1);
        for bend in bends.iter().filter(|bend| **bend != 0) {
            to.write_short_u64(folded(*bend));
        }
    }
}

pub(super) fn read_block(from: &mut Reader<'_>) -> Option<Block> {
    let mut block = [ControlInput::NONE; BLOCK];
    let changes = from.read_u8()?;
    let mut last = None;
    for _ in 0..=changes {
        let head = from.read_u8()?;
        let first = (head >> 2) as usize;
        if first >= BLOCK || last.map_or(first != 0, |last| first <= last) {
            return None;
        }
        last = Some(first);
        let shift_up = u32::try_from(from.read_short_u64()?).ok()?;
        let shift_down = u32::try_from(from.read_short_u64()?).ok()?;
        block[first..].fill(ControlInput { shift_up, shift_down, aids: aids_of(head), ..ControlInput::NONE });
    }
    let mut axes = [[0; 3]; BLOCK];
    for axis in 0..3 {
        let (low, high) = if axis == 0 { (-32767, 32767) } else { (0, 4095) };
        let mut value = from.read_u16()? as i16 as i64;
        let marks = from.read_short_u64()?;
        let mut change = 0;
        for i in 0..BLOCK {
            if i > 0 {
                if marks >> (i - 1) & 1 != 0 {
                    let bend = unfolded(from.read_short_u64()?);
                    // `abs` would overflow for the lowest number of all.
                    if bend.unsigned_abs() > 1 << 20 {
                        return None;
                    }
                    change += bend;
                }
                value += change;
            }
            if value < low || value > high {
                return None;
            }
            axes[i][axis] = value;
        }
    }
    for (input, axes) in block.iter_mut().zip(axes) {
        *input = from_whole(axes, input);
    }
    Some(block)
}
