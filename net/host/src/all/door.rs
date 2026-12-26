//! What arrives, and how one gets in.
//!
//! A hello gets a number that only the server can make, from the sender's address and the time. Whoever sends it back
//! gets a place, since they hear what is sent to that address. Until then the server keeps nothing of them.

use std::collections::VecDeque;

use car_file::Setup;
use wire::{clean_name, is_newer, Phase, Play, Proof, Refusal, Stage, ToPlayer, ToServer, Values, Wish, MOST_NAME, MOST_PLAYERS};

use super::gate::Gate;
use super::player::Player;
use super::{Address, Host, Note, TICK};

/// Packets in a second of a player, who sends 62.
const MOST_OF_PLAYER: u32 = 200;
/// In microseconds: in this time, a household may get into places twice as often as it may have places.
const PAUSE: u64 = 10_000_000;
/// A proof is good for this time in microseconds, and up to twice as long.
const WINDOW: u64 = 10_000_000;

impl Address {
    fn is_ipv4(&self) -> bool {
        self.ip[..12] == [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]
    }

    /// What one household has: an IPv4 address, or the first half of an IPv6 one.
    fn home(&self) -> [u8; 16] {
        let mut home = self.ip;
        if !self.is_ipv4() {
            home[8..].fill(0);
        }
        home
    }

    fn words(&self) -> [u64; 3] {
        let word = |from: usize| self.ip[from..from + 8].iter().fold(0, |word, byte| word << 8 | *byte as u64);
        [word(0), word(8), self.port as u64]
    }
}

/// What strangers get answers to. One kind can't use up what another one needs.
pub(super) struct Gates {
    hellos: Gate,
    joins: Gate,
    lost: Gate,
    /// The last times that somebody got into a place, with their home, the oldest first.
    entries: VecDeque<(u64, [u8; 16])>,
}

/// More entries aren't remembered. All places can be filled five times over.
const MOST_ENTRIES: usize = 5 * MOST_PLAYERS;

impl Gates {
    pub(super) fn new() -> Gates {
        Gates { hellos: Gate::new(), joins: Gate::new(), lost: Gate::new(), entries: VecDeque::new() }
    }
}

impl Host {
    /// A packet that has come at this time.
    ///
    /// What has the right connection number comes from the player, and counts towards the limit of that player alone.
    /// Anybody can write the player's address on a packet, but not that number.
    pub fn hear(&mut self, now: u64, from: Address, bytes: &[u8]) {
        self.now = self.now.max(now);
        self.counts.packets += 1;
        let home = self.keys.home(&from.home());
        match ToServer::read(bytes) {
            Some(ToServer::Hello { number, .. }) => {
                if self.gates.hellos.allows(self.now, home) { self.welcome(from, number) } else { self.counts.too_many += 1 }
            }
            Some(ToServer::Join { number, proof, old, name, setup }) => {
                if !self.is_proof(&from, proof) {
                    self.counts.strange += 1;
                } else if !self.gates.joins.allows(self.now, home) {
                    self.counts.too_many += 1;
                } else {
                    self.join(from, number, old, &name, &setup);
                }
            }
            Some(ToServer::Play(play)) => match self.place_from(&from, play.connection) {
                Some(place) => {
                    if self.is_heard(place) {
                        self.play(place, play);
                    }
                }
                None if self.gates.lost.allows(self.now, home) => {
                    // Shorter than any such packet.
                    self.send(from, &ToPlayer::Unknown { connection: play.connection });
                    self.counts.strange += 1;
                }
                None => self.counts.too_many += 1,
            },
            Some(ToServer::Leave { connection }) => match self.place_from(&from, connection) {
                Some(place) => {
                    if let Some(player) = &mut self.players[place] {
                        player.wants_to_leave = true;
                    }
                }
                None => self.counts.strange += 1,
            },
            None => self.counts.damaged += 1,
        }
    }

    /// The place of who has this connection.
    fn place_from(&self, from: &Address, connection: u64) -> Option<usize> {
        self.place_of(|player| player.address == *from && player.connection == connection)
    }

    /// Whether one more packet of this player is within the limit.
    fn is_heard(&mut self, place: usize) -> bool {
        let is_allowed = self.players[place].as_mut().is_some_and(|player| player.rate.allows(self.now, MOST_OF_PLAYER));
        self.counts.too_many += !is_allowed as u64;
        is_allowed
    }

    pub(super) fn send(&mut self, to: Address, packet: &ToPlayer) {
        self.packets.push((to, packet.write()));
    }

    fn welcome(&mut self, from: Address, number: u64) {
        let proof = Proof {
            number,
            version: self.world.version.clone(),
            content: self.world.content,
            name: self.settings.name.clone(),
            players: self.player_count() as u8,
            most_players: self.settings.most_players as u8,
            proof: self.keys.proof(&from.words(), self.now / WINDOW),
        };
        self.send(from, &ToPlayer::Proof(proof));
    }

    fn is_proof(&self, from: &Address, proof: u64) -> bool {
        let window = self.now / WINDOW;
        let is_good = |window: u64| proof == self.keys.proof(&from.words(), window);
        is_good(window) || (window > 0 && is_good(window - 1))
    }

    /// Whether this household may have another go at a place. Who comes and goes all the time would cost a lot of time
    /// otherwise, and each time would have a new limit for their packets.
    fn may_enter(&mut self, from: &Address) -> bool {
        let (now, home) = (self.now, from.home());
        self.gates.entries.retain(|(time, _)| now - time < PAUSE);
        let count = self.gates.entries.iter().filter(|(_, of)| *of == home).count();
        let is_allowed = count < 2 * self.settings.most_per_address;
        self.counts.too_many += !is_allowed as u64;
        is_allowed
    }

    /// Only who got in counts, since who comes back to a full server has to ask many times.
    fn has_entered(&mut self, from: &Address) {
        if self.gates.entries.len() == MOST_ENTRIES {
            self.gates.entries.pop_front();
        }
        self.gates.entries.push_back((self.now, from.home()));
    }

    /// From somebody with a proof.
    fn join(&mut self, from: Address, number: u64, old: u64, name: &str, setup: &Values) {
        // The answer got lost, so the game asks again.
        let again = |player: &Player| player.address == from && player.number == number;
        if let Some(place) = self.place_of(again) {
            return self.accept(place);
        }
        if let Some(place) = self.place_of(|player| old != 0 && player.connection == old) {
            // The game asks again, so one that comes too often is only later.
            if self.may_enter(&from) {
                self.come_back(place, from, number);
            }
            return;
        }
        if !self.may_enter(&from) {
            return;
        }
        // A game that was started anew at the same address, whose old player hasn't gone silent yet.
        if let Some(place) = self.place_of(|player| player.address == from) {
            self.remove(place, super::Leaving::Goodbye);
        }
        let place = match self.free_place(&from) {
            Ok(place) => place,
            Err(why) => return self.refuse(from, number, why),
        };
        let Some(name) = self.free_name(name) else { return self.refuse(from, number, Refusal::Name) };
        // Only now is it sure that they get in.
        if self.players[place].is_some() {
            self.send_home(place);
        }
        let setup = self.fitted(setup);
        self.cars[place] = self.world.garage.car_with(&setup);
        let connection = self.keys.connection();
        let player = Player::new(from, connection, number, name.clone(), setup.values, &self.world, self.now);
        self.players[place] = Some(player);
        self.has_entered(&from);
        self.notes.push(Note::Joined { place, name, from });
        if self.phase == Phase::Empty {
            // Ticks begin again, from now on.
            self.zero = self.now - self.now.min(self.tick * TICK);
            self.enter(Phase::Practice);
        }
        self.accept(place);
    }

    fn place_of(&self, is_it: impl Fn(&Player) -> bool) -> Option<usize> {
        self.players.iter().position(|player| player.as_ref().is_some_and(|player| !player.is_computer && is_it(player)))
    }

    fn accept(&mut self, place: usize) {
        let Some(player) = &self.players[place] else { return };
        let (to, number, connection) = (player.address, player.number, player.connection);
        self.send(to, &ToPlayer::Accepted { number, connection, place: place as u8, tick: self.tick });
    }

    fn refuse(&mut self, to: Address, number: u64, why: Refusal) {
        self.send(to, &ToPlayer::Refused { number, why });
        self.notes.push(Note::Refused { why, from: to });
    }

    /// The right number takes the old place over, also while the old connection still counts.
    fn come_back(&mut self, place: usize, from: Address, number: u64) {
        let connection = self.keys.connection();
        let Some(player) = &mut self.players[place] else { return };
        (player.address, player.number, player.connection) = (from, number, connection);
        player.heard = self.now;
        player.board = 0;
        player.wants_exact = true;
        if player.stage == Stage::Away {
            player.stage = Stage::Present;
        }
        self.notes.push(Note::CameBack { place, name: player.name.clone() });
        self.has_entered(&from);
        self.accept(place);
    }

    fn free_place(&self, from: &Address) -> Result<usize, Refusal> {
        let from_here = self.people().filter(|player| player.address.home() == from.home()).count();
        if self.player_count() >= self.settings.most_players {
            return Err(Refusal::Full);
        }
        if from_here >= self.settings.most_per_address {
            return Err(Refusal::TooManyFromHere);
        }
        self.players.iter().position(|player| player.is_none()).or(self.last_computer()).ok_or(Refusal::Full)
    }

    /// A second "Anna" becomes "Anna 2". `None` if nothing of the name can be shown.
    pub(super) fn free_name(&self, name: &str) -> Option<String> {
        let name = clean_name(name, MOST_NAME);
        if name.is_empty() {
            return None;
        }
        let is_free = |name: &str| self.players.iter().flatten().all(|player| player.name != name);
        if is_free(&name) {
            return Some(name);
        }
        (2..MOST_PLAYERS + 2)
            .map(|number| {
                let end = format!(" {number}");
                format!("{}{end}", clean_name(&name, MOST_NAME - end.len()))
            })
            .find(|name| is_free(name))
    }

    /// The nearest setup that the car may drive with, so that nobody can bring a faster car.
    pub(super) fn fitted(&self, values: &Values) -> Setup {
        self.world.garage.fit(&Setup { values: *values, ..Setup::new("") })
    }

    fn play(&mut self, place: usize, play: Play) {
        let (now, tick, is_practice) = (self.now, self.tick, self.phase == Phase::Practice);
        let Some(player) = &mut self.players[place] else { return };
        let Play { epoch, board, wants_exact, is_ready, wish, inputs, .. } = play;
        player.heard = now;
        player.has_driven = true;
        player.board = board;
        player.wants_exact |= wants_exact;
        player.is_ready = is_ready;
        if player.stage == Stage::Away {
            // Its computer stood still, or only this direction was cut, so the game may not know that it was away.
            player.stage = Stage::Present;
            player.wants_exact = true;
            self.notes.push(Note::CameBack { place, name: player.name.clone() });
        }
        player.inbox.measure(&inputs, tick);
        let is_present = epoch == player.epoch;
        if is_present {
            player.inbox.add(&inputs, tick);
        }
        match wish {
            Wish::None => {}
            Wish::PutBack | Wish::Restart if !is_present => {}
            // It is repeated, also after it has been dealt with, and old packets can come late.
            Wish::Setup { number, .. } if !is_newer(number, player.setup_number) || !is_practice => {}
            _ => player.wish = wish,
        }
    }
}
