//! A server for up to twelve players, without its sockets and its clock.
//!
//! Whoever runs it hands each packet to `hear`, calls `advance` with the time, and sends what `take_packets` gives. All
//! times are in microseconds since any moment, and never go back. So the tests can make up both the time and the net.
//!
//! **It trusts nothing that arrives.** Players send inputs and wishes, and the server alone decides where a car is, which
//! laps count and who has won. Any bytes are fine. Each player may only send so many packets a second, and
//! strangers only get so many answers. Nobody gets a longer answer than their question before they have shown that they hear it.
//!
//! **Within a tick** come: who leaves, who joins, setups, putting back, each by the number of the place, then the inputs,
//! the step, and the change of phase. `phases.rs` has the phases, `door.rs` how one gets in, and `casters.rs` those who
//! broadcast.

mod casters;
mod door;
mod free;
mod gate;
mod inbox;
mod keys;
mod news;
mod phases;
mod player;
mod running;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use car_file::Garage;
use racecraft::Circuit;
use sim::{Car, Presence, State, Together};
use tb_types::ControlInput;
use track::Track;
use wire::{Phase, Refusal, MOST_CASTERS, MOST_PLAYERS};

pub use race::{Account, Against, Charge, Measure, What, MOST_LAPS};
pub use wire::Level;

use casters::Caster;
use keys::Keys;
use player::{KeptLap, Player};
use running::Running;

/// What the owner of the server chooses.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub name: String,
    /// 1 to `MOST_PLAYERS`.
    pub most_players: usize,
    /// So many from one address may play together.
    pub most_per_address: usize,
    /// 0 is practice without end, and then there are no races.
    pub practice_minutes: u32,
    /// 0 is none, and then the best laps of practice set the grid. Without races there is none either.
    pub qualifying_minutes: u32,
    /// 1 to `race::MOST_LAPS`.
    pub race_laps: u32,
    /// Whether cars touch and tow each other.
    pub has_contact: bool,
    /// How strict the judge of the races is. Unless it is off, there are flags, cars are see-through that nobody should run
    /// into, and incident points are counted.
    pub level: Level,
    /// The strength from 0 to 100 of the computer's drivers, who take the places in a race that no player has, up to
    /// `most_players`. `None` is a race of people alone. It needs a `circuit` in the `World`.
    pub opponents: Option<f64>,
    /// So many may broadcast, 0 to `MOST_CASTERS`, besides the players and whatever household they are of.
    pub most_casters: usize,
    /// Only who knows it may, if there is one. It has at most `wire::MOST_CODE` characters, without spaces at its ends.
    pub caster_code: Option<String>,
    /// Of the day, below `wire::MINUTES`. All see the track in its light, and it stays.
    pub minute: u16,
    /// Whether the server wants to be in the list of servers. Here it only says so to who asks.
    pub is_listed: bool,
}

/// What everybody drives with. The game has to have the same.
#[derive(Clone, Debug)]
pub struct World {
    /// Of the program.
    pub version: String,
    /// What everybody drives: the file's name without its ending.
    pub car: String,
    /// The track's, in the same way.
    pub track_name: String,
    /// By `wire::content_of`.
    pub content: u64,
    pub garage: Garage,
    pub track: Arc<Track>,
    /// The track as the computer's drivers know it, if they are to race. The judge has its reference lap from it, and does
    /// without one if it isn't there.
    pub circuit: Option<Circuit>,
}

/// Who sent a packet. An IPv4 address is written as IPv6 does it, `::ffff:1.2.3.4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub ip: [u8; 16],
    pub port: u16,
}

/// Something for the log.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Joined { place: usize, name: String, from: Address },
    /// With the right connection number.
    CameBack { place: usize, name: String },
    Away { place: usize, name: String },
    Left { place: usize, name: String, why: Leaving },
    Refused { why: Refusal, from: Address },
    CasterJoined { name: String, from: Address },
    CasterBack { name: String },
    CasterLeft { name: String, why: Leaving },
    Lap { name: String, ticks: u64, is_valid: bool },
    Fault { name: String, tick: u64 },
    /// In a race with rules: a stretch off the road that its driver heard of, on a lap of so many m.
    OffRoad { name: String, account: Account, lap: f64 },
    /// In a race with rules: a player's inputs stay out, for the so-many-th time in it.
    Stall { name: String, count: u32 },
    /// In a race with rules: a player got incident points, or more for the same thing, so many m since the line at the
    /// start on a lap of so many m. `other` is whom a contact was with, and `total` what they have now.
    Points { name: String, charge: Charge, other: Option<String>, metres: f64, lap: f64, total: u32, limit: u32 },
    /// Somebody has so many points, which are too many.
    BlackFlag { name: String, points: u32 },
    Phase(Phase),
    /// Of a finished race, one for each car from the first to the last. `ticks` is `None` for one that didn't finish, and
    /// without the `penalty` in s.
    Result { position: usize, name: String, laps: u32, ticks: Option<u64>, penalty: u32, points: u32, is_disqualified: bool },
    /// The computer was so slow that this many ticks were left out.
    Stalled { ticks: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// The player said so.
    Goodbye,
    /// Nothing came for too long.
    Silent,
}

/// Since the start, or since they were last taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub packets: u64,
    /// No packet of ours.
    pub damaged: u64,
    /// More than a player or a stranger may send.
    pub too_many: u64,
    /// From nobody who is connected, such as a wrong proof or an old connection.
    pub strange: u64,
    pub ticks: u64,
    /// Inputs that weren't there in time.
    pub late: u64,
}

pub struct Host {
    settings: Settings,
    world: World,
    keys: Keys,
    /// How many ticks have been driven, and when the first one would have been due. While nobody is there, none is.
    tick: u64,
    zero: u64,
    now: u64,
    phase: Phase,
    since: u64,
    /// The first version of the board that tells of this phase. Who has an older one was ready for the phase before.
    told_from: u32,
    /// Those who have lost the connection in qualifying or since, for when they come back before the race.
    kept: Vec<KeptLap>,
    /// By place, as all that follow. In a race and its results, the computer's drivers have places too.
    players: Vec<Option<Player>>,
    casters: Vec<Option<Caster>>,
    /// When they get the next sign of life if the server rests.
    signs_at: u64,
    cars: Vec<Car>,
    states: Vec<State>,
    /// What the cars were driven with in the last tick.
    inputs: Vec<ControlInput>,
    presences: Vec<Presence>,
    together: Together,
    running: Option<Running>,
    board: news::Posted,
    gates: door::Gates,
    door: casters::Door,
    packets: Vec<(Address, Vec<u8>)>,
    notes: Vec<Note>,
    counts: Counts,
}

/// Of a tick, in microseconds.
const TICK: u64 = 1000;
/// More ticks than this aren't made up for.
const MOST_BEHIND: u64 = 1000;

impl Host {
    /// `secret` has to be random. Settings out of their range go to the nearest end of it.
    pub fn new(settings: Settings, world: World, secret: [u64; 2], now: u64) -> Host {
        let settings = Settings {
            most_players: settings.most_players.clamp(1, MOST_PLAYERS),
            most_per_address: settings.most_per_address.clamp(1, MOST_PLAYERS),
            most_casters: settings.most_casters.min(MOST_CASTERS),
            race_laps: settings.race_laps.clamp(1, race::MOST_LAPS),
            ..settings
        };
        let car = world.garage.car().clone();
        let state = sim::initial(&car);
        Host {
            settings,
            keys: Keys::new(secret),
            tick: 0,
            zero: now,
            now,
            phase: Phase::Empty,
            since: 0,
            told_from: 0,
            kept: Vec::new(),
            players: (0..MOST_PLAYERS).map(|_| None).collect(),
            casters: (0..MOST_CASTERS).map(|_| None).collect(),
            signs_at: now,
            cars: vec![car; MOST_PLAYERS],
            states: vec![state; MOST_PLAYERS],
            inputs: vec![ControlInput::NONE; MOST_PLAYERS],
            presences: vec![Presence::Absent; MOST_PLAYERS],
            together: Together::new(MOST_PLAYERS),
            running: None,
            board: news::Posted::new(),
            gates: door::Gates::new(),
            door: casters::Door::new(),
            packets: Vec::new(),
            notes: Vec::new(),
            counts: Counts::default(),
            world,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// People, without the computer's drivers.
    pub fn player_count(&self) -> usize {
        self.people().count()
    }

    fn people(&self) -> impl Iterator<Item = &Player> {
        self.players.iter().flatten().filter(|player| !player.is_computer)
    }

    /// The car at a place, if it is on the road.
    pub fn state(&self, place: usize) -> Option<&State> {
        if self.is_on_road(place) { Some(&self.states()[place]) } else { None }
    }

    /// When the next tick is due, or `None` while nobody drives. `advance` is still to be called then, a few times a
    /// second.
    pub fn due(&self) -> Option<u64> {
        if self.phase == Phase::Empty { None } else { Some(self.zero + (self.tick + 1) * TICK) }
    }

    /// Does all ticks that are due. Hand over first what has arrived.
    pub fn advance(&mut self, now: u64) {
        self.now = self.now.max(now);
        self.look_for_silent();
        while let Some(due) = self.due() {
            if due > self.now {
                break;
            }
            let behind = (self.now - due) / TICK;
            if behind > MOST_BEHIND {
                self.zero += behind * TICK;
                self.notes.push(Note::Stalled { ticks: behind });
            }
            // What would be old news on arrival isn't sent.
            self.step(behind < wire::PERIOD);
        }
        if self.phase == Phase::Empty {
            self.show_life();
        }
    }

    fn step(&mut self, is_news: bool) {
        self.hear_wishes();
        if self.phase == Phase::Race { self.race() } else { self.drive_freely() }
        self.tick += 1;
        self.counts.ticks += 1;
        self.change_phase();
        self.tell(is_news);
    }

    /// What is to be sent, in this order.
    pub fn take_packets(&mut self) -> Vec<(Address, Vec<u8>)> {
        std::mem::take(&mut self.packets)
    }

    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    pub fn take_counts(&mut self) -> Counts {
        std::mem::take(&mut self.counts)
    }

    /// Of all places. Those of cars that aren't on the road are old.
    fn states(&self) -> &[State] {
        match &self.running {
            Some(running) if self.phase == Phase::Race => running.field().states(),
            _ => &self.states,
        }
    }

    fn is_on_road(&self, place: usize) -> bool {
        let Some(player) = self.players.get(place).and_then(|player| player.as_ref()) else { return false };
        match &self.running {
            Some(running) if self.phase == Phase::Race => player.is_racing && running.field().runners()[place].is_on_road(),
            _ => player.has_car,
        }
    }
}
