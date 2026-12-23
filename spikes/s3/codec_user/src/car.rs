//! A small struct that goes to bytes and back through the proved codec. This is ordinary dialect code, as the snapshot
//! mapping will be: it has no contract and the crate has no proof of its own.

use codec::{Reader, Writer};

/// The file starts with "TRBK".
pub const MAGIC: u32 = 0x4b42_5254;
pub const VERSION: u16 = 1;
pub const MAX_NAME: u32 = 32;
/// The reader refuses more, so a file can't ask for much memory.
pub const MAX_WHEELS: u32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub tick: u64,
    pub name: Vec<u8>,
    pub position: [f64; 3],
    pub throttle: f32,
    pub gear: i32,
    pub fuel_grams: i64,
    pub on_track: bool,
    pub wheels: Vec<f32>,
    pub laps: u16,
    pub sector: u8,
}

/// Gives `None` if the name or the wheels are over their limits.
pub fn encode(car: &Car) -> Option<Vec<u8>> {
    if car.wheels.len() > MAX_WHEELS as usize {
        return None;
    }
    let mut writer = Writer::new();
    writer.write_header(MAGIC, VERSION);
    writer.write_u64(car.tick);
    writer.write_bytes(&car.name, MAX_NAME)?;
    for axis in car.position {
        writer.write_f64(axis);
    }
    writer.write_f32(car.throttle);
    writer.write_i32(car.gear);
    writer.write_i64(car.fuel_grams);
    writer.write_bool(car.on_track);
    writer.write_u32(car.wheels.len() as u32);
    for speed in &car.wheels {
        writer.write_f32(*speed);
    }
    writer.write_u16(car.laps);
    writer.write_u8(car.sector);
    Some(writer.finish())
}

/// Gives `None` for anything that `encode` doesn't produce.
pub fn decode(bytes: &[u8]) -> Option<Car> {
    let mut reader = Reader::new(bytes);
    if reader.read_header(MAGIC)? != VERSION {
        return None;
    }
    let tick = reader.read_u64()?;
    let name = reader.read_bytes(MAX_NAME)?.to_vec();
    let position = [reader.read_f64()?, reader.read_f64()?, reader.read_f64()?];
    let throttle = reader.read_f32()?;
    let gear = reader.read_i32()?;
    let fuel_grams = reader.read_i64()?;
    let on_track = reader.read_bool()?;
    let count = reader.read_u32()?;
    if count > MAX_WHEELS {
        return None;
    }
    let mut wheels = Vec::new();
    for _ in 0..count {
        wheels.push(reader.read_f32()?);
    }
    let laps = reader.read_u16()?;
    let sector = reader.read_u8()?;
    reader.finish()?;
    Some(Car { tick, name, position, throttle, gear, fuel_grams, on_track, wheels, laps, sector })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Car {
        Car {
            tick: 123_456_789_012,
            name: b"Kestrel".to_vec(),
            position: [12.5, -0.25, 1e-300],
            throttle: 0.75,
            gear: -1,
            fuel_grams: 31_500,
            on_track: true,
            wheels: vec![88.5, 88.25, 90.0, 91.0],
            laps: 3,
            sector: 2,
        }
    }

    #[test]
    fn comes_back() {
        let bytes = encode(&car()).unwrap();
        assert!(bytes.len() == 6 + 8 + 11 + 24 + 4 + 4 + 8 + 1 + 20 + 2 + 1);
        assert!(decode(&bytes).unwrap() == car());
    }

    #[test]
    fn refuses_what_is_over_a_limit() {
        let mut long = car();
        long.name = vec![b'x'; 33];
        assert!(encode(&long).is_none());
        let mut many = car();
        many.wheels = vec![1.0; 9];
        assert!(encode(&many).is_none());
    }

    #[test]
    fn refuses_each_shorter_or_longer_file() {
        let mut bytes = encode(&car()).unwrap();
        for len in 0..bytes.len() {
            assert!(decode(&bytes[..len]).is_none());
        }
        bytes.push(0);
        assert!(decode(&bytes).is_none());
    }

    /// Changing any byte gives another car or `None`, and never the same car, since each has one encoding.
    #[test]
    fn notices_each_changed_byte() {
        let bytes = encode(&car()).unwrap();
        let mut refused = 0;
        for at in 0..bytes.len() {
            for change in 1..=255u8 {
                let mut changed = bytes.clone();
                changed[at] ^= change;
                match decode(&changed) {
                    Some(other) => assert!(other != car() && encode(&other).unwrap() == changed),
                    None => refused += 1,
                }
            }
        }
        // At least any change to the header, and all but one to the flag.
        assert!(refused >= 6 * 255 + 254);
    }
}
