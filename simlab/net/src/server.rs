//! The server's side: it drives every car from the inputs that have arrived, and tells each player how the cars stand.

use codec::Writer;
use math::Vec3;
use sim::State;

use crate::drive::{Piece, World, PIECE};
use crate::inbox::Inbox;
use crate::wire::write_car;

/// Ticks between two packets to a player.
pub const PERIOD: u64 = 32;

/// What a player gets. The whole state of its own car goes as a second packet, whose bytes `sim/replay` already has.
pub struct News {
    pub tick: u64,
    pub own_hash: u64,
    /// How many ticks before its turn the newest block came, at the least since the last news, and the block's first tick.
    pub margin: Option<(i64, u64)>,
    /// Of the other cars, each after its number.
    pub cars: Vec<u8>,
    pub exact: Option<State>,
}

/// Type, connection, tick, hash, margin and its tick, the board's version, and when the lap began.
pub const NEWS_HEAD: usize = 1 + 8 + 4 + 8 + 2 + 4 + 1 + 4;
/// Of a whole state, with the head of its packet.
pub const EXACT: usize = 675;

struct Place {
    state: State,
    inbox: Inbox,
}

pub struct Server<'a> {
    world: &'a World,
    drives: &'a [Vec<Piece>],
    places: Vec<Place>,
    pub tick: u64,
    /// Where each car was after each tick.
    pub truth: Vec<Vec<Vec3>>,
    /// Ticks without the input that belongs to them, from the tick on from which it counts.
    pub late: u64,
    pub counts_from: u64,
    pub refused: u64,
}

impl<'a> Server<'a> {
    pub fn new(world: &'a World, drives: &'a [Vec<Piece>]) -> Server<'a> {
        let place = |drive: &Vec<Piece>| Place {
            state: drive[0].start_at(0),
            inbox: Inbox::new(drive[0].inputs[0]),
        };
        let truth = drives.iter().map(|drive| vec![drive[0].start.chassis.position]).collect();
        Server { world, drives, places: drives.iter().map(place).collect(), tick: 0, truth, late: 0, counts_from: 0, refused: 0 }
    }

    pub fn hear(&mut self, player: usize, packet: &[u8]) {
        if self.places[player].inbox.read(packet, self.tick).is_none() {
            self.refused += 1;
        }
    }

    pub fn step(&mut self) {
        let tick = self.tick;
        for (i, place) in self.places.iter_mut().enumerate() {
            if tick as usize % PIECE == 0 {
                place.state = self.drives[i][tick as usize / PIECE].start_at(tick);
            }
            let (input, is_late) = place.inbox.take(tick);
            self.late += (is_late && tick >= self.counts_from) as u64;
            let _ = sim::step(&self.world.car, &self.world.track, &mut place.state, &input);
            self.truth[i].push(place.state.chassis.position);
        }
        self.tick += 1;
    }

    pub fn news(&mut self, player: usize) -> News {
        let mut to = Writer::new();
        for (i, place) in self.places.iter().enumerate().filter(|(i, _)| *i != player) {
            to.write_u8(i as u8);
            write_car(&mut to, &place.state, &place.inbox.last);
        }
        let place = &mut self.places[player];
        News {
            tick: self.tick,
            own_hash: sim::hash(&place.state),
            margin: place.inbox.margin.take(),
            cars: to.finish(),
            exact: std::mem::take(&mut place.inbox.wants_exact).then_some(place.state),
        }
    }
}
