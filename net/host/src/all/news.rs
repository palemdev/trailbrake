//! What each player hears, every 32 ticks.

use tb_types::LapTime;
use timing::Splits;
use wire::{car_bytes, Board, Drive, Entry, Flag, Kept, News, Other, Outing, Own, Parts, Phase, Rules, ToPlayer};
use wire::{MOST_PLAYERS, PERIOD};

use super::Host;

/// How near another car is in m when both depend on each other to the last bit: a car tows for a little over 40 m.
const NEAR: f64 = 50.0;

/// The board as it was last sent.
pub(super) struct Posted {
    version: u32,
    bytes: Vec<u8>,
    parts: Vec<Vec<u8>>,
    /// Counts the news, so that the parts take turns.
    turn: usize,
    /// When this version began, and what it says that can't wait.
    since: usize,
    phase: Phase,
}

impl Posted {
    pub(super) fn new() -> Posted {
        Posted { version: 0, bytes: Vec::new(), parts: Vec::new(), turn: 0, since: 0, phase: Phase::Empty }
    }

    pub(super) fn version(&self) -> u32 {
        self.version
    }

    /// The next part for whoever has another version.
    pub(super) fn part_for(&self, connection: u64, has: u32) -> Option<ToPlayer> {
        if has == self.version || self.parts.is_empty() {
            return None;
        }
        let part = self.turn % self.parts.len();
        let (count, bytes) = (self.parts.len() as u8, self.parts[part].clone());
        Some(ToPlayer::Board { connection, version: self.version, part: part as u8, count, bytes })
    }
}

impl Host {
    /// Players take turns within the 32 ticks, so that the packets don't all go at once. After them come the casters.
    pub(super) fn tell(&mut self, is_news: bool) {
        let turn = self.tick % PERIOD;
        if turn == 0 {
            self.post();
        }
        if !is_news || turn % 2 != 0 || self.phase == Phase::Empty {
            return;
        }
        let place = turn as usize / 2;
        if place >= MOST_PLAYERS {
            return self.tell_caster(place - MOST_PLAYERS);
        }
        if self.players.get(place).and_then(|player| player.as_ref()).is_some_and(|player| !player.is_computer) {
            self.tell_player(place);
        }
    }

    /// A new version of the board, if anything on it has changed.
    pub(super) fn post(&mut self) {
        let bytes = self.board().write();
        self.board.turn += 1;
        // One that needs several packets stays until each has been sent twice, or else those who change something all the
        // time could keep everybody from ever having all parts of it.
        let is_sent = self.board.parts.len() < 2 || self.board.turn >= self.board.since + 2 * self.board.parts.len();
        if bytes != self.board.bytes && (is_sent || self.phase != self.board.phase) {
            (self.board.since, self.board.phase) = (self.board.turn, self.phase);
            self.board.version += 1;
            self.board.parts = Parts::cut(&bytes);
            self.board.bytes = bytes;
        }
    }

    pub(super) fn board(&self) -> Board {
        let entry = |(place, player): (usize, &Option<super::Player>)| {
            let player = player.as_ref()?;
            let details = player.timer.details();
            // After a race the clock for laps stands, as it does for a car that isn't there.
            let is_timed = self.phase != Phase::Results && self.is_on_road(place);
            Some(Entry {
                place: place as u8,
                stage: player.stage,
                name: player.name.clone(),
                livery: player.livery,
                setup: player.setup,
                setup_number: player.setup_number,
                is_ready: player.is_ready,
                best: player.best,
                last: player.last.map(|LapTime { ticks, is_valid }| LapTime { ticks, is_valid }),
                drive: if is_timed { player.drive() } else { Drive::None },
                sectors: if is_timed { details.current } else { Splits::NONE },
                last_sectors: details.last,
                best_sectors: player.best_sectors,
                timed: details.laps as u32,
                fate: player.fate,
                ruling: player.ruling,
                penalty: player.penalty,
                points: player.points,
                contact: player.contact,
            })
        };
        Board {
            name: self.settings.name.clone(),
            phase: self.phase,
            ends: self.ends(),
            go_at: if self.phase == Phase::Race { self.go_at() } else { 0 },
            laps: self.settings.race_laps,
            has_contact: self.settings.has_contact,
            level: self.settings.level,
            has_qualifying: self.has_qualifying(),
            casters: self.caster_count() as u8,
            minute: self.settings.minute,
            players: self.players.iter().enumerate().filter_map(entry).collect(),
        }
    }

    /// All cars on the road except for this place's.
    pub(super) fn cars_but(&self, own: Option<usize>) -> Vec<Other> {
        let mut others = Vec::with_capacity(MOST_PLAYERS);
        for (place, player) in self.players.iter().enumerate() {
            let Some(player) = player.as_ref().filter(|_| Some(place) != own && self.is_on_road(place)) else { continue };
            others.push(Other {
                place: place as u8,
                epoch: player.epoch as u8,
                is_apart: player.is_apart,
                car: car_bytes(&self.states()[place], &self.inputs[place]),
            });
        }
        others
    }

    /// Of a race and its results.
    pub(super) fn standings(&self) -> Vec<(u8, f64)> {
        let mut standings = Vec::new();
        if let (Some(running), true) = (&self.running, matches!(self.phase, Phase::Race | Phase::Results)) {
            for &place in running.field().order() {
                if self.players[place].as_ref().is_some_and(|player| player.is_racing) {
                    standings.push((place as u8, running.field().runners()[place].progress().metres()));
                }
            }
        }
        standings
    }

    /// What the judge shows this player all the time.
    fn rules(&self, place: usize) -> Rules {
        let field = self.running.as_ref().filter(|_| self.phase == Phase::Race).map(|running| running.field());
        let Some((field, stewards)) = field.and_then(|field| Some((field, field.stewards()?))) else { return Rules::NONE };
        if field.runners()[place].fate() != race::Fate::Racing {
            return Rules { can_be_passed: field.can_be_passed(place), ..Rules::NONE };
        }
        Rules {
            flag: match stewards.flag(place) {
                race::Flag::None => Flag::None,
                race::Flag::Blue => Flag::Blue,
                race::Flag::Yellow { ahead } => Flag::Yellow { ahead },
            },
            is_wrong_way: stewards.is_wrong_way(place),
            outing: match stewards.outing(place) {
                race::Outing::None => Outing::None,
                race::Outing::Off => Outing::Off,
                race::Outing::Back { since } => Outing::Back { since },
                race::Outing::Cleared { at } => Outing::Cleared { at },
            },
            can_be_passed: false,
        }
    }

    fn tell_player(&mut self, place: usize) {
        let is_on_road = self.is_on_road(place);
        let own_place = self.states()[place].chassis.position;
        let is_touchable = |place: usize| self.players[place].as_ref().is_some_and(|player| !player.is_apart);
        let others = self.cars_but(Some(place));
        let mut is_near = others.iter().any(|other| {
            let other = other.place as usize;
            is_touchable(other) && (self.states()[other].chassis.position - own_place).length() < NEAR
        });
        is_near &= self.settings.has_contact && is_touchable(place);
        let state = self.states()[place];
        let (standings, rules) = (self.standings(), self.rules(place));
        let (tick, board) = (self.tick, &self.board);
        let Some(player) = &mut self.players[place] else { return };
        let (to, connection) = (player.address, player.connection);
        let mut packets = Vec::with_capacity(3);
        if is_on_road && (is_near || std::mem::take(&mut player.wants_exact)) {
            let (epoch, input) = (player.epoch, *player.inbox.last());
            packets.push(ToPlayer::Exact(Box::new(Kept { connection, tick, epoch, input, state })));
        }
        packets.extend(board.part_for(connection, player.board));
        let own = Own { epoch: player.epoch, hash: 0, is_apart: player.is_apart };
        packets.push(ToPlayer::News(News {
            connection,
            tick,
            board: board.version,
            margin: player.inbox.take_margin(),
            own: if is_on_road { Some(Own { hash: sim::hash(&state), ..own }) } else { None },
            lap: player.laps.lap,
            rules,
            others,
            standings,
        }));
        for packet in packets {
            self.send(to, &packet);
        }
    }
}
