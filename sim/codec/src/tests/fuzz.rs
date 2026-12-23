//! Checks that use no contract: known bytes, hostile bytes, and random ones beside a second decoder.

use super::{Field, round_trips};
use crate::{Reader, Writer};

/// Xorshift, so that each run is the same.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: u64) -> u64 {
        (self.next() >> 8) % end
    }

    /// Often small, all ones, or a float's special pattern, since those are where mistakes show.
    fn word(&mut self) -> u64 {
        match self.below(8) {
            0 => self.below(4),
            1 => u64::MAX,
            2 => 1 << 63,
            3 => 0x7ff0_0000_0000_0001,
            4 => 0x7fa0_0001,
            5 => 0xffff_ffff_ffc0_1234,
            _ => self.next(),
        }
    }

    fn bytes(&mut self, most: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        for _ in 0..self.below(most + 1) {
            // Many small bytes, so that lengths and flags are often right.
            let byte = if self.below(3) == 0 { self.next() as u8 } else { self.below(4) as u8 };
            bytes.push(byte);
        }
        bytes
    }

    fn field(&mut self) -> Field {
        let word = self.word();
        match self.below(12) {
            0 => Field::Header(word as u32, self.next() as u16),
            1 => Field::U8(word as u8),
            2 => Field::U16(word as u16),
            3 => Field::U32(word as u32),
            4 => Field::U64(word),
            5 => Field::I32(word as i32),
            6 => Field::I64(word as i64),
            7 => Field::Bool(word % 2 == 1),
            8 => Field::F32(f32::from_bits(word as u32)),
            9 => Field::F64(f64::from_bits(word)),
            10 => Field::ShortU64(word >> self.below(64)),
            _ => Field::Bytes(self.bytes(20), self.below(24) as u32),
        }
    }
}

/// The number in the first `count` bytes of `bytes` from `at`, written without the library or the codec.
fn number(bytes: &[u8], at: usize, count: usize) -> Option<u64> {
    if bytes.len() - at < count {
        return None;
    }
    let mut value = 0u64;
    for i in 0..count {
        value |= (bytes[at + i] as u64) << (8 * i);
    }
    Some(value)
}

/// The short number at `at` and its bytes. `None` if it is cut off, too large, or longer than it has to be.
fn short_number(bytes: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut value = 0u128;
    let mut used = 0;
    loop {
        let byte = number(bytes, at + used, 1)?;
        value |= ((byte & 127) as u128) << (7 * used);
        used += 1;
        if byte < 128 {
            let is_shortest = byte > 0 || used == 1;
            return if is_shortest && value <= u64::MAX as u128 { Some((value as u64, used)) } else { None };
        }
        if used == 10 {
            return None;
        }
    }
}

#[test]
fn random_sequences_come_back() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for _ in 0..5000 {
        let mut fields = Vec::new();
        for _ in 0..random.below(12) {
            fields.push(random.field());
        }
        let rest = random.bytes(9);
        assert!(round_trips(&fields, &rest));
    }
}

#[test]
fn known_bytes() {
    let mut writer = Writer::new();
    writer.write_header(0x4b42_5254, 0x0102);
    writer.write_u8(0xab);
    writer.write_u16(0x1234);
    writer.write_u32(0x1234_5678);
    writer.write_u64(0x0123_4567_89ab_cdef);
    writer.write_short_u64(127);
    writer.write_short_u64(300);
    writer.write_i32(-2);
    writer.write_i64(i64::MIN);
    writer.write_bool(true);
    writer.write_bool(false);
    writer.write_f32(1.0);
    writer.write_f64(-2.0);
    assert!(writer.write_bytes(b"abc", 3).is_some());
    assert!(writer.write_bytes(b"abcd", 3).is_none());
    let expected = [
        0x54, 0x52, 0x42, 0x4b, 0x02, 0x01, // The header, whose magic reads "TRBK"
        0xab, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12, // u8, u16, u32
        0xef, 0xcd, 0xab, 0x89, 0x67, 0x45, 0x23, 0x01, // u64
        0x7f, 0xac, 0x02, // Short numbers: 300 is 2 * 128 + 44
        0xfe, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0x80, // i32, i64
        1, 0, 0, 0, 0x80, 0x3f, 0, 0, 0, 0, 0, 0, 0, 0xc0, // The flags, f32, f64
        3, 0, 0, 0, b'a', b'b', b'c',
    ];
    let bytes = writer.finish();
    assert!(bytes.as_slice() == &expected[..]);
}

#[test]
fn nan_payloads_survive() {
    for bits in [0x7ff0_0000_0000_0001, 0xfff8_dead_beef_0001, 0x7fff_ffff_ffff_ffffu64] {
        let mut writer = Writer::new();
        writer.write_f64(f64::from_bits(bits));
        writer.write_f32(f32::from_bits((bits >> 32) as u32));
        let bytes = writer.finish();
        let mut reader = Reader::new(&bytes);
        assert!(reader.read_f64().unwrap().to_bits() == bits);
        assert!(reader.read_f32().unwrap().to_bits() == (bits >> 32) as u32);
        assert!(reader.finish().is_some());
    }
}

#[test]
fn malformed_input_gives_none() {
    for byte in 2..=255u8 {
        assert!(Reader::new(&[byte]).read_bool().is_none());
    }
    // A length of 4 GB with nothing behind it, one just over the limit, and one that the buffer cuts short.
    assert!(Reader::new(&[255, 255, 255, 255]).read_bytes(u32::MAX).is_none());
    assert!(Reader::new(&[3, 0, 0, 0, 7, 8, 9]).read_bytes(2).is_none());
    assert!(Reader::new(&[3, 0, 0, 0, 7, 8]).read_bytes(9).is_none());
    assert!(Reader::new(&[3, 0, 0, 0, 7, 8, 9]).read_bytes(3).unwrap() == &[7, 8, 9]);
    // 0 and 1 with a byte that isn't needed, a number that stops too early, 2^64, and one that never stops.
    assert!(Reader::new(&[0x80, 0]).read_short_u64().is_none());
    assert!(Reader::new(&[0x81, 0]).read_short_u64().is_none());
    assert!(Reader::new(&[0x80]).read_short_u64().is_none());
    assert!(Reader::new(&[]).read_short_u64().is_none());
    assert!(Reader::new(&[128, 128, 128, 128, 128, 128, 128, 128, 128, 2]).read_short_u64().is_none());
    assert!(Reader::new(&[255; 40]).read_short_u64().is_none());
    assert!(Reader::new(&[255, 255, 255, 255, 255, 255, 255, 255, 255, 1]).read_short_u64() == Some(u64::MAX));
    // Another magic number, and a version that is cut short.
    assert!(Reader::new(&[1, 0, 0, 0, 5, 0]).read_header(2).is_none());
    assert!(Reader::new(&[1, 0, 0, 0, 5]).read_header(1).is_none());
    assert!(Reader::new(&[0]).finish().is_none());
}

/// Every operation, on random bytes, agrees with plain code on the value, the bytes used, and what is refused.
#[test]
fn random_bytes_agree_with_a_second_decoder() {
    let mut random = Random(0x0123_4567_89ab_cdef);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..20000 {
        let bytes = random.bytes(40);
        let mut reader = Reader::new(&bytes);
        let mut at = 0;
        for _ in 0..8 {
            let mut writer = Writer::new();
            let (limit, magic) = (random.below(6) as u32, random.below(4) as u32);
            // How many bytes the value takes by the second decoder, and whether the codec gave the same value.
            let (expected, same) = match random.below(12) {
                0 => {
                    let read = reader.read_u8();
                    read.inspect(|it| writer.write_u8(*it));
                    (number(&bytes, at, 1).map(|_| 1), read.map(|it| it as u64) == number(&bytes, at, 1))
                }
                1 => {
                    let read = reader.read_u16();
                    read.inspect(|it| writer.write_u16(*it));
                    (number(&bytes, at, 2).map(|_| 2), read.map(|it| it as u64) == number(&bytes, at, 2))
                }
                2 => {
                    let read = reader.read_u32();
                    read.inspect(|it| writer.write_u32(*it));
                    (number(&bytes, at, 4).map(|_| 4), read.map(|it| it as u64) == number(&bytes, at, 4))
                }
                3 => {
                    let read = reader.read_u64();
                    read.inspect(|it| writer.write_u64(*it));
                    (number(&bytes, at, 8).map(|_| 8), read == number(&bytes, at, 8))
                }
                4 => {
                    let read = reader.read_i32();
                    read.inspect(|it| writer.write_i32(*it));
                    (number(&bytes, at, 4).map(|_| 4), read.map(|it| it as u32 as u64) == number(&bytes, at, 4))
                }
                5 => {
                    let read = reader.read_i64();
                    read.inspect(|it| writer.write_i64(*it));
                    (number(&bytes, at, 8).map(|_| 8), read.map(|it| it as u64) == number(&bytes, at, 8))
                }
                6 => {
                    let read = reader.read_bool();
                    read.inspect(|it| writer.write_bool(*it));
                    let flag = number(&bytes, at, 1).filter(|it| *it < 2);
                    (flag.map(|_| 1), read.map(|it| it as u64) == flag)
                }
                7 => {
                    let read = reader.read_f32();
                    read.inspect(|it| writer.write_f32(*it));
                    (number(&bytes, at, 4).map(|_| 4), read.map(|it| it.to_bits() as u64) == number(&bytes, at, 4))
                }
                8 => {
                    let read = reader.read_f64();
                    read.inspect(|it| writer.write_f64(*it));
                    (number(&bytes, at, 8).map(|_| 8), read.map(|it| it.to_bits()) == number(&bytes, at, 8))
                }
                9 => {
                    let read = reader.read_header(magic);
                    read.inspect(|it| writer.write_header(magic, *it));
                    let found = number(&bytes, at, 6).filter(|it| *it as u32 == magic);
                    (found.map(|_| 6), read.map(|it| it as u64) == found.map(|it| it >> 32))
                }
                10 => {
                    let read = reader.read_short_u64();
                    read.inspect(|it| writer.write_short_u64(*it));
                    let found = short_number(&bytes, at);
                    (found.map(|it| it.1), read == found.map(|it| it.0))
                }
                _ => {
                    let read = reader.read_bytes(limit);
                    let len = number(&bytes, at, 4).filter(|it| *it <= limit as u64).map(|it| it as usize);
                    let whole = len.filter(|it| bytes.len() - at - 4 >= *it);
                    let mut same = read.is_some() == whole.is_some();
                    if let (Some(read), Some(len)) = (read, whole) {
                        assert!(writer.write_bytes(read, limit).is_some());
                        same = read == &bytes[at + 4..at + 4 + len];
                    }
                    (whole.map(|len| 4 + len), same)
                }
            };
            assert!(same);
            // What was accepted is written back as the same bytes. What was refused is still there.
            let used = expected.unwrap_or(0);
            let again = writer.finish();
            assert!(again.as_slice() == &bytes[at..at + used]);
            at += used;
            assert!(reader.remaining() == bytes.len() - at);
            if expected.is_some() {
                accepted += 1;
            } else {
                refused += 1;
            }
        }
        assert!(reader.finish().is_some() == (at == bytes.len()));
    }
    assert!(accepted > 10000 && refused > 10000);
}
