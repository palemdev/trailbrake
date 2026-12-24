//! What the bytes of a recording are.
//!
//! ```text
//! "TBRP"  version u16  physics u64  fields u64  car: File  track: hash u64, name: Text  program: Text  first State  checksum u64
//! entries, each a byte that says which it is, and then:
//!   0 end       hash u64, checksum u64         Only a recording that was finished has it, and nothing follows.
//!   1 check     hash u64, checksum u64         After every 1000 ticks, and nowhere else.
//!   2 reset     hash u64, State
//!   3 recovery  hash u64, State
//!   4 reload    hash u64, car: File, State
//!   5 same      count, short                   So many ticks whose input is as `Inputs` expects it.
//!   128 + bits  a tick whose input differs     Bit 0 is steering, 1 throttle, 2 brake, 3 the shift counters and 4
//!                                              the aids. Each that is set has its difference here, short, in that
//!                                              order. For the counters, these are two. The aids are a byte with what
//!                                              is on from now on: 1 for ABS and 2 for traction control, together 3.
//! ```
//!
//! A hash is that of the state before the entry. A checksum is over all bytes of the recording before it, so it tells
//! a damaged file from a car that drove differently. A Text is its length as a u32 and then UTF-8, and a File is the
//! hash u64 of its text, and then the Text. "Short" is the codec's `write_short_u64`, and `inputs.rs` has the
//! differences. Entries stand alone, so a file that ends anywhere is good up to its last whole entry.
//!
//! Since checks stand at fixed places, 1000 ticks take at least 20 bytes, and no count can ask for much work.

use codec::{Reader, Writer};
use sim::State;
use tb_types::Aids;

use super::fields::{self, Field};
use super::files::MOST_TEXT;
use super::inputs::Change;
use super::{CarFile, FileHash, Header, Jump, TrackFile};

/// The file starts with "TBRP", whose first letter is the lowest byte.
const MAGIC: u32 = 0x5052_4254;
/// Counts up when the format changes, other than by the fields of the state.
pub(super) const VERSION: u16 = 4;
/// Of the program's and the track's name.
pub const MOST_NAME: u32 = 64;
/// A second.
pub(super) const TICKS_PER_CHECK: u32 = 1000;

const END: u8 = 0;
const CHECK: u8 = 1;
const RESET: u8 = 2;
const RECOVERY: u8 = 3;
const RELOAD: u8 = 4;
const SAME: u8 = 5;
const TICK: u8 = 128;
const SHIFTS: u8 = 8;
const AIDS: u8 = 16;
const ABS: u8 = 1;
const TRACTION_CONTROL: u8 = 2;

/// Why there is nothing more to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The bytes end in the middle, as after a crash.
    Cut,
    /// No recorder writes such bytes.
    Damaged,
}

/// FNV-1a. It notices any change of a single byte.
#[derive(Clone, Copy, Debug)]
pub struct Checksum {
    value: u64,
}

impl Checksum {
    pub fn new() -> Checksum {
        Checksum { value: 0xcbf2_9ce4_8422_2325 }
    }

    pub fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.value = (self.value ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// With an end, so that "ab" and "c" aren't "a" and "bc".
    pub(super) fn add_name(&mut self, name: &str) {
        self.add(name.as_bytes());
        self.add(&[0]);
    }

    pub fn value(&self) -> u64 {
        self.value
    }
}

/// What a reader finds. Each kind has its own function to write it.
#[derive(Clone, Debug)]
pub(super) enum Entry {
    End { hash: u64, checksum: u64 },
    Check { hash: u64, checksum: u64 },
    Jump { hash: u64, why: Jump, state: State },
    Same { count: u32 },
    Tick { change: Change },
}

/// Appends to `bytes`.
fn append(bytes: &mut Vec<u8>, write: impl FnOnce(&mut Writer)) {
    let mut writer = Writer::after(std::mem::take(bytes));
    write(&mut writer);
    *bytes = writer.finish();
}

/// Into an empty `bytes`. It gives the checksum of all of it.
pub(super) fn write_header(bytes: &mut Vec<u8>, header: &Header, first: &State) -> Checksum {
    let Header { car, track, program } = header;
    append(bytes, |to| {
        to.write_header(MAGIC, VERSION);
        to.write_u64(sim::PHYSICS);
        to.write_u64(fields::description());
        write_car(to, car);
        to.write_u64(track.hash.0);
        write_name(to, &track.name);
        write_name(to, program);
        first.write(to);
    });
    let mut checksum = Checksum::new();
    checksum.add(bytes);
    write_checksum(bytes, &mut checksum);
    checksum
}

/// What can be wrong with a header.
pub(super) enum HeaderError {
    OtherMagic,
    OtherVersion(u16),
    OtherPhysics,
    OtherFields,
    Stop(Stop),
}

/// The header, the first state, and where the entries begin.
pub(super) fn read_header(bytes: &[u8]) -> Result<(Header, State, usize), HeaderError> {
    let mut from = Reader::new(bytes);
    // A file that is too short for this isn't known to be a recording.
    let version = from.read_header(MAGIC).ok_or(HeaderError::OtherMagic)?;
    if version != VERSION {
        return Err(HeaderError::OtherVersion(version));
    }
    if number(&mut from)? != sim::PHYSICS {
        return Err(HeaderError::OtherPhysics);
    }
    if number(&mut from)? != fields::description() {
        return Err(HeaderError::OtherFields);
    }
    let car = read_car(&mut from)?;
    let hash = FileHash(number(&mut from)?);
    let track = TrackFile { name: String::from(read_text(&mut from, MOST_NAME)?), hash };
    let program = String::from(read_text(&mut from, MOST_NAME)?);
    let first = State::read(&mut from)?;
    let end = bytes.len() - from.remaining();
    let mut checksum = Checksum::new();
    checksum.add(&bytes[..end]);
    if number(&mut from)? != checksum.value() {
        return Err(HeaderError::Stop(Stop::Damaged));
    }
    Ok((Header { car, track, program }, first, bytes.len() - from.remaining()))
}

impl From<Stop> for HeaderError {
    fn from(stop: Stop) -> HeaderError {
        HeaderError::Stop(stop)
    }
}

/// As much of it as there is room for.
pub fn write_name(to: &mut Writer, name: &str) {
    let mut length = name.len().min(MOST_NAME as usize);
    while !name.is_char_boundary(length) {
        length -= 1;
    }
    let _ = to.write_bytes(&name.as_bytes()[..length], MOST_NAME);
}

pub fn write_car(to: &mut Writer, car: &CarFile) {
    to.write_u64(car.hash().0);
    // `CarFile::new` keeps to the limit.
    let _ = to.write_bytes(car.text().as_bytes(), MOST_TEXT);
}

pub fn read_text<'a>(from: &mut Reader<'a>, limit: u32) -> Result<&'a str, Stop> {
    match from.read_bytes(limit) {
        Some(bytes) => std::str::from_utf8(bytes).map_err(|_| Stop::Damaged),
        // It is too long, or not all there.
        None => match from.read_u32() {
            Some(length) if length > limit => Err(Stop::Damaged),
            _ => Err(Stop::Cut),
        },
    }
}

/// Doesn't parse it, which `Recording::open` does once.
pub fn read_car(from: &mut Reader<'_>) -> Result<CarFile, Stop> {
    let hash = number(from)?;
    let car = CarFile::new(read_text(from, MOST_TEXT)?).ok_or(Stop::Damaged)?;
    if car.hash().0 == hash { Ok(car) } else { Err(Stop::Damaged) }
}

fn number(from: &mut Reader<'_>) -> Result<u64, Stop> {
    from.read_u64().ok_or(Stop::Cut)
}

/// A short number is at most ten bytes long, so with ten bytes there it can't be cut.
fn short(from: &mut Reader<'_>) -> Result<u64, Stop> {
    let is_whole = from.remaining() >= 10;
    from.read_short_u64().ok_or(if is_whole { Stop::Damaged } else { Stop::Cut })
}

fn short_u32(from: &mut Reader<'_>) -> Result<u32, Stop> {
    let value = short(from)?;
    if value > u32::MAX as u64 { Err(Stop::Damaged) } else { Ok(value as u32) }
}

/// A check, or the end. `checksum` is that of all bytes before, and is brought up to the end of the entry.
pub(super) fn write_check(bytes: &mut Vec<u8>, is_end: bool, hash: u64, checksum: &mut Checksum) {
    let start = bytes.len();
    append(bytes, |to| {
        to.write_u8(if is_end { END } else { CHECK });
        to.write_u64(hash);
    });
    checksum.add(&bytes[start..]);
    write_checksum(bytes, checksum);
}

fn write_checksum(bytes: &mut Vec<u8>, checksum: &mut Checksum) {
    let start = bytes.len();
    append(bytes, |to| to.write_u64(checksum.value()));
    checksum.add(&bytes[start..]);
}

pub(super) fn write_jump(bytes: &mut Vec<u8>, hash: u64, why: &Jump, state: &State) {
    append(bytes, |to| {
        to.write_u8(match why {
            Jump::Reset => RESET,
            Jump::Recovery => RECOVERY,
            Jump::Reload(_) => RELOAD,
        });
        to.write_u64(hash);
        if let Jump::Reload(car) = why {
            write_car(to, car);
        }
        state.write(to);
    });
}

pub(super) fn write_same(bytes: &mut Vec<u8>, count: u32) {
    append(bytes, |to| {
        to.write_u8(SAME);
        to.write_short_u64(count as u64);
    });
}

pub(super) fn write_tick(bytes: &mut Vec<u8>, change: &Change) {
    append(bytes, |to| write_change(to, change));
}

/// A byte with its highest bit set, whose lowest five say what follows, and that.
pub fn write_change(to: &mut Writer, change: &Change) {
    let mut kind = TICK;
    for i in 0..3 {
        if change.numbers[i] != 0 {
            kind += 1 << i;
        }
    }
    let has_shifts = change.shift_up != 0 || change.shift_down != 0;
    if has_shifts {
        kind += SHIFTS;
    }
    if change.aids.is_some() {
        kind += AIDS;
    }
    to.write_u8(kind);
    for i in 0..3 {
        if change.numbers[i] != 0 {
            to.write_short_u64(change.numbers[i]);
        }
    }
    if has_shifts {
        to.write_short_u64(change.shift_up as u64);
        to.write_short_u64(change.shift_down as u64);
    }
    if let Some(Aids { has_abs, has_traction_control }) = change.aids {
        to.write_u8(if has_abs { ABS } else { 0 } + if has_traction_control { TRACTION_CONTROL } else { 0 });
    }
}

/// `bits` are the lowest five of the first byte, which has been read.
pub fn read_change(from: &mut Reader<'_>, bits: u8) -> Result<Change, Stop> {
    let mut change = Change::NONE;
    for i in 0..3 {
        if bits & (1 << i) != 0 {
            change.numbers[i] = short(from)?;
        }
    }
    if bits & SHIFTS != 0 {
        change.shift_up = short_u32(from)?;
        change.shift_down = short_u32(from)?;
    }
    if bits & AIDS != 0 {
        let aids = from.read_u8().ok_or(Stop::Cut)?;
        if aids > ABS + TRACTION_CONTROL {
            return Err(Stop::Damaged);
        }
        change.aids = Some(Aids { has_abs: aids & ABS != 0, has_traction_control: aids & TRACTION_CONTROL != 0 });
    }
    Ok(change)
}

/// Where a reader of the entries is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cursor {
    pub(super) at: usize,
    /// Ticks since the last check.
    since_check: u32,
}

impl Cursor {
    pub(super) fn new(at: usize) -> Cursor {
        Cursor { at, since_check: 0 }
    }

    /// The entry here, and goes on to the next one. If there is none, the cursor stays. It takes a bounded time, and
    /// doesn't look at checksums.
    pub(super) fn next(&mut self, bytes: &[u8]) -> Result<Entry, Stop> {
        let mut from = Reader::new(&bytes[self.at.min(bytes.len())..]);
        let entry = read_entry(&mut from)?;
        let is_check_due = self.since_check == TICKS_PER_CHECK;
        self.since_check = match &entry {
            Entry::Check { .. } if is_check_due => 0,
            Entry::Check { .. } => return Err(Stop::Damaged),
            Entry::End { .. } if !is_check_due => 0,
            _ if is_check_due => return Err(Stop::Damaged),
            Entry::Same { count } if *count == 0 || *count > TICKS_PER_CHECK - self.since_check => {
                return Err(Stop::Damaged);
            }
            Entry::Same { count } => self.since_check + count,
            Entry::Tick { .. } => self.since_check + 1,
            Entry::Jump { .. } | Entry::End { .. } => self.since_check,
        };
        self.at = bytes.len() - from.remaining();
        Ok(entry)
    }
}

fn read_entry(from: &mut Reader<'_>) -> Result<Entry, Stop> {
    let kind = from.read_u8().ok_or(Stop::Cut)?;
    match kind {
        END => Ok(Entry::End { hash: number(from)?, checksum: number(from)? }),
        CHECK => Ok(Entry::Check { hash: number(from)?, checksum: number(from)? }),
        RESET | RECOVERY | RELOAD => {
            let hash = number(from)?;
            let why = match kind {
                RESET => Jump::Reset,
                RECOVERY => Jump::Recovery,
                _ => Jump::Reload(read_car(from)?),
            };
            Ok(Entry::Jump { hash, why, state: State::read(from)? })
        }
        SAME => Ok(Entry::Same { count: short_u32(from)? }),
        _ if kind & 0xe0 == TICK => Ok(Entry::Tick { change: read_change(from, kind & 0x1f)? }),
        _ => Err(Stop::Damaged),
    }
}
