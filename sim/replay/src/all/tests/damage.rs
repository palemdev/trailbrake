//! Files that a crash cut off, that a disk or a person changed, and that somebody made up.

use codec::Writer;
use math::vec3;
use tb_types::ControlInput;

use super::*;

/// Plays all there is, and compares each tick that has a check behind it.
fn play(recording: Recording, session: &Session) {
    let (ticks, checked) = (recording.ticks(), recording.checked_ticks());
    let mut player = player(recording);
    while let Some(played) = player.advance() {
        if matches!(played, Played::Tick(_)) && player.ticks() <= checked {
            assert!(sim::hash(player.state()) == session.hashes[player.ticks() as usize - 1]);
        }
    }
    assert!(player.ticks() == ticks);
    assert!(player.divergence().is_none());
}

/// Each length of the file is readable, and has all ticks that were written whole.
#[test]
fn a_cut_loses_only_what_follows() {
    let mut session = full_session();
    let file = session.finish();
    let start = Recorder::new(&header(), &sim::initial(&car())).flush().len();
    let mut last = 0;
    let mut blocks = session.blocks.iter();
    let mut next_block = blocks.next();
    for length in 0..file.len() {
        let opened = Recording::open(file[..length].to_vec());
        if length < start {
            let error = opened.err();
            assert!(error == Some(if length < 6 { OpenError::NotARecording } else { OpenError::TooShort }));
            continue;
        }
        let recording = opened.unwrap();
        assert!(recording.end() == End::Cut);
        assert!(recording.ticks() >= last && recording.len() <= length && length - recording.len() < 400);
        assert!(recording.ticks() - recording.checked_ticks() <= 1000);
        last = recording.ticks();
        if let Some((written, ticks)) = next_block {
            if length == *written {
                // All that was handed over is there.
                assert!(last == *ticks && recording.len() == length);
                next_block = blocks.next();
            }
        }
        if length % 997 == 0 {
            play(recording, &session);
        }
    }
    assert!(next_block.is_none());
}

/// A changed byte is always noticed in a finished file, and the seconds before it still play.
#[test]
fn a_changed_byte_is_noticed() {
    let mut session = full_session();
    let file = session.finish();
    let mut random = Random(21);
    for round in 0..3000 {
        let mut changed = file.clone();
        let at = if round < 600 { round } else { random.below(file.len()) };
        changed[at] ^= 1 + random.below(255) as u8;
        let Ok(recording) = Recording::open(changed) else {
            assert!(at < 600);
            continue;
        };
        assert!(recording.end() != End::Finished);
        assert!(recording.checked_ticks() < session.hashes.len() as u64);
        if let End::Damaged { at: noticed } = recording.end() {
            assert!(recording.ticks() == recording.checked_ticks());
            assert!(recording.len() <= at && noticed + 500 > at);
        }
        if round % 30 == 0 && recording.end() != End::Cut {
            play(recording, &session);
        }
    }
}

/// Anything may happen to the file but a panic, a long loop, or a divergence in what was checked.
#[test]
fn survives_mutations() {
    let mut session = Session::new();
    let mut random = Random(33);
    session.drive(1300, &mut random);
    session.reload(OTHER_CAR, other_car());
    session.drive(900, &mut random);
    let file = session.finish();
    let mut opened = 0;
    for round in 0..4000 {
        let mut changed = file.clone();
        for _ in 0..1 + random.below(4) {
            // Mostly behind the header, since nothing opens with a changed one.
            let from = if random.below(10) == 0 { 0 } else { 600.min(changed.len()) };
            let at = from + random.below(changed.len() - from + 1);
            match random.below(6) {
                0 => changed.truncate(at),
                1 => changed.insert(at, random.next() as u8),
                2 if at < changed.len() => changed[at] = random.next() as u8,
                3 if at < changed.len() => changed[at] ^= 1 << random.below(8),
                4 => {
                    // A piece from elsewhere, with whole entries in it at times.
                    let start = random.below(file.len());
                    let end = (start + random.below(700)).min(file.len());
                    changed.splice(at..at, file[start..end].iter().copied());
                }
                _ => {
                    let end = (at + random.below(700)).min(changed.len());
                    changed.drain(at..end);
                }
            }
        }
        if let Ok(recording) = Recording::open(changed) {
            opened += 1;
            assert!(recording.ticks() <= 1000 * (1 + recording.len() as u64 / 20));
            if round % 40 == 0 {
                let checked = recording.checked_ticks();
                if let Ok(mut player) =
                    Player::new(recording, vec![(CAR, car()), (OTHER_CAR, other_car())], TRACK, FLAT)
                {
                    while player.advance().is_some() {
                        assert!(player.ticks() > checked || player.divergence().is_none());
                    }
                }
            }
        }
    }
    assert!(opened > 2000);
}

/// A good header with made-up entries behind it.
fn with_entries(write: impl FnOnce(&mut Writer)) -> Recording {
    let header = Recorder::new(&header(), &sim::initial(&car())).flush();
    let mut writer = Writer::after(header);
    write(&mut writer);
    Recording::open(writer.finish()).unwrap()
}

#[test]
fn hostile_counts_ask_for_nothing() {
    for count in [0, 1001, 1 << 32, (1 << 32) + 5, u64::MAX] {
        let recording = with_entries(|to| {
            to.write_u8(5);
            to.write_short_u64(count);
            to.write_u64(0);
        });
        assert!(recording.ticks() == 0);
        assert!(matches!(recording.end(), End::Damaged { .. }));
    }
    // One tick too many before the check.
    let recording = with_entries(|to| {
        for count in [999, 2] {
            to.write_u8(5);
            to.write_short_u64(count);
        }
    });
    assert!(recording.ticks() == 0 && matches!(recording.end(), End::Damaged { .. }));
    // Ticks without the check that is due.
    let recording = with_entries(|to| {
        to.write_u8(5);
        to.write_short_u64(1000);
        to.write_u8(128);
    });
    assert!(recording.ticks() == 0 && matches!(recording.end(), End::Damaged { .. }));
    // A check that isn't due.
    let recording = with_entries(|to| {
        to.write_u8(1);
        to.write_u64(0);
        to.write_u64(0);
    });
    assert!(recording.ticks() == 0 && matches!(recording.end(), End::Damaged { .. }));
    // A shift counter that doesn't fit.
    let recording = with_entries(|to| {
        to.write_u8(128 + 8);
        to.write_short_u64(1 << 32);
        to.write_short_u64(0);
    });
    assert!(recording.ticks() == 0 && matches!(recording.end(), End::Damaged { .. }));
    // Kinds of entries that there aren't.
    for kind in (6..128).chain(144..=255) {
        let recording = with_entries(|to| to.write_u8(kind));
        assert!(matches!(recording.end(), End::Damaged { .. }));
    }
}

/// The checksum isn't secret, so a forged file may say anything, and it still only plays.
#[test]
fn a_forged_state_does_no_harm() {
    let mut random = Random(77);
    let state = sim::initial(&car());
    for _ in 0..300 {
        let mut recorder = Recorder::new(&header(), &state);
        let mut wild = state;
        let mut number = || f64::from_bits(random.next());
        wild.chassis.position = vec3(number(), number(), number());
        wild.powertrain.wheel_spin = [number(), 1e308, -1e308, f64::NAN];
        wild.powertrain.gear = random.next() as i32;
        wild.powertrain.next_gear = random.next() as i32;
        wild.powertrain.queued_shift = random.next() as i32;
        recorder.jump(Jump::Reset, &wild);
        let mut calm = state;
        calm.powertrain.gear = random.next() as i32;
        calm.powertrain.next_gear = random.next() as i32;
        calm.powertrain.queued_shift = random.next() as i32;
        for from in [wild, calm] {
            recorder.jump(Jump::Recovery, &from);
            for _ in 0..20 {
                recorder.tick(&ControlInput { throttle: 1.0, ..ControlInput::NONE }, &from);
            }
        }
        let mut player = player(Recording::open(recorder.finish()).unwrap());
        while player.advance().is_some() {}
        assert!(player.ticks() == 40);
    }
}

#[test]
fn other_formats_are_refused() {
    let file = Recorder::new(&header(), &sim::initial(&car())).finish();
    let with = |at: usize, byte: u8| {
        let mut changed = file.clone();
        changed[at] = byte;
        Recording::open(changed).err().unwrap()
    };
    assert!(with(0, b'X') == OpenError::NotARecording);
    assert!(with(4, 2) == OpenError::OtherVersion(2));
    assert!(with(5, 1) == OpenError::OtherVersion(257));
    // The description of the fields, the hashes, and the length and the letters of the program's name.
    assert!(with(6, file[6] ^ 1) == OpenError::OtherFields);
    assert!(with(14, file[14] ^ 1) == OpenError::Damaged);
    assert!(with(22, file[22] ^ 1) == OpenError::Damaged);
    assert!(with(30, 255) == OpenError::Damaged);
    assert!(with(33, 255) == OpenError::Damaged);
    assert!(with(34, 0xff) == OpenError::Damaged);
    assert!(Recording::open(Vec::new()).err() == Some(OpenError::NotARecording));
    // Something after the end.
    let mut longer = file.clone();
    longer.push(0);
    let recording = Recording::open(longer).unwrap();
    assert!(recording.end() == End::Damaged { at: file.len() } && recording.len() == file.len());
}
