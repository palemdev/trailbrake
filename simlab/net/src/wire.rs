//! What goes over the line, as bytes: the inputs of a driver, and a car in 82 bytes for those who watch it.

use codec::{Reader, Writer};
use math::{vec3, Quat, Vec3};
use sim::{Car, State};
use tb_types::{Aids, ControlInput, Segment};

/// Ticks of inputs that are sent together.
pub const BLOCK: usize = 16;

const STEERING: f64 = 32767.0;
const PEDAL: f64 = 4095.0;

fn whole(x: f64, scale: f64, low: i64, high: i64) -> i64 {
    // A number that isn't finite becomes 0.
    ((x * scale).round() as i64).clamp(low, high)
}

/// The input as it arrives. The own car is driven with this too, so that both sides calculate with the same number.
pub fn rounded(input: &ControlInput) -> ControlInput {
    from_whole(to_whole(input), input)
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

fn aids_byte(aids: Aids) -> u8 {
    aids.has_abs as u8 | (aids.has_traction_control as u8) << 1
}

fn aids_of(byte: u8) -> Aids {
    Aids { has_abs: byte & 1 != 0, has_traction_control: byte & 2 != 0 }
}

/// The changes of shifts and aids first, and then of each axis how its change changes, which mostly is not at all.
pub fn write_block(to: &mut Writer, block: &[ControlInput; BLOCK]) {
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

pub fn read_block(from: &mut Reader<'_>) -> Option<[ControlInput; BLOCK]> {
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
                    if bend.abs() > 1 << 20 {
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

const PLACE: f64 = 500.0;
const SPEED: f64 = 250.0;
const TURN: f64 = 2000.0;
const TRAVEL: f64 = 1000.0;
const TRAVEL_SPEED: f64 = 50.0;
const SPIN: f64 = 100.0;
const SLIP: f64 = 2000.0;
const ENGINE: f64 = 20.0;
const WEAR: f64 = 250.0;
/// No part of a turn but the largest is above 1 / sqrt(2).
const TILT: f64 = 32767.0 * std::f64::consts::SQRT_2;

fn write_i16(to: &mut Writer, x: f64, scale: f64) {
    to.write_u16(whole(x, scale, -32767, 32767) as i16 as u16);
}

fn read_i16(from: &mut Reader<'_>, scale: f64) -> Option<f64> {
    Some(from.read_u16()? as i16 as f64 / scale)
}

fn write_i8(to: &mut Writer, x: f64, scale: f64) {
    to.write_u8(whole(x, scale, -127, 127) as i8 as u8);
}

fn read_i8(from: &mut Reader<'_>, scale: f64) -> Option<f64> {
    Some(from.read_u8()? as i8 as f64 / scale)
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn four(mut read: impl FnMut() -> Option<f64>) -> Option<[f64; 4]> {
    Some([read()?, read()?, read()?, read()?])
}

/// The car after a tick and the input of that tick. The memory of the aids is left out, and so is what no other sees.
pub fn write_car(to: &mut Writer, state: &State, input: &ControlInput) {
    let State { chassis, tyres, treads, powertrain, segments, fault, .. } = state;
    let q = chassis.orientation;
    let turn = [q.w, q.x, q.y, q.z];
    let largest = (0..4).fold(0, |best, i| if turn[i].abs() > turn[best].abs() { i } else { best });
    to.write_u8(
        largest as u8
            | aids_byte(input.aids) << 2
            | (powertrain.is_stalled as u8) << 4
            | (fault.is_some() as u8) << 5
            | ((powertrain.queued_shift.clamp(-1, 1) + 1) as u8) << 6,
    );
    for x in parts(chassis.position) {
        let x = whole(x, PLACE, -0x7f_ffff, 0x7f_ffff) + 0x80_0000;
        to.write_u16(x as u16);
        to.write_u8((x >> 16) as u8);
    }
    let sign = if turn[largest] < 0.0 { -1.0 } else { 1.0 };
    for i in (0..4).filter(|i| *i != largest) {
        write_i16(to, sign * turn[i], TILT);
    }
    for x in parts(chassis.velocity) {
        write_i16(to, x, SPEED);
    }
    for x in parts(chassis.angular_velocity) {
        write_i16(to, x, TURN);
    }
    for x in chassis.travel {
        write_i8(to, x, TRAVEL);
    }
    for x in chassis.travel_speed {
        write_i8(to, x, TRAVEL_SPEED);
    }
    for x in powertrain.wheel_spin {
        write_i16(to, x, SPIN);
    }
    for tyre in tyres {
        write_i16(to, tyre.slip_ratio, SLIP);
        write_i16(to, tyre.slip_tangent, SLIP);
    }
    for tread in treads {
        to.write_u8(whole(tread.surface, 1.0, 0, 255) as u8);
        to.write_u8(whole(tread.core, 1.0, 0, 255) as u8);
        to.write_u8(whole(tread.wear, WEAR, 0, 255) as u8);
    }
    to.write_u16(whole(powertrain.engine_speed, ENGINE, 0, 65535) as u16);
    let gear = |gear: i32| (gear.clamp(-1, 14) + 1) as u8;
    to.write_u8(gear(powertrain.gear) | gear(powertrain.next_gear) << 4);
    to.write_u8(whole(powertrain.shift_left, 1000.0, 0, 255) as u8);
    to.write_u16(segments[0].0.min(65535) as u16);
    write_i16(to, input.steering, STEERING);
    to.write_u8(whole(input.throttle, 255.0, 0, 255) as u8);
    to.write_u8(whole(input.brake, 255.0, 0, 255) as u8);
}

/// `None` if there are too few bytes. Whether the physics can take the state shows in its next step.
pub fn read_car(from: &mut Reader<'_>, car: &Car, tick: u64) -> Option<(State, ControlInput)> {
    let mut state = sim::initial(car);
    state.tick = tick;
    let head = from.read_u8()?;
    let largest = (head & 3) as usize;
    let mut place = [0.0; 3];
    for x in &mut place {
        let low = from.read_u16()? as i64;
        *x = (low + ((from.read_u8()? as i64) << 16) - 0x80_0000) as f64 / PLACE;
    }
    state.chassis.position = vec3(place[0], place[1], place[2]);
    let mut turn = [0.0; 4];
    for i in (0..4).filter(|i| *i != largest) {
        turn[i] = read_i16(from, TILT)?;
    }
    turn[largest] = (1.0 - turn.iter().map(|x| x * x).sum::<f64>()).max(0.0).sqrt();
    state.chassis.orientation = Quat { w: turn[0], x: turn[1], y: turn[2], z: turn[3] }.normalized();
    state.chassis.velocity = vec3(read_i16(from, SPEED)?, read_i16(from, SPEED)?, read_i16(from, SPEED)?);
    state.chassis.angular_velocity = vec3(read_i16(from, TURN)?, read_i16(from, TURN)?, read_i16(from, TURN)?);
    state.chassis.travel = four(|| read_i8(from, TRAVEL))?;
    state.chassis.travel_speed = four(|| read_i8(from, TRAVEL_SPEED))?;
    state.powertrain.wheel_spin = four(|| read_i16(from, SPIN))?;
    for tyre in &mut state.tyres {
        tyre.slip_ratio = read_i16(from, SLIP)?;
        tyre.slip_tangent = read_i16(from, SLIP)?;
    }
    for tread in &mut state.treads {
        tread.surface = from.read_u8()? as f64;
        tread.core = from.read_u8()? as f64;
        tread.wear = from.read_u8()? as f64 / WEAR;
    }
    state.powertrain.engine_speed = from.read_u16()? as f64 / ENGINE;
    let gears = from.read_u8()?;
    state.powertrain.gear = (gears & 15) as i32 - 1;
    state.powertrain.next_gear = (gears >> 4) as i32 - 1;
    state.powertrain.shift_left = from.read_u8()? as f64 / 1000.0;
    state.powertrain.queued_shift = (head >> 6) as i32 - 1;
    state.powertrain.is_stalled = head & 16 != 0;
    state.segments = [Segment(from.read_u16()? as u32); 4];
    let steering = read_i16(from, STEERING)?;
    let (throttle, brake) = (from.read_u8()? as f64 / 255.0, from.read_u8()? as f64 / 255.0);
    let input = ControlInput { steering, throttle, brake, shift_up: 0, shift_down: 0, aids: aids_of(head >> 2) };
    Some((state, input))
}
