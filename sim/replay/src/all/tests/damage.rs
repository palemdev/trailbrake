//! Files that a crash cut off, that a disk or a person changed, and that somebody made up.

use codec::Writer;
use math::vec3;
use tb_types::ControlInput;

use super::*;

/// Plays all there is, and compares each tick that has a check behind it.
fn play(recording: Recording, session: &Session<Plane>) {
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

/// Bytes before the entries.
fn header_length() -> usize {
    Recorder::new(&header(), &sim::initial(&car())).flush().len()
}

/// No entry is longer than a reload.
fn longest_entry() -> usize {
    car_file().text().len() + 1000
}

/// Each length of the file is readable, and has all ticks that were written whole.
#[test]
fn a_cut_loses_only_what_follows() {
    let mut session = full_session();
    let file = session.finish();
    let (start, longest) = (header_length(), longest_entry());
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
        assert!(recording.ticks() >= last && recording.len() <= length && length - recording.len() < longest);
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
    let (start, longest) = (header_length(), longest_entry());
    let mut random = Random(21);
    for round in 0..3000 {
        let mut changed = file.clone();
        let at = if round < 1000 { random.below(start) } else { random.below(file.len()) };
        changed[at] ^= 1 + random.below(255) as u8;
        let Ok(recording) = Recording::open(changed) else {
            assert!(at < start);
            continue;
        };
        assert!(recording.end() != End::Finished);
        assert!(recording.checked_ticks() < session.hashes.len() as u64);
        if let End::Damaged { at: noticed } = recording.end() {
            assert!(recording.ticks() == recording.checked_ticks());
            assert!(recording.len() <= at && noticed + longest > at);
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
    session.reload(other_car_file());
    session.drive(900, &mut random);
    let file = session.finish();
    let start = header_length();
    let mut opened = 0;
    for round in 0..4000 {
        let mut changed = file.clone();
        for _ in 0..1 + random.below(4) {
            // Mostly behind the header, since nothing opens with a changed one.
            let from = if random.below(10) == 0 { 0 } else { start.min(changed.len()) };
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
                let mut player = player(recording);
                while player.advance().is_some() {
                    assert!(player.ticks() > checked || player.divergence().is_none());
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
    // Aids that there aren't.
    for aids in 4..=255 {
        let recording = with_entries(|to| {
            to.write_u8(128 + 16);
            to.write_u8(aids);
        });
        assert!(recording.ticks() == 0 && matches!(recording.end(), End::Damaged { .. }));
    }
    let recording = with_entries(|to| to.write_u8(128 + 16));
    assert!(recording.ticks() == 0 && recording.end() == End::Cut);
    // Kinds of entries that there aren't.
    for kind in (6..128).chain(160..=255) {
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
    assert!(with(4, 1) == OpenError::OtherVersion(1));
    assert!(with(5, 1) == OpenError::OtherVersion(261));
    // The physics of the wet are others, and there is no fourth weather.
    assert!(with(6, 2) == OpenError::OtherPhysics && with(6, 3) == OpenError::Damaged);
    assert!(with(7, file[7] ^ 1) == OpenError::OtherPhysics && with(15, file[15] ^ 1) == OpenError::OtherFields);
    // The car's hash, the highest byte of its text's length, its text, and what follows it: the track's hash and its
    // name's length, and the program's name with a letter that isn't UTF-8.
    let track = 35 + car_file().text().len();
    for at in [23, 34, 35, track, track + 8, track + 16] {
        assert!(with(at, 0xff) == OpenError::Damaged);
    }
    assert!(Recording::open(Vec::new()).err() == Some(OpenError::NotARecording));
    // Something after the end.
    let mut longer = file.clone();
    longer.push(0);
    let recording = Recording::open(longer).unwrap();
    assert!(recording.end() == End::Damaged { at: file.len() } && recording.len() == file.len());
}

/// Everything is right but the text. The checksum is too, as in a file from somebody who knows the format, or from a
/// program whose cars had other parts.
#[test]
fn a_car_that_cant_be_read_is_damage() {
    let state = sim::initial(&car());
    let text = car_file().text().replace("sprung_mass = 880", "sprung_mass = -1");
    let odd = [String::new(), String::from("not a car"), text, "[a]\n".repeat(2000), "a = b\n".repeat(2000)];
    for text in odd {
        let file = CarFile::new(&text).unwrap();
        let recorder = Recorder::new(&Header { car: file.clone(), ..header() }, &state);
        assert!(Recording::open(recorder.finish()).err() == Some(OpenError::Damaged));

        // In a reload, all that comes before the last check still plays.
        let mut session = Session::new();
        session.drive(1500, &mut Random(4));
        session.recorder.jump(Jump::Reload(file), &state);
        session.recorder.tick(&ControlInput::NONE, &state);
        let recording = Recording::open(session.finish()).unwrap();
        assert!(matches!(recording.end(), End::Damaged { .. }) && recording.ticks() == 1000);
        assert!(recording.reloads().next().is_none());
        play(recording, &session);
    }
}

#[test]
fn a_car_file_that_is_too_long_is_damage() {
    let text = "#".repeat(64 * 1024 + 1);
    let lines = "\n".repeat(2001);
    for text in [text, lines] {
        let recording = with_entries(|to| {
            to.write_u8(4);
            to.write_u64(0);
            to.write_u64(FileHash::of(text.as_bytes()).0);
            let _ = to.write_bytes(text.as_bytes(), u32::MAX);
        });
        assert!(matches!(recording.end(), End::Damaged { .. }));
    }
    // A length of 4 GB with nothing behind it.
    let recording = with_entries(|to| {
        to.write_u8(4);
        to.write_u64(0);
        to.write_u64(0);
        to.write_u32(u32::MAX);
    });
    assert!(matches!(recording.end(), End::Damaged { .. }));
}

/// A text that isn't what its hash says is damage, and with the right hash the same bytes are only cut off, since no
/// state follows.
#[test]
fn a_hash_must_be_that_of_the_text() {
    let file = car_file();
    for (hash, is_damage) in [(file.hash().0, false), (file.hash().0 ^ 1, true)] {
        let recording = with_entries(|to| {
            to.write_u8(4);
            to.write_u64(0);
            to.write_u64(hash);
            let _ = to.write_bytes(file.text().as_bytes(), u32::MAX);
        });
        assert!(matches!(recording.end(), End::Damaged { .. }) == is_damage);
    }
}
