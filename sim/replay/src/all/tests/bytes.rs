//! The format, byte by byte, and how much of it there is.

use tb_types::{Aids, ControlInput};

use super::*;

/// Where the entries begin.
fn header_length() -> usize {
    let block = Recorder::new(&header(), &sim::initial(&car())).flush();
    block.len()
}

#[test]
fn entries_are_as_documented() {
    let mut session = Session::new();
    let rest = ControlInput::NONE;
    session.tick(&rest);
    session.tick(&rest);
    // 1.0 is 0x3ff0 << 48. Folded, that is 0x7fe0 << 48.
    session.tick(&ControlInput { throttle: 1.0, shift_down: 300, ..rest });
    // The throttle was expected to go on by as much again.
    session.tick(&ControlInput { throttle: 1.0, shift_down: 300, ..rest });
    session.tick(&ControlInput { throttle: 1.0, shift_down: 300, ..rest });
    let on = Aids { has_abs: false, has_traction_control: true };
    session.tick(&ControlInput { throttle: 1.0, shift_down: 300, aids: on, ..rest });
    session.tick(&ControlInput { throttle: 1.0, shift_down: 300, ..rest });
    let file = session.finish();
    let entries = &file[header_length()..];
    let expected = [
        5, 2, // Two ticks as expected.
        128 + 2 + 8, 128, 128, 128, 128, 128, 128, 128, 0xf0, 0x7f, // 0x7fe0 << 48 in groups of seven bits,
        0, 0xac, 0x02, // no shift up, and 300 down.
        128 + 2, 255, 255, 255, 255, 255, 255, 255, 0xef, 0x7f, // One less, since it is negative.
        5, 1, // Another one.
        128 + 16, 2, 128 + 16, 0, 0, // Traction control goes on and off, and the end.
    ];
    assert!(entries[..expected.len()] == expected);
    let end = expected.len();
    assert!(entries.len() == end + 16);
    assert!(entries[end..end + 8] == session.hashes[6].to_le_bytes());
    // The checksum is over all that comes before it.
    let sum = FileHash::of(&file[..file.len() - 8]).0;
    assert!(entries[end + 8..] == sum.to_le_bytes());
    assert!(file[..7] == *b"TBRP\x05\x00\x00" && file[7..15] == sim::PHYSICS.to_le_bytes());
}

/// The players' recordings from before there was any weather.
#[test]
fn one_without_a_weather_is_of_a_dry_road() {
    let mut session = Session::new();
    session.drive(1500, &mut Random(3));
    let (file, length) = (session.finish(), header_length());
    // All of the header but its checksum, without the byte for the weather.
    let mut old = [&b"TBRP\x04\x00"[..], &file[7..length - 8]].concat();
    let sum = |to: &mut Vec<u8>| to.extend_from_slice(&FileHash::of(&to.clone()).0.to_le_bytes());
    sum(&mut old);
    let after = old.len();
    old.extend_from_slice(&file[length..file.len() - 8]);
    // The check after a second is a part of the entries, and its checksum goes by what is before.
    let first = session.blocks[0].0 - length;
    let check = after + first;
    let rest = old.split_off(check);
    old.truncate(check - 8);
    sum(&mut old);
    old.extend_from_slice(&rest);
    sum(&mut old);
    let recording = Recording::open(old).unwrap();
    assert!(*recording.header() == header() && recording.end() == End::Finished && recording.ticks() == 1500);
}

/// A car that nobody touches takes 20 bytes a second: 3 for the ticks and 17 for the check.
#[test]
fn rest_is_nearly_free() {
    let mut session = Session::new();
    for _ in 0..5000 {
        session.tick(&ControlInput::NONE);
    }
    assert!(session.file.len() == header_length() + 5 * 20);
}

/// The most that inputs can take, which is with random bits. A tick is 41 bytes at most.
#[test]
fn blocks_have_a_bounded_size() {
    let car = car();
    let state = sim::initial(&car);
    let mut recorder = Recorder::new(&header(), &state);
    let mut random = Random(11);
    let (mut size, mut largest) = (0, 0);
    for _ in 0..5000 {
        let input = ControlInput {
            steering: f64::from_bits(random.next()),
            throttle: f64::from_bits(random.next()),
            brake: f64::from_bits(random.next()),
            shift_up: random.next() as u32,
            shift_down: random.next() as u32,
            aids: Aids { has_abs: random.below(2) == 0, has_traction_control: random.below(2) == 0 },
        };
        if let Some(block) = recorder.tick(&input, &state) {
            size += block.len();
            largest = largest.max(block.len());
            recorder.reuse(block);
        }
    }
    assert!(size > 5 * 35_000 && size < 5 * 42_017 + 1000);
    assert!(largest < 34 * 1024);
}

/// With a used block at hand, recording takes no memory.
#[test]
fn used_blocks_are_used_again() {
    let state = sim::initial(&car());
    let mut recorder = Recorder::new(&header(), &state);
    let first = recorder.flush();
    let (address, room) = (first.as_ptr() as usize, first.capacity());
    recorder.reuse(first);
    recorder.flush();
    let mut again = None;
    for _ in 0..1000 {
        again = again.or(recorder.tick(&ControlInput::NONE, &state));
    }
    let again = again.unwrap();
    assert!(again.as_ptr() as usize == address && again.capacity() == room && again.len() == 20);
}

/// Where the blocks are cut makes no difference to what is played.
#[test]
fn flushing_changes_nothing() {
    let mut session = Session::new();
    let mut random = Random(9);
    for _ in 0..30 {
        session.drive(77, &mut random);
        for _ in 0..random.below(100) {
            session.tick(&ControlInput::NONE);
        }
        let block = session.recorder.flush();
        session.file.extend_from_slice(&block);
    }
    let recording = Recording::open(session.finish()).unwrap();
    assert!(recording.end() == End::Finished && recording.ticks() == session.hashes.len() as u64);
    let mut player = player(recording);
    while player.advance().is_some() {}
    assert!(player.divergence().is_none() && player.ticks() == session.hashes.len() as u64);
}

/// Nobody drove.
#[test]
fn an_empty_recording_is_one_too() {
    let state = sim::initial(&car());
    let file = Recorder::new(&header(), &state).finish();
    let recording = Recording::open(file).unwrap();
    assert!(recording.end() == End::Finished && recording.ticks() == 0);
    let mut player = player(recording);
    assert!(player.advance().is_none() && player.divergence().is_none());
}
