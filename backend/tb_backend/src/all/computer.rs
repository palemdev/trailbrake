//! What the computer is made of, and its clipboard.

use super::{done, ffi, Backend, Error};

const CARD_BYTES: usize = 256;
const PROCESSOR_BYTES: usize = 64;

/// `TbComputer`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RawComputer {
    pub card_length: u32,
    pub driver_length: u32,
    pub processor_length: u32,
    pub threads: u32,
    pub memory_mb: u32,
    pub card: [u8; CARD_BYTES],
    pub driver: [u8; CARD_BYTES],
    pub processor: [u8; PROCESSOR_BYTES],
}

/// As its parts name themselves, in printable ASCII. A name is empty, and a number 0, if it isn't known.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Computer {
    pub card: String,
    /// With its version.
    pub driver: String,
    pub processor: String,
    /// That the processor runs at once.
    pub threads: u32,
    /// In MB, without the graphics card's.
    pub memory: u32,
}

impl Backend {
    pub fn computer(&self) -> Result<Computer, Error> {
        let mut raw = RawComputer {
            card_length: 0,
            driver_length: 0,
            processor_length: 0,
            threads: 0,
            memory_mb: 0,
            card: [0; CARD_BYTES],
            driver: [0; CARD_BYTES],
            processor: [0; PROCESSOR_BYTES],
        };
        done(ffi::tb_computer(&mut raw))?;
        Ok(Computer {
            card: printable(&raw.card, raw.card_length),
            driver: printable(&raw.driver, raw.driver_length),
            processor: printable(&raw.processor, raw.processor_length),
            threads: raw.threads,
            memory: raw.memory_mb,
        })
    }

    /// Puts the text into the system's clipboard. A `Limit` error means that it has more than 4096 bytes.
    pub fn copy_text(&mut self, text: &str) -> Result<(), Error> {
        done(ffi::tb_copy_text(text.as_bytes()))
    }
}

fn printable(bytes: &[u8], length: u32) -> String {
    let mut text = String::new();
    for i in 0..(length as usize).min(bytes.len()) {
        text.push(if (0x20..0x7f).contains(&bytes[i]) { bytes[i] as char } else { '?' });
    }
    text
}
