//! What each player hears, every 32 ticks.

use tb_types::LapTime;
use wire::{car_bytes, Board, Entry, Kept, News, Other, Own, Parts, Phase, ToPlayer, PERIOD};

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
}

impl Host {
    /// Players take turns within the 32 ticks, so that the packets don't all go at once.
    pub(super) fn tell(&mut self, is_news: bool) {
        let turn = self.tick % PERIOD;
        if turn == 0 {
            self.post();
        }
        if !is_news || turn % 2 != 0 || self.phase == Phase::Empty {
            return;
        }
        let place = turn as usize / 2;
        if self.players.get(place).and_then(|player| player.as_ref()).is_some_and(|player| !player.is_computer) {
            self.tell_player(place);
        }
    }

    /// A new version of the board, if anything on it has changed.
    fn post(&mut self) {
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
            Some(Entry {
                place: place as u8,
                stage: player.stage,
                name: player.name.clone(),
                setup: player.setup,
                setup_number: player.setup_number,
                is_ready: player.is_ready,
                best: player.best,
                last: player.last.map(|LapTime { ticks, is_valid }| LapTime { ticks, is_valid }),
                fate: player.fate,
            })
        };
        Board {
            name: self.settings.name.clone(),
            phase: self.phase,
            ends: self.ends(),
            go_at: if self.phase == Phase::Race { self.go_at() } else { 0 },
            laps: self.settings.race_laps,
            has_contact: self.settings.has_contact,
            players: self.players.iter().enumerate().filter_map(entry).collect(),
        }
    }

    fn tell_player(&mut self, place: usize) {
        let is_on_road = self.is_on_road(place);
        let own_place = self.states()[place].chassis.position;
        let is_touchable = |place: usize| self.players[place].as_ref().is_some_and(|player| !player.is_apart);
        let mut others = Vec::with_capacity(wire::MOST_PLAYERS);
        let mut is_near = false;
        for (other, player) in self.players.iter().enumerate() {
            let Some(player) = player.as_ref().filter(|_| other != place && self.is_on_road(other)) else { continue };
            let state = &self.states()[other];
            others.push(Other {
                place: other as u8,
                epoch: player.epoch as u8,
                is_apart: player.is_apart,
                car: car_bytes(state, &self.inputs[other]),
            });
            is_near |= is_touchable(other) && (state.chassis.position - own_place).length() < NEAR;
        }
        is_near &= self.settings.has_contact && is_touchable(place);
        let state = self.states()[place];
        let mut standings = Vec::new();
        if let (Some(running), true) = (&self.running, matches!(self.phase, Phase::Race | Phase::Results)) {
            for &place in running.field().order() {
                if self.players[place].as_ref().is_some_and(|player| player.is_racing) {
                    standings.push((place as u8, running.field().runners()[place].progress().metres()));
                }
            }
        }
        let tick = self.tick;
        let Posted { version, parts, turn, .. } = &self.board;
        let Some(player) = &mut self.players[place] else { return };
        let (to, connection) = (player.address, player.connection);
        let mut packets = Vec::with_capacity(3);
        if is_on_road && (is_near || std::mem::take(&mut player.wants_exact)) {
            let (epoch, input) = (player.epoch, *player.inbox.last());
            packets.push(ToPlayer::Exact(Box::new(Kept { connection, tick, epoch, input, state })));
        }
        if player.board != *version && !parts.is_empty() {
            let part = turn % parts.len();
            let (count, bytes) = (parts.len() as u8, parts[part].clone());
            packets.push(ToPlayer::Board { connection, version: *version, part: part as u8, count, bytes });
        }
        let own = Own { epoch: player.epoch, hash: 0, is_apart: player.is_apart };
        packets.push(ToPlayer::News(News {
            connection,
            tick,
            board: *version,
            margin: player.inbox.take_margin(),
            own: if is_on_road { Some(Own { hash: sim::hash(&state), ..own }) } else { None },
            lap: player.laps.lap,
            others,
            standings,
        }));
        for packet in packets {
            self.send(to, &packet);
        }
    }
}
