//! Reads a recording's bytes and says how much of them is good.

use replay::parts::{Checksum, Stop};
use replay::End;

use super::format::{self, Cursor, Entry, HeaderError, VERSION};
use super::Header;

/// Why a file can't be played at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// It doesn't begin as a recording of a race does.
    NotARace,
    /// Its format has another version, which is this one.
    OtherVersion(u16),
    /// The car drove differently then.
    OtherPhysics,
    /// The opponents drove differently, or the rules were others.
    OtherRules,
    /// It ends before the first tick could begin.
    TooShort,
    /// Its header was changed after it was written, or a car file in it can't be read.
    Damaged,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::NotARace => write!(f, "this isn't a recording of a race"),
            OpenError::OtherVersion(version) => {
                write!(f, "the race has version {version} of the format, and this program reads {VERSION}")
            }
            OpenError::OtherPhysics => {
                write!(f, "the race is from a version in which the car drove differently, so it can't be played again")
            }
            OpenError::OtherRules => {
                write!(f, "the race is from a version with other opponents or rules, so it can't be played again")
            }
            OpenError::TooShort => write!(f, "the recording ends within its header"),
            OpenError::Damaged => {
                write!(f, "the recording's header is damaged, or a car file is for another version of the program")
            }
        }
    }
}

/// A recording whose bytes have been checked, up to where they are good.
#[derive(Clone, Debug)]
pub struct Recording {
    bytes: Vec<u8>,
    header: Header,
    /// Where the entries begin.
    pub(super) begin: Cursor,
    ticks: u64,
    checked_ticks: u64,
    end: End,
}

/// What `Recording::open` has gone through.
#[derive(Clone, Copy)]
struct Passed {
    cursor: Cursor,
    ticks: u64,
}

impl Recording {
    /// Takes any bytes. The time goes by how many there are, not by what they say, and so does the memory.
    pub fn open(mut bytes: Vec<u8>) -> Result<Recording, OpenError> {
        let (header, at) = match format::read_header(&bytes) {
            Ok(read) => read,
            Err(error) => {
                return Err(match error {
                    HeaderError::OtherMagic => OpenError::NotARace,
                    HeaderError::OtherVersion(version) => OpenError::OtherVersion(version),
                    HeaderError::OtherPhysics => OpenError::OtherPhysics,
                    HeaderError::OtherRules => OpenError::OtherRules,
                    HeaderError::Stop(Stop::Cut) => OpenError::TooShort,
                    HeaderError::Stop(Stop::Damaged) => OpenError::Damaged,
                });
            }
        };
        if header.start().is_none() {
            return Err(OpenError::Damaged);
        }
        let begin = Cursor::new(at, header.people());
        let (passed, checked_ticks, end) = check(&bytes, begin);
        bytes.truncate(passed.cursor.at);
        Ok(Recording { bytes, header, begin, ticks: passed.ticks, checked_ticks, end })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// How many ticks can be played.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// How many of them come before the last check. After it, damage and a different race go unnoticed. There are such
    /// ticks, less than a second of them, only if the recording was cut.
    pub fn checked_ticks(&self) -> u64 {
        self.checked_ticks
    }

    pub fn end(&self) -> End {
        self.end
    }

    /// Bytes that count.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// `None` at the end.
    pub(super) fn next(&self, cursor: &mut Cursor) -> Option<Entry> {
        cursor.next(&self.bytes).ok()
    }
}

/// Goes through the entries. It gives where the good ones end, the ticks up to the last check, and how it ends.
fn check(bytes: &[u8], begin: Cursor) -> (Passed, u64, End) {
    let mut now = Passed { cursor: begin, ticks: 0 };
    let mut last_check = now;
    // The last entry that a tick may come after: a wish without its tick doesn't count.
    let mut last_tick = now;
    let mut checksum = Checksum::new();
    checksum.add(&bytes[..begin.at]);
    let mut summed = begin.at;
    loop {
        let at = now.cursor.at;
        let entry = match now.cursor.next(bytes) {
            Ok(entry) => entry,
            Err(Stop::Cut) => return (last_tick, last_check.ticks, End::Cut),
            Err(Stop::Damaged) => return (last_check, last_check.ticks, End::Damaged { at }),
        };
        match entry {
            Entry::Same { count } => now.ticks += count as u64,
            Entry::Tick { .. } => now.ticks += 1,
            Entry::Wish { .. } => continue,
            Entry::Check { checksum: written, .. } | Entry::End { checksum: written, .. } => {
                // The checksum itself is the last thing in the entry, in eight bytes.
                let end = now.cursor.at;
                checksum.add(&bytes[summed..end - 8]);
                if checksum.value() != written {
                    return (last_check, last_check.ticks, End::Damaged { at });
                }
                checksum.add(&bytes[end - 8..end]);
                summed = end;
                last_check = now;
                if let Entry::End { .. } = entry {
                    let is_all = end == bytes.len();
                    return (now, now.ticks, if is_all { End::Finished } else { End::Damaged { at: end } });
                }
            }
        }
        last_tick = now;
    }
}
