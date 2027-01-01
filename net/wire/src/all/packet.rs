//! The packets, each with a byte in front that says which it is.

use codec::{Reader, Writer};
use fields::Field;
use sim::State;
use tb_types::{ControlInput, Lap};

use super::board::{read_livery, read_values, write_values, Values};
use super::car::{CarBytes, CAR_BYTES};
use super::input::{read_block, write_block, Block, BLOCK};
use super::rules::Rules;
use super::text::{read_text, write_text};
use super::{MINUTES, MOST_BYTES, MOST_CODE, MOST_NAME, MOST_PLAYERS, MOST_TEXT};

/// Of `Hello` and `Proof`. No other packet begins with its first letter.
pub(super) const MAGIC: [u8; 4] = *b"TBnt";
const HELLO: u8 = 1;
const PROOF: u8 = 2;
/// In `list.rs`.
pub(super) const ANNOUNCEMENT: u8 = 3;

const JOIN: u8 = 1;
const PLAY: u8 = 2;
const LEAVE: u8 = 3;
const ACCEPTED: u8 = 4;
const REFUSED: u8 = 5;
const UNKNOWN: u8 = 6;
const NEWS: u8 = 7;
const EXACT: u8 = 8;
const BOARD: u8 = 9;
const WATCH: u8 = 10;

/// In place of a caster's place among the cars.
const NOWHERE: u8 = 255;

/// Blocks of inputs in a packet: the newest and those before it, in case that a packet gets lost.
pub const BLOCKS: usize = 3;

/// What a game sends.
#[derive(Clone, Debug, PartialEq)]
pub enum ToServer {
    /// Filled up to `MOST_BYTES`, so that no answer is longer than its question.
    Hello {
        /// Chosen at random by the game. The answers have it too, so that nobody else can make them up.
        number: u64,
        version: String,
    },
    Join {
        number: u64,
        proof: u64,
        /// The connection that was lost, or 0.
        old: u64,
        name: String,
        role: Role,
    },
    Play(Play),
    /// From a caster in place of `Play`, and longer than what answers it to a stranger.
    Watch {
        connection: u64,
        /// The version of the board that has arrived.
        board: u32,
    },
    Leave {
        connection: u64,
    },
}

/// What somebody wants to do on a server.
#[derive(Clone, Debug, PartialEq)]
pub enum Role {
    /// With this setup, and with this livery if nobody has it.
    Driver { setup: Values, livery: u8 },
    /// Shows the race to viewers. They never have a car, and none of the drivers' places. This is the code that the
    /// server's owner has given them, or nothing.
    Caster(String),
}

/// Sent all the time while connected.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub connection: u64,
    /// Of the car that the inputs are for. For a car of another epoch they don't count, and neither does a wish to be put
    /// back.
    pub epoch: u32,
    /// The version of the board that has arrived.
    pub board: u32,
    pub wants_exact: bool,
    pub is_ready: bool,
    pub wish: Wish,
    pub inputs: Inputs,
}

/// It is repeated until the server has dealt with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    None,
    /// Onto the road again.
    PutBack,
    /// To the start, on new tyres.
    Restart,
    /// To the start with another setup. The board says which number has been dealt with.
    Setup { number: u32, values: Values },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// The first tick of the newest block.
    pub first: u64,
    /// The newest one, and then those before it.
    pub blocks: [Option<Block>; BLOCKS],
}

/// What the server answers to a hello. `--probe` shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Proof {
    pub number: u64,
    pub version: String,
    /// A checksum of what game and server have to have in common: the physics, the car and the track.
    pub content: u64,
    /// The car that everybody has there: its file's name without the ending. A game with another one can change to it.
    pub car: String,
    /// The track, in the same way.
    pub track: String,
    pub name: String,
    pub players: u8,
    pub most_players: u8,
    /// It shows that whoever has it gets what is sent to their address.
    pub proof: u64,
    /// Of the day there, below `MINUTES`.
    pub minute: u16,
    /// Whether it wants to be in the list of servers. Whoever keeps that leaves out all others.
    pub is_listed: bool,
}

/// Why nobody can join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Full,
    /// So many of this address are there already.
    TooManyFromHere,
    /// Nothing of the name can be shown.
    Name,
    /// All places of casters are taken, or there are none.
    CastersFull,
    /// Not the one that casters need here.
    Code,
    /// So many wrong codes have come from this address that even the right one has to wait.
    TooManyCodes,
}

/// What a server sends.
#[derive(Clone, Debug, PartialEq)]
pub enum ToPlayer {
    Proof(Proof),
    Accepted {
        number: u64,
        /// It is in every packet from now on, and nobody can guess it.
        connection: u64,
        /// Below `MOST_PLAYERS`. A caster has none.
        place: Option<u8>,
        tick: u64,
    },
    Refused { number: u64, why: Refusal },
    /// The server has no such connection, as after a new start.
    Unknown { connection: u64 },
    News(News),
    Exact(Box<Kept>),
    Board { connection: u64, version: u32, part: u8, count: u8, bytes: Vec<u8> },
}

/// A car to the last bit.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub connection: u64,
    pub tick: u64,
    pub epoch: u32,
    /// What it was driven with in the last tick. While no input is there, it goes on with this.
    pub input: ControlInput,
    pub state: State,
}

/// Goes out every `PERIOD` ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub connection: u64,
    /// So many ticks have been driven.
    pub tick: u64,
    /// The present version of the board.
    pub board: u32,
    pub margin: Option<Margin>,
    /// `None` without a car on the road.
    pub own: Option<Own>,
    pub lap: Lap,
    /// In a race with rules.
    pub rules: Rules,
    /// All others that are on the road.
    pub others: Vec<Other>,
    /// In a race: the places from the first to the last, and how far each has come in m since the line at its start, to
    /// 1/16 m.
    pub standings: Vec<(u8, f64)>,
}

/// How early the latest inputs came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Margin {
    /// The first tick of a block.
    pub first: u64,
    /// How many ticks before its turn it came, below 0 if that was too late. It is that of the block with the least since
    /// the last news.
    pub ticks: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own {
    pub epoch: u32,
    pub hash: u64,
    /// Nobody touches it for now.
    pub is_apart: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Other {
    pub place: u8,
    /// The lowest bits of its epoch. With another one the car has jumped.
    pub epoch: u8,
    pub is_apart: bool,
    pub car: CarBytes,
}

impl ToServer {
    pub fn write(&self) -> Vec<u8> {
        let mut to = Writer::new();
        match self {
            ToServer::Hello { number, version } => {
                write_magic(&mut to, HELLO);
                to.write_u64(*number);
                write_text(&mut to, version, MOST_TEXT);
                let mut bytes = to.finish();
                bytes.resize(MOST_BYTES, 0);
                return bytes;
            }
            ToServer::Join { number, proof, old, name, role } => {
                to.write_u8(JOIN);
                to.write_u64(*number);
                to.write_u64(*proof);
                to.write_u64(*old);
                write_text(&mut to, name, MOST_NAME);
                match role {
                    Role::Driver { setup, livery } => {
                        to.write_u8(0);
                        to.write_u8(*livery);
                        write_values(&mut to, setup);
                    }
                    Role::Caster(code) => {
                        to.write_u8(1);
                        write_text(&mut to, code, MOST_CODE);
                    }
                }
            }
            ToServer::Play(play) => {
                to.write_u8(PLAY);
                write_play(&mut to, play);
            }
            ToServer::Watch { connection, board } => {
                to.write_u8(WATCH);
                to.write_u64(*connection);
                to.write_u32(*board);
            }
            ToServer::Leave { connection } => {
                to.write_u8(LEAVE);
                to.write_u64(*connection);
            }
        }
        to.finish()
    }

    pub fn read(bytes: &[u8]) -> Option<ToServer> {
        if bytes.len() > MOST_BYTES {
            return None;
        }
        let mut from = Reader::new(bytes);
        let packet = match from.read_u8()? {
            b'T' => {
                // The filling isn't looked at, so that a later version may use it.
                if bytes.len() != MOST_BYTES || read_magic(&mut from)? != HELLO {
                    return None;
                }
                return Some(ToServer::Hello { number: from.read_u64()?, version: read_text(&mut from, MOST_TEXT)? });
            }
            JOIN => ToServer::Join {
                number: from.read_u64()?,
                proof: from.read_u64()?,
                old: from.read_u64()?,
                name: read_text(&mut from, MOST_NAME)?,
                role: match from.read_u8()? {
                    0 => {
                        let livery = read_livery(&mut from)?;
                        Role::Driver { setup: read_values(&mut from)?, livery }
                    }
                    1 => Role::Caster(read_text(&mut from, MOST_CODE)?),
                    _ => return None,
                },
            },
            WATCH => ToServer::Watch { connection: from.read_u64()?, board: from.read_u32()? },
            PLAY => ToServer::Play(read_play(&mut from)?),
            LEAVE => ToServer::Leave { connection: from.read_u64()? },
            _ => return None,
        };
        from.finish()?;
        Some(packet)
    }
}

impl ToPlayer {
    pub fn write(&self) -> Vec<u8> {
        let mut to = Writer::new();
        match self {
            ToPlayer::Proof(Proof { number, version, content, car, track, name, players, most_players, proof, minute, is_listed }) => {
                write_magic(&mut to, PROOF);
                to.write_u64(*number);
                write_text(&mut to, version, MOST_TEXT);
                // Up to here it never changes.
                to.write_u64(*content);
                write_text(&mut to, car, MOST_TEXT);
                write_text(&mut to, track, MOST_TEXT);
                write_text(&mut to, name, MOST_TEXT);
                to.write_u8(*players);
                to.write_u8(*most_players);
                to.write_u64(*proof);
                to.write_u16(*minute);
                to.write_u8(*is_listed as u8);
            }
            ToPlayer::Accepted { number, connection, place, tick } => {
                to.write_u8(ACCEPTED);
                to.write_u64(*number);
                to.write_u64(*connection);
                to.write_u8(place.unwrap_or(NOWHERE));
                to.write_u64(*tick);
            }
            ToPlayer::Refused { number, why } => {
                to.write_u8(REFUSED);
                to.write_u64(*number);
                to.write_u8(match why {
                    Refusal::Full => 0,
                    Refusal::TooManyFromHere => 1,
                    Refusal::Name => 2,
                    Refusal::CastersFull => 3,
                    Refusal::Code => 4,
                    Refusal::TooManyCodes => 5,
                });
            }
            ToPlayer::Unknown { connection } => {
                to.write_u8(UNKNOWN);
                to.write_u64(*connection);
            }
            ToPlayer::News(news) => {
                to.write_u8(NEWS);
                write_news(&mut to, news);
            }
            ToPlayer::Exact(kept) => {
                let Kept { connection, tick, epoch, input, state } = &**kept;
                to.write_u8(EXACT);
                to.write_u64(*connection);
                to.write_u64(*tick);
                to.write_u32(*epoch);
                write_input(&mut to, input);
                state.write(&mut to);
            }
            ToPlayer::Board { connection, version, part, count, bytes } => {
                to.write_u8(BOARD);
                to.write_u64(*connection);
                to.write_u32(*version);
                to.write_u8(*part);
                to.write_u8(*count);
                let _ = to.write_bytes(bytes, MOST_BYTES as u32);
            }
        }
        to.finish()
    }

    pub fn read(bytes: &[u8]) -> Option<ToPlayer> {
        if bytes.len() > MOST_BYTES {
            return None;
        }
        let mut from = Reader::new(bytes);
        let packet = match from.read_u8()? {
            b'T' => {
                if read_magic(&mut from)? != PROOF {
                    return None;
                }
                let number = from.read_u64()?;
                let version = read_text(&mut from, MOST_TEXT)?;
                // One of another version may go on in another way, and only the version counts then.
                return Some(ToPlayer::Proof(read_proof(&mut from, number, &version).unwrap_or(Proof {
                    number,
                    version,
                    content: 0,
                    car: String::new(),
                    track: String::new(),
                    name: String::new(),
                    players: 0,
                    most_players: 0,
                    proof: 0,
                    minute: 0,
                    is_listed: false,
                })));
            }
            ACCEPTED => ToPlayer::Accepted {
                number: from.read_u64()?,
                connection: from.read_u64()?,
                place: match from.read_u8()? {
                    NOWHERE => None,
                    place if (place as usize) < MOST_PLAYERS => Some(place),
                    _ => return None,
                },
                tick: from.read_u64()?,
            },
            REFUSED => ToPlayer::Refused {
                number: from.read_u64()?,
                why: match from.read_u8()? {
                    0 => Refusal::Full,
                    1 => Refusal::TooManyFromHere,
                    2 => Refusal::Name,
                    3 => Refusal::CastersFull,
                    4 => Refusal::Code,
                    5 => Refusal::TooManyCodes,
                    _ => return None,
                },
            },
            UNKNOWN => ToPlayer::Unknown { connection: from.read_u64()? },
            NEWS => ToPlayer::News(read_news(&mut from)?),
            EXACT => ToPlayer::Exact(Box::new(Kept {
                connection: from.read_u64()?,
                tick: from.read_u64()?,
                epoch: from.read_u32()?,
                input: read_input(&mut from)?,
                state: State::read(&mut from).ok()?,
            })),
            BOARD => ToPlayer::Board {
                connection: from.read_u64()?,
                version: from.read_u32()?,
                part: from.read_u8()?,
                count: from.read_u8()?,
                bytes: from.read_bytes(MOST_BYTES as u32)?.to_vec(),
            },
            _ => return None,
        };
        from.finish()?;
        Some(packet)
    }
}

fn write_magic(to: &mut Writer, kind: u8) {
    for byte in MAGIC {
        to.write_u8(byte);
    }
    to.write_u8(kind);
}

/// After its first letter. It gives the byte behind it.
fn read_magic(from: &mut Reader<'_>) -> Option<u8> {
    for byte in &MAGIC[1..] {
        if from.read_u8()? != *byte {
            return None;
        }
    }
    from.read_u8()
}

fn read_proof(from: &mut Reader<'_>, number: u64, version: &str) -> Option<Proof> {
    Some(Proof {
        number,
        version: String::from(version),
        content: from.read_u64()?,
        car: read_text(from, MOST_TEXT)?,
        track: read_text(from, MOST_TEXT)?,
        name: read_text(from, MOST_TEXT)?,
        players: from.read_u8()?,
        most_players: from.read_u8()?,
        proof: from.read_u64()?,
        minute: from.read_u16().filter(|minute| *minute < MINUTES)?,
        is_listed: from.read_u8().filter(|word| *word < 2)? == 1,
    })
}

fn read_place(from: &mut Reader<'_>) -> Option<u8> {
    from.read_u8().filter(|place| (*place as usize) < MOST_PLAYERS)
}

fn write_play(to: &mut Writer, play: &Play) {
    let Play { connection, epoch, board, wants_exact, is_ready, wish, inputs } = play;
    to.write_u64(*connection);
    to.write_u32(*epoch);
    to.write_u32(*board);
    let wish_kind = match wish {
        Wish::None => 0,
        Wish::PutBack => 1,
        Wish::Restart => 2,
        Wish::Setup { .. } => 3,
    };
    let count = inputs.blocks.iter().take_while(|block| block.is_some()).count();
    to.write_u8(*wants_exact as u8 | (*is_ready as u8) << 1 | wish_kind << 2 | (count as u8) << 4);
    if let Wish::Setup { number, values } = wish {
        to.write_u32(*number);
        write_values(to, values);
    }
    to.write_u64(inputs.first);
    for block in inputs.blocks.iter().take(count).flatten() {
        write_block(to, block);
    }
}

fn read_play(from: &mut Reader<'_>) -> Option<Play> {
    let (connection, epoch, board) = (from.read_u64()?, from.read_u32()?, from.read_u32()?);
    let marks = from.read_u8()?;
    let wish = match marks >> 2 & 3 {
        0 => Wish::None,
        1 => Wish::PutBack,
        2 => Wish::Restart,
        _ => Wish::Setup { number: from.read_u32()?, values: read_values(from)? },
    };
    let count = (marks >> 4) as usize;
    let first = from.read_u64()?;
    // Whoever takes these ticks can calculate with them without a care.
    if count == 0 || count > BLOCKS || first > u64::MAX / 4 || first < ((count - 1) * BLOCK) as u64 {
        return None;
    }
    let mut blocks = [None; BLOCKS];
    for block in blocks.iter_mut().take(count) {
        *block = Some(read_block(from)?);
    }
    let inputs = Inputs { first, blocks };
    Some(Play { connection, epoch, board, wants_exact: marks & 1 != 0, is_ready: marks & 2 != 0, wish, inputs })
}

fn write_input(to: &mut Writer, input: &ControlInput) {
    for x in [input.steering, input.throttle, input.brake] {
        to.write_f64(x);
    }
    to.write_u32(input.shift_up);
    to.write_u32(input.shift_down);
    to.write_u8(super::input::aids_byte(input.aids));
}

fn read_input(from: &mut Reader<'_>) -> Option<ControlInput> {
    Some(ControlInput {
        steering: from.read_f64()?,
        throttle: from.read_f64()?,
        brake: from.read_f64()?,
        shift_up: from.read_u32()?,
        shift_down: from.read_u32()?,
        aids: super::input::aids_of(from.read_u8().filter(|byte| *byte < 4)?),
    })
}

/// Parts of a metre in the standings.
const STEPS: f64 = 16.0;

fn write_news(to: &mut Writer, news: &News) {
    let News { connection, tick, board, margin, own, lap, rules, others, standings } = news;
    to.write_u64(*connection);
    to.write_u64(*tick);
    to.write_u32(*board);
    let lap_kind = match lap {
        Lap::None => 0,
        Lap::Out => 1,
        Lap::Timed { is_valid: false, .. } => 2,
        Lap::Timed { is_valid: true, .. } => 3,
    };
    let is_apart = own.is_some_and(|own| own.is_apart);
    to.write_u8(margin.is_some() as u8 | (own.is_some() as u8) << 1 | (is_apart as u8) << 2 | lap_kind << 3);
    if let Some(Margin { first, ticks }) = margin {
        to.write_u64(*first);
        to.write_i32(*ticks);
    }
    if let Some(Own { epoch, hash, .. }) = own {
        to.write_u32(*epoch);
        to.write_u64(*hash);
    }
    if let Lap::Timed { ticks, sector, .. } = lap {
        to.write_short_u64(*ticks);
        to.write_u8((*sector).min(255) as u8);
    }
    rules.write(to);
    let count = others.len().min(MOST_PLAYERS);
    let places = standings.len().min(MOST_PLAYERS);
    to.write_u8(count as u8 | (places as u8) << 4);
    for Other { place, epoch, is_apart, car } in &others[..count] {
        to.write_u8(*place | (*is_apart as u8) << 7);
        to.write_u8(*epoch);
        for byte in car {
            to.write_u8(*byte);
        }
    }
    for (place, metres) in &standings[..places] {
        to.write_u8(*place);
        to.write_i32((metres * STEPS).round() as i32);
    }
}

fn read_news(from: &mut Reader<'_>) -> Option<News> {
    let (connection, tick, board) = (from.read_u64()?, from.read_u64()?, from.read_u32()?);
    let marks = from.read_u8()?;
    if marks >= 32 || tick > u64::MAX / 4 {
        return None;
    }
    let margin = if marks & 1 != 0 { Some(Margin { first: from.read_u64()?, ticks: from.read_i32()? }) } else { None };
    let is_apart = marks & 4 != 0;
    let own = if marks & 2 != 0 {
        Some(Own { epoch: from.read_u32()?, hash: from.read_u64()?, is_apart })
    } else if is_apart {
        return None;
    } else {
        None
    };
    let lap = match marks >> 3 {
        0 => Lap::None,
        1 => Lap::Out,
        kind => {
            let ticks = from.read_short_u64()?;
            if ticks > tick {
                return None;
            }
            Lap::Timed { ticks, sector: from.read_u8()? as u32, is_valid: kind == 3 }
        }
    };
    let rules = Rules::read(from)?;
    let counts = from.read_u8()?;
    let (count, places) = ((counts & 15) as usize, (counts >> 4) as usize);
    if count > MOST_PLAYERS || places > MOST_PLAYERS {
        return None;
    }
    let mut others = Vec::with_capacity(count);
    for _ in 0..count {
        let marks = from.read_u8()?;
        let place = marks & 127;
        if place as usize >= MOST_PLAYERS {
            return None;
        }
        let epoch = from.read_u8()?;
        let mut car = [0; CAR_BYTES];
        for byte in &mut car {
            *byte = from.read_u8()?;
        }
        others.push(Other { place, epoch, is_apart: marks & 128 != 0, car });
    }
    let mut standings = Vec::with_capacity(places);
    for _ in 0..places {
        standings.push((read_place(from)?, from.read_i32()? as f64 / STEPS));
    }
    Some(News { connection, tick, board, margin, own, lap, rules, others, standings })
}
