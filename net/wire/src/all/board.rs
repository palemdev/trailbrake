//! What changes rarely: who is there, what the server is doing, and results. It is longer than a packet if many have
//! joined, so it goes in parts.

use codec::{Reader, Writer};
use tb_types::LapTime;
use timing::{Splits, SPLITS};

use super::rules::Level;
use super::text::{read_text, write_text};
use super::{LIVERIES, MINUTES, MOST_CASTERS, MOST_NAME, MOST_PLAYERS, MOST_TEXT};

/// A setup's values as in `car_file::Setup`. Those that are `None` are the car's own.
pub type Values = [Option<f64>; 8];

/// What the server is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nobody is there, and no tick runs.
    Empty,
    /// Everybody drives as they like.
    Practice,
    /// Everybody drives for a place on the grid, and nobody can touch or tow another one.
    Qualifying,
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
        /// Since the lights went out, without the penalties.
        ticks: u64,
        laps: u32,
    },
    Out,
    /// Has the black flag, for too many incident points.
    Disqualified,
}

/// The lap that a player is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    None,
    /// Without a time, such as on the way to the line.
    Out,
    Timed {
        /// The tick in which it began. So the board needn't change while the time goes on.
        since: u64,
        /// The one that the car is in, from 0.
        sector: u8,
        is_valid: bool,
        /// As in `timing::Details`.
        is_whole: bool,
    },
}

/// What the judge has decided about a player: they gained time off the road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ruling {
    /// The server's. Whoever joined later needn't hear of it.
    pub tick: u64,
    /// In ticks.
    pub gained: u32,
}

/// The last contact of a player that gave them points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    /// The server's. It stays the same if the contact turns out to be worse, and costs more.
    pub tick: u64,
    /// The place of the other car, below `MOST_PLAYERS`.
    pub other: u8,
    pub points: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The number of the place, below `MOST_PLAYERS`. It stays the same.
    pub place: u8,
    pub stage: Stage,
    pub name: String,
    /// Below `LIVERIES`. The server gives each car one of its own.
    pub livery: u8,
    /// What the car drives with.
    pub setup: Values,
    /// The number of the player's last wish for a setup that the server has dealt with.
    pub setup_number: u32,
    pub is_ready: bool,
    /// In ticks: the quickest valid lap, and the last one.
    pub best: Option<u64>,
    pub last: Option<LapTime>,
    pub drive: Drive,
    /// The sectors of the present lap that are done, and those of the last and the best one.
    pub sectors: Splits,
    pub last_sectors: Splits,
    pub best_sectors: Splits,
    /// How many laps have got a time in this practice or race. It tells two apart that took equally long.
    pub timed: u32,
    pub fate: Fate,
    /// The last one in this race.
    pub ruling: Option<Ruling>,
    /// Of this race: all penalties together in s, all incident points, and the last contact that gave some.
    pub penalty: u32,
    pub points: u32,
    pub contact: Option<Contact>,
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
    /// How strict the judge of the races is.
    pub level: Level,
    /// Whether qualifying comes between practice and a race.
    pub has_qualifying: bool,
    /// How many broadcast, at most `MOST_CASTERS`.
    pub casters: u8,
    /// Of the day there, below `MINUTES`. It stays.
    pub minute: u16,
    /// By the numbers of their places.
    pub players: Vec<Entry>,
}

/// Of a board in a packet, in bytes.
const PART: usize = 1000;
/// Twelve players with all values, on a track with eight sectors, take four after a year.
const MOST_PARTS: usize = 4;

impl Board {
    pub fn player(&self, place: usize) -> Option<&Entry> {
        self.players.iter().find(|entry| entry.place as usize == place)
    }

    /// Without its version. It is cut into parts by `Parts::cut`.
    pub fn write(&self) -> Vec<u8> {
        let Board { name, phase, ends, go_at, laps, has_contact, level, has_qualifying, casters, minute, players } = self;
        let mut to = Writer::new();
        write_text(&mut to, name, MOST_TEXT);
        to.write_u8(match phase {
            Phase::Empty => 0,
            Phase::Practice => 1,
            Phase::Countdown => 2,
            Phase::Race => 3,
            Phase::Results => 4,
            Phase::Qualifying => 5,
        });
        write_count(&mut to, *ends);
        to.write_short_u64(*go_at);
        to.write_short_u64(*laps as u64);
        to.write_bool(*has_contact);
        to.write_u8(level.number());
        to.write_bool(*has_qualifying);
        to.write_u8(*casters);
        to.write_u16(*minute);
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
            5 => Phase::Qualifying,
            _ => return None,
        };
        let ends = read_count(&mut from)?;
        let go_at = from.read_short_u64()?;
        let laps = u32::try_from(from.read_short_u64()?).ok()?;
        let has_contact = from.read_bool()?;
        let level = Level::of(from.read_u8()?)?;
        let has_qualifying = from.read_bool()?;
        let casters = from.read_u8().filter(|count| *count as usize <= MOST_CASTERS)?;
        let minute = from.read_u16().filter(|minute| *minute < MINUTES)?;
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
        Some(Board { name, phase, ends, go_at, laps, has_contact, level, has_qualifying, casters, minute, players })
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

/// One that doesn't exist becomes the first one. It is only a colour, and no reason to refuse anybody.
pub(super) fn read_livery(from: &mut Reader<'_>) -> Option<u8> {
    let livery = from.read_u8()?;
    Some(if livery < LIVERIES { livery } else { 0 })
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

fn write_splits(to: &mut Writer, splits: &Splits) {
    to.write_u8(splits.as_slice().len() as u8);
    for ticks in splits.as_slice() {
        to.write_short_u64(*ticks);
    }
}

/// Of ticks that can be added up without a care.
fn read_splits(from: &mut Reader<'_>) -> Option<Splits> {
    let count = from.read_u8()? as usize;
    if count > SPLITS {
        return None;
    }
    let mut ticks = [0; SPLITS];
    for space in &mut ticks[..count] {
        *space = from.read_short_u64().filter(|ticks| *ticks <= u64::MAX / 64)?;
    }
    Some(Splits::of(&ticks[..count]))
}

fn write_drive(to: &mut Writer, drive: &Drive) {
    match drive {
        Drive::None => to.write_u8(0),
        Drive::Out => to.write_u8(1),
        Drive::Timed { since, sector, is_valid, is_whole } => {
            to.write_u8(2 | (*is_valid as u8) << 2 | (*is_whole as u8) << 3);
            to.write_short_u64(*since);
            to.write_u8(*sector);
        }
    }
}

fn read_drive(from: &mut Reader<'_>) -> Option<Drive> {
    let marks = from.read_u8()?;
    match marks {
        0 => Some(Drive::None),
        1 => Some(Drive::Out),
        2 | 6 | 10 | 14 => Some(Drive::Timed {
            since: from.read_short_u64()?,
            sector: from.read_u8()?,
            is_valid: marks & 4 != 0,
            is_whole: marks & 8 != 0,
        }),
        _ => None,
    }
}

fn write_entry(to: &mut Writer, entry: &Entry) {
    let Entry { place, stage, name, livery, setup, setup_number, is_ready, best, last, fate, ruling, contact, .. } = entry;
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
        Fate::Disqualified => 4,
    };
    to.write_u8(stage | fate_kind << 2 | (*is_ready as u8) << 5 | (last.is_some_and(|last| last.is_valid) as u8) << 6);
    write_text(to, name, MOST_NAME);
    to.write_u8(*livery);
    write_values(to, setup);
    to.write_short_u64(*setup_number as u64);
    write_count(to, *best);
    write_count(to, last.map(|last| last.ticks));
    write_count(to, ruling.map(|ruling| ruling.tick));
    if let Some(Ruling { gained, .. }) = ruling {
        to.write_short_u64(*gained as u64);
    }
    to.write_short_u64(entry.penalty as u64);
    to.write_short_u64(entry.points as u64);
    write_count(to, contact.map(|contact| contact.tick));
    if let Some(Contact { other, points, .. }) = contact {
        to.write_u8(*other);
        to.write_u8(*points);
    }
    write_drive(to, &entry.drive);
    for splits in [&entry.sectors, &entry.last_sectors, &entry.best_sectors] {
        write_splits(to, splits);
    }
    to.write_short_u64(entry.timed as u64);
    if let Fate::Finished { ticks, laps } = fate {
        to.write_short_u64(*ticks);
        to.write_short_u64(*laps as u64);
    }
}

fn read_entry(from: &mut Reader<'_>) -> Option<Entry> {
    let place = from.read_u8()?;
    let marks = from.read_u8()?;
    if place as usize >= MOST_PLAYERS || marks >= 128 {
        return None;
    }
    let stage = match marks & 3 {
        0 => Stage::Accepted,
        1 => Stage::Present,
        2 => Stage::Away,
        _ => Stage::Watching,
    };
    let name = read_text(from, MOST_NAME)?;
    let livery = read_livery(from)?;
    let setup = read_values(from)?;
    let setup_number = u32::try_from(from.read_short_u64()?).ok()?;
    let best = read_count(from)?;
    let is_valid = marks & 64 != 0;
    let last = read_count(from)?.map(|ticks| LapTime { ticks, is_valid });
    if is_valid && last.is_none() {
        return None;
    }
    let ruling = match read_count(from)? {
        Some(tick) => Some(Ruling { tick, gained: u32::try_from(from.read_short_u64()?).ok()? }),
        None => None,
    };
    let penalty = u32::try_from(from.read_short_u64()?).ok()?;
    let points = u32::try_from(from.read_short_u64()?).ok()?;
    let contact = match read_count(from)? {
        Some(tick) => Some(Contact {
            tick,
            other: from.read_u8().filter(|other| (*other as usize) < MOST_PLAYERS)?,
            points: from.read_u8()?,
        }),
        None => None,
    };
    let drive = read_drive(from)?;
    let (sectors, last_sectors, best_sectors) = (read_splits(from)?, read_splits(from)?, read_splits(from)?);
    let timed = u32::try_from(from.read_short_u64()?).ok()?;
    let fate = match marks >> 2 & 7 {
        0 => Fate::None,
        1 => Fate::Racing,
        2 => Fate::Finished {
            ticks: from.read_short_u64()?,
            laps: u32::try_from(from.read_short_u64()?).ok()?,
        },
        3 => Fate::Out,
        4 => Fate::Disqualified,
        _ => return None,
    };
    Some(Entry {
        place,
        stage,
        name,
        livery,
        setup,
        setup_number,
        is_ready: marks & 32 != 0,
        best,
        last,
        drive,
        sectors,
        last_sectors,
        best_sectors,
        timed,
        fate,
        ruling,
        penalty,
        points,
        contact,
    })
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
