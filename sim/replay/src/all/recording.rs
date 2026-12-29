//! Reads a recording's bytes and says how much of them is good.

use sim::{Car, State};

use fields::{Checksum, Stop};

use super::format::{self, Cursor, Entry, HeaderError, VERSION};
use super::{FileHash, Header, Jump};

/// Why a file can't be played at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// It doesn't begin as a recording does.
    NotARecording,
    /// Its format has another version, which is this one.
    OtherVersion(u16),
    /// The car drove differently then, so the inputs would lead somewhere else.
    OtherPhysics,
    /// Its states have other fields than this program's.
    OtherFields,
    /// It ends before the first tick could begin.
    TooShort,
    /// Its header was changed after it was written, or its car file can't be read. That may also be since this program's
    /// car files have other fields.
    Damaged,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::NotARecording => write!(f, "this isn't a recording"),
            OpenError::OtherVersion(version) => {
                write!(f, "the recording has version {version} of the format, and this program reads {VERSION}")
            }
            OpenError::OtherPhysics => {
                write!(f, "the recording is from a version in which the car drove differently, so it can't be played again")
            }
            OpenError::OtherFields => write!(f, "the recording is from a program whose car has other parts in its state"),
            OpenError::TooShort => write!(f, "the recording ends within its header"),
            OpenError::Damaged => write!(f, "the recording's header is damaged, or its car file is for another version of the program"),
        }
    }
}

/// How the good part of a recording ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The recorder finished it.
    Finished,
    /// It just stops, as after a crash. All whole entries count.
    Cut,
    /// The bytes were changed after they were written. It was noticed in the entry that begins at the byte `at`, and
    /// the change is there or before, but behind the last good check. What follows that check doesn't count. A reload
    /// with a car file that can't be read counts as damage too.
    Damaged { at: usize },
}

/// A recording whose bytes have been checked, up to where they are good.
#[derive(Clone, Debug)]
pub struct Recording {
    bytes: Vec<u8>,
    header: Header,
    /// Of the header's file, on the tyres for its weather.
    pub(super) car: Car,
    first: State,
    /// Where the entries begin.
    pub(super) start: Cursor,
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
        let (header, first, at) = match format::read_header(&bytes) {
            Ok(read) => read,
            Err(error) => {
                return Err(match error {
                    HeaderError::OtherMagic => OpenError::NotARecording,
                    HeaderError::OtherVersion(version) => OpenError::OtherVersion(version),
                    HeaderError::OtherPhysics => OpenError::OtherPhysics,
                    HeaderError::OtherFields => OpenError::OtherFields,
                    HeaderError::Stop(Stop::Cut) => OpenError::TooShort,
                    HeaderError::Stop(Stop::Damaged) => OpenError::Damaged,
                });
            }
        };
        let Ok(car) = header.car.car() else { return Err(OpenError::Damaged) };
        let car = car.for_weather(header.weather);
        let start = Cursor::new(at);
        let (passed, checked_ticks, end) = check(&bytes, start);
        bytes.truncate(passed.cursor.at);
        Ok(Recording { bytes, header, car, first, start, ticks: passed.ticks, checked_ticks, end })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The state before the first tick.
    pub fn first(&self) -> &State {
        &self.first
    }

    /// How many ticks can be played.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// How many of them come before the last check. After it, damage and a different drive go unnoticed. There are
    /// such ticks, less than a second of them, only if the recording was cut.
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

    /// The car files of all reloads, in order. One may come up several times.
    pub fn reloads(&self) -> Reloads<'_> {
        Reloads { recording: self, cursor: self.start }
    }

    /// `None` at the end.
    pub(super) fn next(&self, cursor: &mut Cursor) -> Option<Entry> {
        cursor.next(&self.bytes).ok()
    }
}

/// See `Recording::reloads`.
pub struct Reloads<'a> {
    recording: &'a Recording,
    cursor: Cursor,
}

impl Iterator for Reloads<'_> {
    type Item = FileHash;

    fn next(&mut self) -> Option<FileHash> {
        loop {
            if let Entry::Jump { why: Jump::Reload(car), .. } = self.recording.next(&mut self.cursor)? {
                return Some(car.hash());
            }
        }
    }
}

/// Goes through the entries. It gives where the good ones end, the ticks up to the last check, and how it ends.
fn check(bytes: &[u8], start: Cursor) -> (Passed, u64, End) {
    let mut now = Passed { cursor: start, ticks: 0 };
    let mut last_check = now;
    let mut checksum = Checksum::new();
    checksum.add(&bytes[..start.at]);
    let mut summed = start.at;
    loop {
        let at = now.cursor.at;
        let entry = match now.cursor.next(bytes) {
            Ok(entry) => entry,
            Err(Stop::Cut) => return (now, last_check.ticks, End::Cut),
            Err(Stop::Damaged) => return (last_check, last_check.ticks, End::Damaged { at }),
        };
        match entry {
            Entry::Same { count } => now.ticks += count as u64,
            Entry::Tick { .. } => now.ticks += 1,
            Entry::Jump { why: Jump::Reload(file), .. } => {
                if file.car().is_err() {
                    return (last_check, last_check.ticks, End::Damaged { at });
                }
            }
            Entry::Jump { .. } => {}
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
    }
}
