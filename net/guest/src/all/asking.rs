//! Getting a place on a server, and getting it back.

use wire::{Refusal, ToPlayer, ToServer};

use super::clock::{Clock, AHEAD, EARLY};
use super::ping::Ping;
use super::{Guest, Stage, To, Why};
use wire::Parts;

/// Between two tries, in microseconds.
const AGAIN: u64 = 250_000;
/// For so long the game tries to get in, and to get back.
const PATIENCE: u64 = 5_000_000;
const LONG_PATIENCE: u64 = 60_000_000;
/// After so many tries to join it says hello anew, since a proof gets old.
const MOST_JOINS: u32 = 8;
/// How far ahead of the server the clock begins, besides the way there and back, in ticks.
const LEAD: u64 = 40;

pub(super) struct Asking {
    since: u64,
    /// The last try, or `None` if the next one is due now.
    tried: Option<u64>,
    /// The server that answered, and its proof.
    proof: Option<(usize, u64)>,
    joins: u32,
    number: u64,
    seed: u64,
}

impl Asking {
    pub(super) fn new(seed: u64, now: u64) -> Asking {
        let mut asking = Asking { since: now, tried: None, proof: None, joins: 0, number: 0, seed };
        asking.count();
        asking
    }

    /// Another number, as splitmix64 makes them.
    fn count(&mut self) {
        self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.seed;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        self.number = mixed ^ (mixed >> 31);
    }
}

impl Guest {
    /// Says hello or joins, if it is time to.
    pub(super) fn ask(&mut self) {
        let patience = if self.connection == 0 { PATIENCE } else { LONG_PATIENCE };
        if self.now - self.asking.since >= patience {
            self.stage = Stage::Offline(Why::NoAnswer);
            return;
        }
        if self.asking.tried.is_some_and(|tried| self.now - tried < AGAIN) {
            return;
        }
        self.asking.tried = Some(self.now);
        if self.asking.joins >= MOST_JOINS {
            (self.asking.proof, self.asking.joins) = (None, 0);
        }
        let number = self.asking.number;
        let Some((address, proof)) = self.asking.proof else {
            let to = if self.connection == 0 { To::All } else { To::One(self.address) };
            return self.send(to, &ToServer::Hello { number, version: self.request.version.clone() });
        };
        self.asking.joins += 1;
        let (name, role) = (self.request.name.clone(), self.request.role.clone());
        self.send(To::One(address), &ToServer::Join { number, proof, old: self.connection, name, role });
    }

    /// The connection is gone, but maybe not the place.
    pub(super) fn ask_anew(&mut self) {
        self.stage = Stage::Asking;
        self.asking.count();
        (self.asking.since, self.asking.tried, self.asking.proof, self.asking.joins) = (self.now, None, None, 0);
        self.ask();
    }

    /// Whether the packet was one that only somebody who asks gets.
    pub(super) fn hear_answer(&mut self, from: usize, packet: &ToPlayer) -> bool {
        let is_asking = self.stage == Stage::Asking;
        let own = self.asking.number;
        match packet {
            ToPlayer::Proof(proof) => {
                if !is_asking || proof.number != own || self.asking.proof.is_some() {
                    return true;
                }
                if proof.version != self.request.version {
                    self.stage = Stage::Offline(Why::OtherVersion(proof.version.clone()));
                } else if proof.content != self.request.content {
                    // The files may have other names here, so these don't count.
                    let (car, track, content) = (proof.car.clone(), proof.track.clone(), proof.content);
                    self.stage = Stage::Offline(Why::Elsewhere { car, track, content });
                } else {
                    self.asking.proof = Some((from, proof.proof));
                    self.asking.tried = None;
                    self.ask();
                }
                true
            }
            ToPlayer::Refused { number, why } => {
                let is_known = self.asking.proof.is_some_and(|(address, _)| address == from);
                // To be back before the old place counts as free is a matter of seconds.
                let is_matter_of_time = matches!(
                    why,
                    Refusal::Full | Refusal::TooManyFromHere | Refusal::CastersFull | Refusal::TooManyCodes
                );
                let may_pass = self.connection != 0 && is_matter_of_time;
                if is_asking && is_known && *number == own && !may_pass {
                    self.stage = Stage::Offline(Why::Refused(*why));
                }
                true
            }
            ToPlayer::Accepted { number, connection, place, tick } => {
                let is_known = self.asking.proof.is_some_and(|(address, _)| address == from);
                let is_fitting = place.is_none() == self.is_caster();
                if is_asking && is_known && is_fitting && *number == own && *connection != 0 && *tick < u64::MAX / 4 {
                    self.begin(from, *connection, place.map(usize::from), *tick);
                }
                true
            }
            _ => false,
        }
    }

    /// Online, and without a car until the server says where it is.
    fn begin(&mut self, address: usize, connection: u64, place: Option<usize>, tick: u64) {
        let way = self.now - self.asking.tried.unwrap_or(self.now);
        self.stage = Stage::Online;
        self.heard = self.now;
        (self.address, self.connection, self.place) = (address, connection, place);
        self.joined_at = tick;
        // The first news say where a caster's clock belongs.
        self.start_clock(if place.is_some() { tick + way / 1000 + LEAD } else { tick });
        self.ping = Ping::new();
        self.epoch = 0;
        (self.news, self.exact, self.latest) = (None, None, None);
        (self.board_version, self.parts) = (0, Parts::new());
    }

    /// It is this tick now, and no car is there yet.
    pub(super) fn start_clock(&mut self, tick: u64) {
        self.clock = Clock::new(if self.is_caster() { AHEAD } else { EARLY });
        self.tick = tick;
        self.present.clear();
        if let Some(next) = self.next.take() {
            self.spare = Some(next);
        }
    }
}
