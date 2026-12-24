//! Files that a crash cut off, that a disk or a person changed, and that somebody made up.

use super::*;
use replay::parts::Checksum;

fn start() -> usize {
    Recorder::new(&header()).flush().len()
}

/// Each length of the file is readable, and has all ticks that were written whole.
#[test]
fn a_cut_loses_only_what_follows() {
    let made = record(3_700);
    let (bytes, start, circuit) = (made.bytes(), start(), circuit());
    for length in (0..start).step_by(41).chain([5, 6, start - 1]) {
        let error = Recording::open(bytes[..length].to_vec()).err();
        assert!(error == Some(if length < 6 { OpenError::NotARace } else { OpenError::TooShort }), "{length}");
    }
    let mut last = 0;
    let mut whole = 0;
    let mut ends = Vec::new();
    for (block, ticks) in &made.blocks {
        whole += block.len();
        ends.push((whole, *ticks));
    }
    for length in start..bytes.len() {
        let recording = Recording::open(bytes[..length].to_vec()).unwrap();
        assert!(recording.end() == End::Cut);
        assert!(recording.ticks() >= last && recording.len() <= length && length - recording.len() < 200);
        assert!(recording.ticks() - recording.checked_ticks() <= 1000);
        last = recording.ticks();
        if let Some((_, ticks)) = ends.iter().find(|end| end.0 == length) {
            assert!(last == *ticks && recording.len() == length);
        }
        if length % 1_499 == 0 {
            play(recording, &circuit, &made.hashes);
        }
    }
}

/// A changed byte is always noticed in a finished file, and the seconds before it still play.
#[test]
fn a_changed_byte_is_noticed() {
    let made = record(3_700);
    let (bytes, start, circuit) = (made.bytes(), start(), circuit());
    let mut dice = Dice::new(21);
    for round in 0..3_000 {
        let mut changed = bytes.clone();
        let end = if round < 500 { start } else { bytes.len() };
        let at = dice.below(end as u64) as usize;
        changed[at] ^= 1 + dice.below(255) as u8;
        let Ok(recording) = Recording::open(changed) else {
            assert!(at < start);
            continue;
        };
        assert!(at >= start && recording.end() != End::Finished && recording.checked_ticks() < 3_700);
        if let End::Damaged { at: noticed } = recording.end() {
            assert!(recording.ticks() == recording.checked_ticks() && recording.len() <= at && noticed + 200 > at);
        }
        if round % 200 == 0 {
            play(recording, &circuit, &made.hashes);
        }
    }
}

/// Entries that nobody recorded, but whose checksums are right as far as they have any. Whatever opens also plays.
#[test]
fn made_up_entries_dont_panic() {
    let circuit = circuit();
    let mut dice = Dice::new(5);
    let mut played = 0;
    for round in 0..4_000 {
        let mut bytes = Recorder::new(&header()).flush();
        for _ in 0..dice.below(40) {
            match dice.below(6) {
                0 => bytes.extend([2, 128 + dice.below(128) as u8, 1 + dice.below(8) as u8]),
                1 => bytes.extend([3, dice.below(3) as u8, dice.below(4) as u8]),
                2 => bytes.extend([128, 128]),
                3 => bytes.extend([129, dice.number() as u8 & 127, 130, dice.number() as u8 & 127]),
                4 => bytes.extend([128 + dice.below(64) as u8, dice.number() as u8, dice.number() as u8]),
                _ => bytes.push(dice.number() as u8),
            }
        }
        if dice.below(2) == 0 {
            bytes.push(0);
            bytes.extend(dice.number().to_le_bytes());
            let mut checksum = Checksum::new();
            checksum.add(&bytes);
            bytes.extend(checksum.value().to_le_bytes());
        }
        let recording = Recording::open(bytes).unwrap();
        if round % 40 == 0 {
            let ticks = recording.ticks();
            let mut player = Player::new(recording, &files(), &circuit).unwrap();
            while player.advance() {}
            assert!(player.ticks() == ticks);
            played += ticks;
        }
    }
    assert!(played > 1_000, "{played}");
}

/// Headers with any bytes changed and the checksum set right, and mere noise.
#[test]
fn made_up_headers_dont_panic() {
    let header = Recorder::new(&header()).flush();
    let circuit = circuit();
    let mut dice = Dice::new(8);
    let mut opened = 0;
    for round in 0..3_000 {
        let mut bytes = header.clone();
        // Half of them after the car's file, where the race is.
        let from = if round % 2 == 0 { 0 } else { bytes.len() - 90 };
        for _ in 0..1 + dice.below(3) {
            let at = from + dice.below((bytes.len() - 8 - from) as u64) as usize;
            bytes[at] = dice.number() as u8;
        }
        let end = bytes.len() - 8;
        let mut checksum = Checksum::new();
        checksum.add(&bytes[..end]);
        bytes[end..].copy_from_slice(&checksum.value().to_le_bytes());
        if let Ok(recording) = Recording::open(bytes) {
            opened += 1;
            if opened % 10 == 0 {
                if let Ok(mut player) = Player::new(recording, &files(), &circuit) {
                    assert!(!player.advance());
                }
            }
        }
        let noise: Vec<u8> = (0..dice.below(200)).map(|_| dice.number() as u8).collect();
        assert!(Recording::open(noise).err() == Some(OpenError::NotARace));
    }
    assert!(opened > 50, "{opened}");
}

/// What no recorder writes, one by one. The bytes come after the header.
#[test]
fn entries_have_to_make_sense() {
    let open = |entries: &[u8]| {
        let mut bytes = Recorder::new(&header()).flush();
        bytes.extend(entries);
        let recording = Recording::open(bytes).unwrap();
        (recording.end(), recording.ticks(), recording.len())
    };
    let start = start();
    let damaged = |at: usize| (End::Damaged { at: start + at }, 0, start);
    assert!(open(&[]) == (End::Cut, 0, start));
    // A wish without its tick doesn't count, and two people may have one each.
    assert!(open(&[3, 0, 1]) == (End::Cut, 0, start));
    assert!(open(&[3, 0, 1, 3, 1, 2, 2, 5]) == (End::Cut, 5, start + 8));
    assert!(open(&[3, 0, 1, 3, 0, 1]) == damaged(3));
    assert!(open(&[3, 2, 1]) == damaged(0) && open(&[3, 0, 3]) == damaged(0) && open(&[3, 0, 0]) == damaged(0));
    // Neither an end nor a check may follow a wish, and a check only 1000 ticks.
    let sums = [0; 16];
    let with_sums = |entries: &[u8]| [entries, &sums].concat();
    assert!(open(&with_sums(&[3, 0, 1, 0])) == damaged(3));
    assert!(open(&with_sums(&[2, 5, 1])) == damaged(2));
    assert!(open(&with_sums(&[2, 0xe7, 7, 3, 0, 1, 1])) == damaged(6));
    // No ticks, too many, and one that isn't a change.
    assert!(open(&[2, 0]) == damaged(0) && open(&[2, 0xe9, 7]) == damaged(0));
    assert!(open(&[128, 5]) == damaged(0) && open(&[200, 0, 0]) == damaged(0));
}

/// Neither do headers of races that can't be.
#[test]
fn headers_have_to_make_sense() {
    let open = |header: Header| Recording::open(Recorder::new(&header).flush()).err();
    for share in [0.0, -1.0, 2.1, f64::NAN, f64::INFINITY] {
        let places = vec![Place::Driver(share)];
        assert!(open(Header { places, grid: vec![0], ..header() }) == Some(OpenError::Damaged), "{share}");
    }
    let many = |count: usize| Header { places: vec![Place::Driver(0.9); count], grid: (0..count).collect(), ..header() };
    assert!(open(many(16)).is_none() && open(many(17)) == Some(OpenError::Damaged));
    for laps in [0, 101] {
        assert!(open(Header { laps, ..header() }) == Some(OpenError::Damaged));
    }
    assert!(open(Header { grid: vec![0; 6], ..header() }) == Some(OpenError::Damaged));
}

/// Each reason has its own error, and a finished file with more bytes behind it is damaged.
#[test]
fn it_says_what_is_wrong() {
    let bytes = record(1_200).bytes();
    let error = |at: usize| {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        Recording::open(changed).err()
    };
    assert!(error(0) == Some(OpenError::NotARace));
    assert!(error(4) == Some(OpenError::OtherVersion(0)));
    assert!(error(6) == Some(OpenError::OtherPhysics));
    assert!(error(14) == Some(OpenError::OtherRules));
    assert!(error(22) == Some(OpenError::Damaged));
    let mut longer = bytes.clone();
    longer.push(0);
    let recording = Recording::open(longer).unwrap();
    assert!(recording.end() == End::Damaged { at: bytes.len() } && recording.ticks() == 1_200);
}
