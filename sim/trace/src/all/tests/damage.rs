//! Files, also those that a disk or a person changed, and those of other versions.

use codec::Writer;
use std::sync::Arc;

use super::super::block::{Block, Rows, Table};
use super::*;
use file::{read, read_head, write, FileError};

const HEAD: &str = "[lap]\ntime = 115.604\n";

#[test]
fn a_file_has_the_same_path() {
    let path = path(0, 20_000);
    let bytes = write(HEAD, &path).unwrap();
    let (head, again) = read(&bytes).unwrap();
    assert!(head == HEAD && read_head(&bytes).unwrap() == HEAD);
    assert!(again.blocks == path.blocks);
    assert!(write(HEAD, &again).unwrap() == bytes);
    assert!(read_head(&bytes[..file::HEAD_ROOM]).unwrap() == HEAD);
}

#[test]
fn a_head_fits_or_is_refused() {
    let path = path(0, 100);
    let longest = "x".repeat(file::HEAD_ROOM - 18);
    let bytes = write(&longest, &path).unwrap();
    assert!(read_head(&bytes[..file::HEAD_ROOM]).unwrap() == longest);
    assert!(write(&format!("{longest}x"), &path).is_none());
}

#[test]
fn a_cut_or_changed_file_is_noticed() {
    let bytes = write(HEAD, &path(0, 3000)).unwrap();
    for length in 0..bytes.len() {
        let wanted = if length < 6 { FileError::Other } else { FileError::Damaged };
        assert!(read(&bytes[..length]).err() == Some(wanted));
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(read(&longer).err() == Some(FileError::Damaged));
    let mut random = Random(9);
    for _ in 0..2000 {
        let mut changed = bytes.clone();
        let at = random.below(changed.len());
        changed[at] ^= 1 + random.below(255) as u8;
        assert!(read(&changed).is_err());
    }
    let mut newer = bytes.clone();
    newer[4] = 2;
    assert!(read(&newer).err() == Some(FileError::OtherVersion(2)));
    assert!(read_head(&newer).err() == Some(FileError::OtherVersion(2)));
}

/// Somebody who puts the right checksum under wrong bytes gets no path or a harmless one, and never a panic.
#[test]
fn changed_files_with_a_good_checksum_never_panic() {
    let bytes = write("", &path(0, 1200)).unwrap();
    let mut random = Random(77);
    for round in 0..3000 {
        let mut changed = bytes[..bytes.len() - 8].to_vec();
        // The first part is the head, with a checksum of its own.
        for _ in 0..1 + round % 3 {
            let at = 18 + random.below(changed.len() - 18);
            changed[at] = random.below(256) as u8;
        }
        if round % 5 == 0 {
            let length = 18 + random.below(changed.len() - 18);
            changed.truncate(length);
        }
        let sum = sum_of(&changed);
        let mut to = Writer::after(changed);
        to.write_u64(sum);
        if let Ok((_, path)) = read(&to.finish()) {
            let (start, end) = (path.start(), path.end());
            let mut view = View::new(path);
            for i in 0..20 {
                let sample = view.at(start as f64 + (end - start) as f64 * i as f64 / 19.0);
                assert!(sample.snapshot.body.position.is_finite() && sample.snapshot.body.orientation.is_finite());
            }
        }
    }
}

fn sum_of(bytes: &[u8]) -> u64 {
    let mut value: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        value = (value ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    value
}

#[test]
fn random_bytes_are_no_path() {
    let mut random = Random(3);
    for _ in 0..500 {
        let bytes: Vec<u8> = (0..random.below(400)).map(|_| random.below(256) as u8).collect();
        assert!(read(&bytes).is_err() && read_head(&bytes).is_err());
    }
}

/// A file of an older version lacks a channel, and one of a newer version has one that nobody here knows.
#[test]
fn other_channels_are_no_harm() {
    let mut rows = Rows::new();
    for i in 0..30 {
        rows.push(&car(20 * i));
    }
    let mut own = Table::own();
    let engine = own.names.iter().position(|name| name == "engine_speed").unwrap();
    own.names[engine] = String::from("wheel0.temperature");
    let table = Table::of(own.names, own.steps).unwrap();
    let path = Path { table: Arc::new(table), blocks: vec![Arc::new(Block::of(&rows, false))] };
    let (_, path) = read(&write("", &path).unwrap()).unwrap();
    let mut view = View::new(path);
    for time in 0..580 {
        let sample = view.at(time as f64);
        assert!(sample.snapshot.engine_speed == 0.0);
        let position = car(time).snapshot.body.position;
        assert!((sample.snapshot.body.position - position).length() < 2e-4);
        assert!(sample.snapshot.gear == 1);
    }
}

#[test]
fn there_is_no_path_without_a_place() {
    let mut own = Table::own();
    let place = own.names.iter().position(|name| name == "body.position.y").unwrap();
    own.names[place] = String::from("something else");
    assert!(Table::of(own.names, own.steps).is_none());
}

/// Numbers that are none, or far too large, are held to their ranges before they are stored.
#[test]
fn bad_numbers_are_held() {
    let mut recorder = Recorder::new();
    let mut sample = car(0);
    sample.snapshot.body.position = vec3(f64::NAN, f64::INFINITY, 1e300);
    sample.snapshot.body.orientation = Quat { w: f64::NAN, x: 0.0, y: 0.0, z: 0.0 };
    sample.snapshot.engine_speed = -1e300;
    sample.snapshot.tick = u64::MAX;
    recorder.push(&sample, false);
    let seen = View::new(recorder.path().unwrap()).at(0.0).snapshot;
    assert!(seen.body.position == vec3(0.0, 0.0, 1e6));
    assert!(seen.body.orientation == IDENTITY && seen.engine_speed == 0.0);
}

/// What no writer writes, in a file whose checksums are right.
#[test]
fn blocks_that_make_no_sense_are_refused() {
    let table = Table::own();
    let mut rows = Rows::new();
    for i in 0..10 {
        rows.push(&car(20 * i));
    }
    let good = Block::of(&rows, false);
    assert!(good.samples(&table, 0).is_some());
    assert!(Block { end: 181, ..good.clone() }.samples(&table, 0).is_none());
    assert!(Block { count: 0, ..good.clone() }.samples(&table, 0).is_none());
    assert!(Block { count: 9, ..good.clone() }.samples(&table, 0).is_none());
    assert!(Block { count: 60_000, ..good.clone() }.samples(&table, 0).is_none());
    // Two samples of the same time.
    let mut still = good.clone();
    still.bytes[0] = 0;
    still.end = 160;
    assert!(still.samples(&table, 0).is_none());
    // Its first number goes on for longer than the block.
    let mut longer = good.clone();
    longer.bytes.push(0);
    assert!(longer.samples(&table, 0).is_none());

    let path = |blocks: Vec<Block>| Path {
        table: Arc::new(table.clone()),
        blocks: blocks.into_iter().map(Arc::new).collect(),
    };
    let later = |start: u64, is_break: bool| Block { start, end: start + 180, is_break, ..good.clone() };
    let is_read = |blocks: Vec<Block>| read(&write("", &path(blocks)).unwrap()).is_ok();
    assert!(is_read(vec![good.clone(), later(180, false), later(5000, true)]));
    assert!(!is_read(vec![good.clone(), later(200, false)]));
    assert!(!is_read(vec![good.clone(), later(100, true)]));
    assert!(!is_read(vec![good.clone(), later(8_000_000, true)]));
    assert!(!is_read(Vec::new()));

    let bytes = write("", &path(vec![good])).unwrap();
    let mut trailing = bytes[..bytes.len() - 8].to_vec();
    trailing.push(0);
    let sum = sum_of(&trailing);
    let mut to = Writer::after(trailing);
    to.write_u64(sum);
    assert!(read(&to.finish()).err() == Some(FileError::Damaged));
}
