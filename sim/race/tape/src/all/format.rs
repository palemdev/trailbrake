//! What the bytes of a recording are.
//!
//! ```text
//! "TBRC"  version u16  physics u64  rules u64  track: hash u64, name: Text  line u64  car: File  seed u64  laps u32
//! tyres u8 (0 warm, 1 cold)  places u8, each: 0 empty | 1 person, car: File | 2 driver, share f64
//! grid u8, each a place u8  program: Text  checksum u64
//! entries, each a byte that says which it is, and then:
//!   0 end     hash u64, checksum u64    Only a recording that was finished has it, and nothing follows.
//!   1 check   hash u64, checksum u64    After every 1000 ticks, and nowhere else.
//!   2 same    count, short              So many ticks in which everybody's input is as `Inputs` expects it.
//!   3 wish    person u8, wish u8        For the next tick: 1 to be put back, 2 to leave. At most one for each person.
//!   128 + bits  a tick: the change of the first person's input as in a single drive, and then that of each other one
//! ```
//!
//! Text, File, short, hash and checksum are as in `sim/replay`, but the hash is that of the whole race. People are
//! counted in the order of their places. Since checks stand at fixed places, 1000 ticks take at least 20 bytes.

use codec::{Reader, Writer};
use race::{Wish, MOST_CARS, MOST_LAPS};
use racecraft::Tyres;
use replay::parts::{
    read_car, read_change, read_text, write_car, write_change, write_name, Change, Checksum, Stop, MOST_NAME,
};
use replay::{FileHash, TrackFile};

use super::{CircuitFiles, Header, Place};

/// The file starts with "TBRC", whose first letter is the lowest byte.
const MAGIC: u32 = 0x4352_4254;
/// Counts up when the format changes.
pub(super) const VERSION: u16 = 1;
/// A second.
pub(super) const TICKS_PER_CHECK: u32 = 1000;

const END: u8 = 0;
const CHECK: u8 = 1;
const SAME: u8 = 2;
const WISH: u8 = 3;
/// The highest bit of a change, and the two above its five.
const CHANGE: u8 = 0x80;
const KIND: u8 = 0xe0;

const EMPTY: u8 = 0;
const PERSON: u8 = 1;
const DRIVER: u8 = 2;

/// What a reader finds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Entry {
    End { hash: u64, checksum: u64 },
    Check { hash: u64, checksum: u64 },
    Same { count: u32 },
    Wish { person: usize, wish: Wish },
    /// One for each person. Those beyond have none.
    Tick { changes: [Change; MOST_CARS] },
}

/// Appends to `bytes`.
fn append(bytes: &mut Vec<u8>, write: impl FnOnce(&mut Writer)) {
    let mut writer = Writer::after(std::mem::take(bytes));
    write(&mut writer);
    *bytes = writer.finish();
}

/// Into an empty `bytes`. It gives the checksum of all of it.
pub(super) fn write_header(bytes: &mut Vec<u8>, header: &Header) -> Checksum {
    let Header { circuit: CircuitFiles { track, line, car }, places, grid, laps, tyres, seed, program } = header;
    append(bytes, |to| {
        to.write_header(MAGIC, VERSION);
        to.write_u64(sim::PHYSICS);
        to.write_u64(racecraft::RULES);
        to.write_u64(track.hash.0);
        write_name(to, &track.name);
        to.write_u64(line.0);
        write_car(to, car);
        to.write_u64(*seed);
        to.write_u32(*laps);
        to.write_u8(match tyres {
            Tyres::Warm => 0,
            Tyres::Cold => 1,
        });
        // No race has more than `MOST_CARS`.
        to.write_u8(places.len() as u8);
        for place in places {
            match place {
                Place::Empty => to.write_u8(EMPTY),
                Place::Person(file) => {
                    to.write_u8(PERSON);
                    write_car(to, file);
                }
                Place::Driver(share) => {
                    to.write_u8(DRIVER);
                    to.write_f64(*share);
                }
            }
        }
        to.write_u8(grid.len() as u8);
        for place in grid {
            to.write_u8(*place as u8);
        }
        write_name(to, program);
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
    OtherRules,
    Stop(Stop),
}

impl From<Stop> for HeaderError {
    fn from(stop: Stop) -> HeaderError {
        HeaderError::Stop(stop)
    }
}

/// The header, and where the entries begin.
pub(super) fn read_header(bytes: &[u8]) -> Result<(Header, usize), HeaderError> {
    let mut from = Reader::new(bytes);
    // A file that is too short for this isn't known to be a recording.
    let version = from.read_header(MAGIC).ok_or(HeaderError::OtherMagic)?;
    if version != VERSION {
        return Err(HeaderError::OtherVersion(version));
    }
    if number(&mut from)? != sim::PHYSICS {
        return Err(HeaderError::OtherPhysics);
    }
    if number(&mut from)? != racecraft::RULES {
        return Err(HeaderError::OtherRules);
    }
    let hash = FileHash(number(&mut from)?);
    let track = TrackFile { name: String::from(read_text(&mut from, MOST_NAME)?), hash };
    let line = FileHash(number(&mut from)?);
    let circuit = CircuitFiles { track, line, car: read_car(&mut from)? };
    let seed = number(&mut from)?;
    let laps = from.read_u32().ok_or(Stop::Cut)?;
    let tyres = match byte(&mut from)? {
        0 => Tyres::Warm,
        1 => Tyres::Cold,
        _ => return Err(HeaderError::Stop(Stop::Damaged)),
    };
    let count = byte(&mut from)? as usize;
    if count > MOST_CARS || laps < 1 || laps > MOST_LAPS {
        return Err(HeaderError::Stop(Stop::Damaged));
    }
    let mut places = Vec::with_capacity(count);
    for _ in 0..count {
        places.push(read_place(&mut from)?);
    }
    let on_grid = byte(&mut from)? as usize;
    if on_grid > count {
        return Err(HeaderError::Stop(Stop::Damaged));
    }
    let mut grid = Vec::with_capacity(on_grid);
    for _ in 0..on_grid {
        grid.push(byte(&mut from)? as usize);
    }
    let program = String::from(read_text(&mut from, MOST_NAME)?);
    let end = bytes.len() - from.remaining();
    let mut checksum = Checksum::new();
    checksum.add(&bytes[..end]);
    if number(&mut from)? != checksum.value() {
        return Err(HeaderError::Stop(Stop::Damaged));
    }
    Ok((Header { circuit, places, grid, laps, tyres, seed, program }, bytes.len() - from.remaining()))
}

fn read_place(from: &mut Reader<'_>) -> Result<Place, Stop> {
    match byte(from)? {
        EMPTY => Ok(Place::Empty),
        PERSON => Ok(Place::Person(read_car(from)?)),
        DRIVER => {
            let share = from.read_f64().ok_or(Stop::Cut)?;
            if share > 0.0 && share <= 2.0 { Ok(Place::Driver(share)) } else { Err(Stop::Damaged) }
        }
        _ => Err(Stop::Damaged),
    }
}

fn number(from: &mut Reader<'_>) -> Result<u64, Stop> {
    from.read_u64().ok_or(Stop::Cut)
}

fn byte(from: &mut Reader<'_>) -> Result<u8, Stop> {
    from.read_u8().ok_or(Stop::Cut)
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

pub(super) fn write_same(bytes: &mut Vec<u8>, count: u32) {
    append(bytes, |to| {
        to.write_u8(SAME);
        to.write_short_u64(count as u64);
    });
}

pub(super) fn write_wish(bytes: &mut Vec<u8>, person: usize, wish: Wish) {
    let code = match wish {
        Wish::None => return,
        Wish::PutBack => 1,
        Wish::Leave => 2,
        Wish::Away => 3,
    };
    append(bytes, |to| {
        to.write_u8(WISH);
        to.write_u8(person as u8);
        to.write_u8(code);
    });
}

/// `changes` has one for each person.
pub(super) fn write_tick(bytes: &mut Vec<u8>, changes: &[Change]) {
    append(bytes, |to| {
        for change in changes {
            write_change(to, change);
        }
    });
}

/// Where a reader of the entries is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cursor {
    pub(super) at: usize,
    people: usize,
    /// Ticks since the last check.
    since_check: u32,
    /// Who has wished something for the next tick.
    has_wished: [bool; MOST_CARS],
}

impl Cursor {
    pub(super) fn new(at: usize, people: usize) -> Cursor {
        Cursor { at, people, since_check: 0, has_wished: [false; MOST_CARS] }
    }

    /// The entry here, and goes on to the next one. If there is none, the cursor stays. It takes a bounded time, and
    /// doesn't look at checksums.
    pub(super) fn next(&mut self, bytes: &[u8]) -> Result<Entry, Stop> {
        let mut from = Reader::new(&bytes[self.at.min(bytes.len())..]);
        let entry = self.read(&mut from)?;
        let is_check_due = self.since_check == TICKS_PER_CHECK;
        let ticks = match entry {
            Entry::Check { .. } => 0,
            Entry::Same { count } => count,
            Entry::Tick { .. } => 1,
            Entry::End { .. } | Entry::Wish { .. } => 0,
        };
        let is_wrong = match entry {
            // A wish needs a tick.
            Entry::Check { .. } => !is_check_due || self.is_wish_open(),
            Entry::End { .. } => is_check_due || self.is_wish_open(),
            Entry::Same { count } => count == 0 || count > TICKS_PER_CHECK - self.since_check,
            Entry::Tick { .. } => is_check_due || self.people == 0,
            Entry::Wish { person, .. } => is_check_due || person >= self.people || self.has_wished[person],
        };
        if is_wrong {
            return Err(Stop::Damaged);
        }
        match entry {
            Entry::Check { .. } => self.since_check = 0,
            Entry::Wish { person, .. } => self.has_wished[person] = true,
            _ => self.since_check += ticks,
        }
        if ticks > 0 {
            self.has_wished = [false; MOST_CARS];
        }
        self.at = bytes.len() - from.remaining();
        Ok(entry)
    }

    fn is_wish_open(&self) -> bool {
        self.has_wished.iter().any(|&has| has)
    }

    fn read(&self, from: &mut Reader<'_>) -> Result<Entry, Stop> {
        match byte(from)? {
            END => Ok(Entry::End { hash: number(from)?, checksum: number(from)? }),
            CHECK => Ok(Entry::Check { hash: number(from)?, checksum: number(from)? }),
            SAME => {
                // A short number is at most ten bytes long, so with ten bytes there it can't be cut.
                let is_whole = from.remaining() >= 10;
                let count = from.read_short_u64().ok_or(if is_whole { Stop::Damaged } else { Stop::Cut })?;
                if count > TICKS_PER_CHECK as u64 { Err(Stop::Damaged) } else { Ok(Entry::Same { count: count as u32 }) }
            }
            WISH => {
                let person = byte(from)? as usize;
                match byte(from)? {
                    1 => Ok(Entry::Wish { person, wish: Wish::PutBack }),
                    2 => Ok(Entry::Wish { person, wish: Wish::Leave }),
                    3 => Ok(Entry::Wish { person, wish: Wish::Away }),
                    _ => Err(Stop::Damaged),
                }
            }
            first => {
                let mut changes = [Change::NONE; MOST_CARS];
                let mut kind = first;
                for person in 0..self.people.max(1) {
                    if person > 0 {
                        kind = byte(from)?;
                    }
                    if kind & KIND != CHANGE {
                        return Err(Stop::Damaged);
                    }
                    changes[person] = read_change(from, kind & !KIND)?;
                }
                Ok(Entry::Tick { changes })
            }
        }
    }
}
