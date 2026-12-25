//! A car in 82 bytes, for those who see it from outside.

use codec::{Reader, Writer};
use math::{vec3, Quat, Vec3};
use sim::{Car, State};
use tb_types::{ControlInput, Segment};

use super::input::{aids_byte, aids_of, whole, STEERING};

pub const CAR_BYTES: usize = 82;
pub type CarBytes = [u8; CAR_BYTES];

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
pub fn car_bytes(state: &State, input: &ControlInput) -> CarBytes {
    let mut writer = Writer::new();
    let to = &mut writer;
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
    let written = writer.finish();
    std::array::from_fn(|i| written.get(i).copied().unwrap_or(0))
}

/// Any bytes give a state. Whether the physics can take it shows in its next step.
pub fn car_of(bytes: &CarBytes, car: &Car, tick: u64) -> (State, ControlInput) {
    // There are always enough bytes.
    read(&mut Reader::new(bytes), car, tick).unwrap_or((sim::initial(car), ControlInput::NONE))
}

fn read(from: &mut Reader<'_>, car: &Car, tick: u64) -> Option<(State, ControlInput)> {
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
