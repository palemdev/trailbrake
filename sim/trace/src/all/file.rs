//! A path as a file, with a text at its head that says what it is.
//!
//! ```text
//! "TBTR"  version u16  head: Text  checksum u64
//! channels u16, for each: name: Text, step f64
//! blocks u32, for each: start u64, end u64, is_break, samples u16, bytes: length u32 and the bytes
//! checksum u64
//! ```
//!
//! A checksum is over all bytes before it. The first one makes it possible to read only the beginning of a file for
//! its head. `block.rs` has the rest.

use codec::{Reader, Writer};
use std::sync::Arc;

use super::block::{Block, Table, MOST_SAMPLES};
use super::Path;

/// The file starts with "TBTR", whose first letter is the lowest byte.
const MAGIC: u32 = 0x5254_4254;
/// Counts up when the format changes, other than by its channels.
const VERSION: u16 = 1;
/// So many bytes of a file are enough for `read_head`.
pub const HEAD_ROOM: usize = MOST_HEAD as usize + 18;
const MOST_HEAD: u32 = 16 * 1024 - 18;
const MOST_NAME: u32 = 64;
const MOST_CHANNELS: u16 = 256;
const MOST_BLOCKS: u32 = 100_000;
const MOST_BLOCK_BYTES: u32 = 4 << 20;
/// Two hours.
const MOST_TICKS: u64 = 7_200_000;

/// Why a file can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    /// It isn't a path.
    Other,
    /// It is one, in a version of the format that this program doesn't know.
    OtherVersion(u16),
    /// It is damaged, or no path that a car drove.
    Damaged,
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::Other => write!(f, "the file isn't a path"),
            FileError::OtherVersion(version) => {
                write!(f, "the path has version {version} of the format, and this program reads {VERSION}")
            }
            FileError::Damaged => write!(f, "the path is damaged"),
        }
    }
}

/// `None` if the head is longer than 16 KiB, about.
pub fn write(head: &str, path: &Path) -> Option<Vec<u8>> {
    let mut to = Writer::after(Vec::with_capacity(head.len() + path.size() + path.blocks.len() * 23 + 8192));
    to.write_header(MAGIC, VERSION);
    to.write_bytes(head.as_bytes(), MOST_HEAD)?;
    let mut to = with_checksum(to);
    to.write_u16(path.table.names.len() as u16);
    for (name, step) in path.table.names.iter().zip(&path.table.steps) {
        to.write_bytes(name.as_bytes(), MOST_NAME)?;
        to.write_f64(*step);
    }
    to.write_u32(path.blocks.len() as u32);
    for block in &path.blocks {
        to.write_u64(block.start);
        to.write_u64(block.end);
        to.write_bool(block.is_break);
        to.write_u16(block.count as u16);
        to.write_bytes(&block.bytes, MOST_BLOCK_BYTES)?;
    }
    Some(with_checksum(to).finish())
}

fn with_checksum(to: Writer) -> Writer {
    let bytes = to.finish();
    let checksum = checksum(&bytes);
    let mut to = Writer::after(bytes);
    to.write_u64(checksum);
    to
}

/// FNV-1a. It notices any change of a single byte.
fn checksum(bytes: &[u8]) -> u64 {
    let mut value: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        value = (value ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    value
}

/// Only the head. The first `HEAD_ROOM` bytes of a file are enough.
pub fn read_head(bytes: &[u8]) -> Result<String, FileError> {
    let mut from = Reader::new(bytes);
    let version = from.read_header(MAGIC).ok_or(FileError::Other)?;
    if version != VERSION {
        return Err(FileError::OtherVersion(version));
    }
    head(bytes, &mut from).ok_or(FileError::Damaged)
}

fn head(bytes: &[u8], from: &mut Reader<'_>) -> Option<String> {
    let text = String::from(std::str::from_utf8(from.read_bytes(MOST_HEAD)?).ok()?);
    let end = bytes.len() - from.remaining();
    if from.read_u64()? == checksum(&bytes[..end]) { Some(text) } else { None }
}

/// Takes any bytes. What it gives was looked through, so reading a moment can't fail later. This takes some
/// milliseconds for a lap.
pub fn read(bytes: &[u8]) -> Result<(String, Path), FileError> {
    let mut from = Reader::new(bytes);
    let version = from.read_header(MAGIC).ok_or(FileError::Other)?;
    if version != VERSION {
        return Err(FileError::OtherVersion(version));
    }
    let head = head(bytes, &mut from).ok_or(FileError::Damaged)?;
    let path = path(bytes, &mut from).ok_or(FileError::Damaged)?;
    if path.is_good(MOST_TICKS) { Ok((head, path)) } else { Err(FileError::Damaged) }
}

fn path(bytes: &[u8], from: &mut Reader<'_>) -> Option<Path> {
    // First of all, so that a damaged file is no work.
    let end = bytes.len().checked_sub(8)?;
    if Reader::new(&bytes[end..]).read_u64()? != checksum(&bytes[..end]) {
        return None;
    }
    let count = from.read_u16()?;
    if count > MOST_CHANNELS {
        return None;
    }
    let (mut names, mut steps) = (Vec::new(), Vec::new());
    for _ in 0..count {
        names.push(String::from(std::str::from_utf8(from.read_bytes(MOST_NAME)?).ok()?));
        steps.push(from.read_f64()?);
    }
    let table = Table::of(names, steps)?;
    let count = from.read_u32()?;
    if count > MOST_BLOCKS {
        return None;
    }
    let mut blocks = Vec::new();
    for _ in 0..count {
        let (start, end) = (from.read_u64()?, from.read_u64()?);
        let is_break = from.read_bool()?;
        let count = from.read_u16()? as usize;
        if count == 0 || count > MOST_SAMPLES {
            return None;
        }
        let bytes = from.read_bytes(MOST_BLOCK_BYTES)?.to_vec();
        blocks.push(Arc::new(Block { start, end, is_break, count, bytes }));
    }
    // Only the checksum is left.
    if from.remaining() != 8 {
        return None;
    }
    Some(Path { table: Arc::new(table), blocks })
}
