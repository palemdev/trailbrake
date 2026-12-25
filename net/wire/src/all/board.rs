//! What changes rarely: who is there, what the server is doing, and results. It is longer than a packet if many have
//! joined, so it goes in parts.

use codec::{Reader, Writer};
use tb_types::LapTime;

use super::text::{read_text, write_text};
use super::{MOST_NAME, MOST_PLAYERS, MOST_TEXT};

/// A setup's values as in `car_file::Setup`. Those that are `None` are the car's own.
pub type Values = [Option<f64>; 8];

/// What the server is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nobody is there, and no tick runs.
    Empty,
    /// Everybody drives as they like.
    Practice,
    /// The race is about to begin, and setups are fixed.
    Countdown,
    Race,
    Results,
}

/// What a player is up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Has a place, and no car yet.
    Accepted,
    Present,
    /// The connection is gone, and the race goes on. The place is kept for a while.
    Away,
    /// Came while a race was on, and drives when the next practice begins.
    Watching,
}

/// How the race stands for a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Isn't in it.
    None,
    Racing,
    Finished {
        /// Since the lights went out.
        ticks: u64,
        laps: u32,
    },
    Out,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The number of the place, below `MOST_PLAYERS`. It stays the same.
    pub place: u8,
    pub stage: Stage,
    pub name: String,
    /// What the car drives with.
    pub setup: Values,
    /// The number of the player's last wish for a setup that the server has dealt with.
    pub setup_number: u32,
    pub is_ready: bool,
    /// In ticks: the quickest valid lap, and the last one.
    pub best: Option<u64>,
    pub last: Option<LapTime>,
    pub fate: Fate,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// The server's name.
    pub name: String,
    pub phase: Phase,
    /// The tick at which the phase ends, if that is known.
    pub ends: Option<u64>,
    /// In a race: the first tick that isn't driven on the brakes.
    pub go_at: u64,
    /// Of a race.
    pub laps: u32,
    pub has_contact: bool,
    /// By the numbers of their places.
    pub players: Vec<Entry>,
}

/// Of a board in a packet, in bytes.
const PART: usize = 1000;
/// Twelve players with all values take two.
const MOST_PARTS: usize = 4;

impl Board {
    pub fn player(&self, place: usize) -> Option<&Entry> {
        self.players.iter().find(|entry| entry.place as usize == place)
    }

    /// Without its version. It is cut into parts by `Parts::cut`.
    pub fn write(&self) -> Vec<u8> {
        let Board { name, phase, ends, go_at, laps, has_contact, players } = self;
        let mut to = Writer::new();
        write_text(&mut to, name, MOST_TEXT);
        to.write_u8(match phase {
            Phase::Empty => 0,
            Phase::Practice => 1,
            Phase::Countdown => 2,
            Phase::Race => 3,
            Phase::Results => 4,
        });
        write_count(&mut to, *ends);
        to.write_short_u64(*go_at);
        to.write_short_u64(*laps as u64);
        to.write_bool(*has_contact);
        to.write_u8(players.len().min(MOST_PLAYERS) as u8);
        for entry in players.iter().take(MOST_PLAYERS) {
            write_entry(&mut to, entry);
        }
        to.finish()
    }

    pub fn read(bytes: &[u8]) -> Option<Board> {
        let mut from = Reader::new(bytes);
        let name = read_text(&mut from, MOST_TEXT)?;
        let phase = match from.read_u8()? {
            0 => Phase::Empty,
            1 => Phase::Practice,
            2 => Phase::Countdown,
            3 => Phase::Race,
            4 => Phase::Results,
            _ => return None,
        };
        let ends = read_count(&mut from)?;
        let go_at = from.read_short_u64()?;
        let laps = u32::try_from(from.read_short_u64()?).ok()?;
        let has_contact = from.read_bool()?;
        let count = from.read_u8()? as usize;
        if count > MOST_PLAYERS {
            return None;
        }
        let mut players: Vec<Entry> = Vec::with_capacity(MOST_PLAYERS);
        for _ in 0..count {
            let entry = read_entry(&mut from)?;
            if players.last().is_some_and(|last| last.place >= entry.place) {
                return None;
            }
            players.push(entry);
        }
        from.finish()?;
        Some(Board { name, phase, ends, go_at, laps, has_contact, players })
    }
}

/// 0 for none, and else one more.
fn write_count(to: &mut Writer, count: Option<u64>) {
    to.write_short_u64(count.map_or(0, |count| count.saturating_add(1)));
}

fn read_count(from: &mut Reader<'_>) -> Option<Option<u64>> {
    Some(from.read_short_u64()?.checked_sub(1))
}

pub(super) fn write_values(to: &mut Writer, values: &Values) {
    to.write_u8((0..8).fold(0, |marks, i| marks | (values[i].is_some() as u8) << i));
    for value in values.iter().flatten() {
        to.write_f64(*value);
    }
}

/// Only finite ones.
pub(super) fn read_values(from: &mut Reader<'_>) -> Option<Values> {
    let marks = from.read_u8()?;
    let mut values = [None; 8];
    for (i, value) in values.iter_mut().enumerate() {
        if marks >> i & 1 != 0 {
            let number = from.read_f64()?;
            if !number.is_finite() {
                return None;
            }
            *value = Some(number);
        }
    }
    Some(values)
}

fn write_entry(to: &mut Writer, entry: &Entry) {
    let Entry { place, stage, name, setup, setup_number, is_ready, best, last, fate } = entry;
    to.write_u8(*place);
    let stage = match stage {
        Stage::Accepted => 0,
        Stage::Present => 1,
        Stage::Away => 2,
        Stage::Watching => 3,
    };
    let fate_kind = match fate {
        Fate::None => 0,
        Fate::Racing => 1,
        Fate::Finished { .. } => 2,
        Fate::Out => 3,
    };
    to.write_u8(stage | fate_kind << 2 | (*is_ready as u8) << 4 | (last.is_some_and(|last| last.is_valid) as u8) << 5);
    write_text(to, name, MOST_NAME);
    write_values(to, setup);
    to.write_short_u64(*setup_number as u64);
    write_count(to, *best);
    write_count(to, last.map(|last| last.ticks));
    if let Fate::Finished { ticks, laps } = fate {
        to.write_short_u64(*ticks);
        to.write_short_u64(*laps as u64);
    }
}

fn read_entry(from: &mut Reader<'_>) -> Option<Entry> {
    let place = from.read_u8()?;
    let marks = from.read_u8()?;
    if place as usize >= MOST_PLAYERS || marks >= 64 {
        return None;
    }
    let stage = match marks & 3 {
        0 => Stage::Accepted,
        1 => Stage::Present,
        2 => Stage::Away,
        _ => Stage::Watching,
    };
    let name = read_text(from, MOST_NAME)?;
    let setup = read_values(from)?;
    let setup_number = u32::try_from(from.read_short_u64()?).ok()?;
    let best = read_count(from)?;
    let is_valid = marks & 32 != 0;
    let last = read_count(from)?.map(|ticks| LapTime { ticks, is_valid });
    if is_valid && last.is_none() {
        return None;
    }
    let fate = match marks >> 2 & 3 {
        0 => Fate::None,
        1 => Fate::Racing,
        2 => Fate::Finished {
            ticks: from.read_short_u64()?,
            laps: u32::try_from(from.read_short_u64()?).ok()?,
        },
        _ => Fate::Out,
    };
    Some(Entry { place, stage, name, setup, setup_number, is_ready: marks & 16 != 0, best, last, fate })
}

/// Puts a board together from its parts, in whatever order they come.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    version: u32,
    parts: Vec<Option<Vec<u8>>>,
}

impl Parts {
    pub fn new() -> Parts {
        Parts::default()
    }

    pub fn cut(bytes: &[u8]) -> Vec<Vec<u8>> {
        bytes.chunks(PART).map(|part| part.to_vec()).collect()
    }

    /// The whole bytes once all parts of a version are here. A part of a later version drops the earlier ones, and one of
    /// an earlier version counts for nothing.
    pub fn add(&mut self, version: u32, part: u8, count: u8, bytes: &[u8]) -> Option<Vec<u8>> {
        if count as usize > MOST_PARTS || part >= count || bytes.len() > PART || version < self.version {
            return None;
        }
        if version > self.version || self.parts.len() != count as usize {
            *self = Parts { version, parts: vec![None; count as usize] };
        }
        self.parts[part as usize] = Some(bytes.to_vec());
        if self.parts.iter().any(|part| part.is_none()) {
            return None;
        }
        Some(self.parts.iter().flatten().flatten().copied().collect())
    }
}
