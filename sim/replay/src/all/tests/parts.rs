//! The state, the inputs and the header, each on its own.

use codec::{Reader, Writer};
use fields::{Checksum, Field, Stop};
use math::vec3;
use sim::State;
use tb_types::{Aids, ControlInput, Fault, Segment, Weather};

use super::super::inputs::{Change, Inputs};
use super::*;

/// No two fields are equal, so a mix-up shows.
fn state() -> State {
    let mut session = Session::new();
    session.drive(3000, &mut Random(3));
    let mut state = session.state;
    state.chassis.position = vec3(-0.0, f64::from_bits(0x7ff8_dead_beef_0001), 1e-310);
    state.powertrain.gear = -1;
    state.powertrain.is_stalled = true;
    state.powertrain.queued_shift = 1;
    state.segments = [Segment(1), Segment(2), Segment::UNKNOWN, Segment(4)];
    state.fault = Some(Fault::OutOfRange);
    state
}

fn encoded(state: &State) -> Vec<u8> {
    let mut writer = Writer::new();
    state.write(&mut writer);
    writer.finish()
}

fn decoded(bytes: &[u8]) -> Result<State, Stop> {
    let mut reader = Reader::new(bytes);
    let state = State::read(&mut reader)?;
    if reader.finish().is_some() { Ok(state) } else { Err(Stop::Damaged) }
}

/// By `sim::hash`, which has every field too, and by the bytes, since a NaN isn't equal to itself.
#[test]
fn a_state_comes_back() {
    let state = state();
    let bytes = encoded(&state);
    let again = decoded(&bytes).unwrap();
    assert!(sim::hash(&again) == sim::hash(&state));
    assert!(encoded(&again) == bytes);
    assert!(again.chassis.position.y.to_bits() == 0x7ff8_dead_beef_0001);
    assert!(again.fault == Some(Fault::OutOfRange) && again.segments == state.segments);
    for fault in [None, Some(Fault::NotFinite), Some(Fault::OutOfRange)] {
        assert!(decoded(&encoded(&State { fault, ..state })).unwrap().fault == fault);
    }
}

/// So no byte is there for nothing, and none is read as something else.
#[test]
fn each_byte_of_a_state_counts() {
    let state = state();
    let bytes = encoded(&state);
    let mut refused = 0;
    for at in 0..bytes.len() {
        for bit in 0..8 {
            let mut changed = bytes.clone();
            changed[at] ^= 1 << bit;
            match decoded(&changed) {
                Ok(other) => assert!(sim::hash(&other) != sim::hash(&state) && encoded(&other) == changed),
                Err(_) => refused += 1,
            }
        }
    }
    // Only flags and choices have bytes that mean nothing.
    assert!(refused > 10 && refused < 60);
    for length in 0..bytes.len() {
        assert!(decoded(&bytes[..length]) == Err(Stop::Cut));
    }
}

/// A crash can cut a file, but it can't make up a byte.
#[test]
fn damage_is_told_from_an_early_end() {
    assert!(Fault::read(&mut Reader::new(&[200])) == Err(Stop::Damaged));
    assert!(Fault::read(&mut Reader::new(&[])) == Err(Stop::Cut));
    assert!(bool::read(&mut Reader::new(&[2])) == Err(Stop::Damaged));
    assert!(bool::read(&mut Reader::new(&[])) == Err(Stop::Cut));
}

/// The gear that is in comes before the one that is on its way. Read and written the other way round alike, nobody else
/// would notice.
#[test]
fn the_fields_have_their_order() {
    let state = state();
    let first_change = |change: &dyn Fn(&mut State)| {
        let mut other = state;
        change(&mut other);
        encoded(&state).iter().zip(encoded(&other)).position(|(a, b)| *a != b).unwrap()
    };
    let speed = first_change(&|state| state.powertrain.engine_speed += 1.0);
    let gear = first_change(&|state| state.powertrain.gear = 3);
    let next_gear = first_change(&|state| state.powertrain.next_gear += 1);
    assert!(speed < gear && gear < next_gear);
}

#[test]
fn names_have_an_end() {
    let of = |names: [&str; 2]| {
        let mut sum = Checksum::new();
        names.iter().for_each(|name| sum.add_name(name));
        sum.value()
    };
    assert!(of(["ab", "c"]) != of(["a", "bc"]));
}

#[test]
fn any_bits_of_an_input_come_back() {
    let mut random = Random(5);
    let (mut to, mut from) = (Inputs::new(), Inputs::new());
    let special = [0, 1, u64::MAX, 1 << 63, 0x7ff0_0000_0000_0000, 0x7ff0_0000_0000_0001, 0xfff8_dead_beef_0001];
    for _ in 0..50_000 {
        let mut number = || {
            let at = random.below(3 * special.len());
            f64::from_bits(if at < special.len() { special[at] } else { random.next() })
        };
        let (steering, throttle, brake) = (number(), number(), number());
        let input = ControlInput {
            steering,
            throttle,
            brake,
            shift_up: random.next() as u32,
            shift_down: random.below(2) as u32,
            aids: Aids { has_abs: random.below(2) == 0, has_traction_control: random.below(9) == 0 },
        };
        let again = from.changed_by(&to.change_to(&input));
        assert!(again.steering.to_bits() == steering.to_bits());
        assert!(again.throttle.to_bits() == throttle.to_bits());
        assert!(again.brake.to_bits() == brake.to_bits());
        assert!(again.shift_up == input.shift_up && again.shift_down == input.shift_down);
        assert!(again.aids == input.aids);
    }
}

/// From 0.5 up to 1, equal steps are equal steps of the bits.
#[test]
fn a_steady_rate_costs_nothing() {
    let mut inputs = Inputs::new();
    let mut input = ControlInput { throttle: 0.5, ..ControlInput::NONE };
    inputs.change_to(&input);
    input.throttle += 0.125;
    inputs.change_to(&input);
    input.throttle += 0.125;
    assert!(inputs.change_to(&input) == Change::NONE);
    // One bit less than expected, and two shifts.
    input.throttle = f64::from_bits((input.throttle + 0.125).to_bits() - 1);
    input.shift_up = 2;
    assert!(inputs.change_to(&input) == Change { numbers: [0, 1, 0], shift_up: 2, shift_down: 0, aids: None });
}

#[test]
fn a_long_name_is_cut_between_characters() {
    // 63 bytes, and then two that don't fit whole.
    let mut long = "x".repeat(63);
    long.push('é');
    let track = TrackFile { name: long.clone(), hash: FileHash(5) };
    let mut file = Recorder::new(&Header { program: long, track, ..header() }, &sim::initial(&car())).finish();
    let recording = Recording::open(file.clone()).unwrap();
    assert!(recording.header().program == "x".repeat(63));
    assert!(recording.header().track == TrackFile { name: "x".repeat(63), hash: FileHash(5) });
    file.truncate(50);
    assert!(Recording::open(file).err() == Some(OpenError::TooShort));
}

#[test]
fn files_have_their_own_hashes() {
    // The published value of FNV-1a for "a".
    assert!(FileHash::of(b"a") == FileHash(0xaf63_dc4c_8601_ec8c));
    assert!(FileHash::of(b"mass = 880") != FileHash::of(b"mass = 881"));
    let track = TrackFile::new("a.track", "bytes", Weather::Dry);
    assert!(track.name == "a.track" && track.hash == FileHash::of(b"bytes"));
    // Only a drive in the wet notices the pools.
    let of = |text: &str, weather: Weather| TrackFile::new("a.track", text, weather);
    assert!(of("bytes\n", Weather::Dry) == of("bytes\n\n[water]\n1\n", Weather::Dry));
    assert!(of("bytes\n\n[water]\n1\n", Weather::Rain) != of("bytes\n\n[water]\n2\n", Weather::Rain));
}
