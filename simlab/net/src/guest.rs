//! A player's side: the own car at once, the others carried on to now, and a clock that runs ahead of the server's.

use codec::Reader;
use math::{Vec3, ZERO};
use sim::State;
use std::time::{Duration, Instant};
use tb_types::ControlInput;

use crate::clock::Clock;
use crate::drive::{Piece, World, PIECE};
use crate::inbox::write_inputs;
use crate::server::{News, PERIOD};
use crate::wire::{read_car, BLOCK};

const ROOM: usize = 4096;
/// In a picture, a car is moved to its new place within about 200 ms, and further than this at once.
const FADE: f64 = 0.985;
const FAR: f64 = 3.0;

struct Other {
    state: State,
    input: ControlInput,
    news: u64,
    /// From where the car is to where it is drawn.
    offset: Vec3,
}

pub struct Shown {
    pub car: usize,
    pub tick: u64,
    pub news: u64,
    pub place: Vec3,
    pub drawn: Vec3,
}

pub struct Correction {
    pub tick: u64,
    pub distance: f64,
}

pub struct Guest<'a> {
    world: &'a World,
    drive: &'a [Piece],
    own: State,
    hashes: Vec<u64>,
    pub tick: u64,
    clock: Clock,
    last_news: u64,
    wants_exact: bool,
    others: Vec<Option<Other>>,
    watches: bool,
    pub shown: Vec<Shown>,
    pub corrections: Vec<Correction>,
    /// Time that the others took.
    pub work: Duration,
    pub longest: Duration,
}

impl<'a> Guest<'a> {
    /// `drift` is how much faster this computer's clock runs than the server's. One that doesn't watch has no others.
    pub fn new(world: &'a World, drive: &'a [Piece], count: usize, drift: f64, watches: bool) -> Guest<'a> {
        Guest {
            world,
            drive,
            own: drive[0].start_at(0),
            hashes: vec![0; ROOM],
            tick: 0,
            clock: Clock::new(drift),
            last_news: 0,
            wants_exact: false,
            others: (0..count).map(|_| None).collect(),
            watches,
            shown: Vec::new(),
            corrections: Vec::new(),
            work: Duration::ZERO,
            longest: Duration::ZERO,
        }
    }

    fn input(&self, tick: u64) -> ControlInput {
        self.drive[tick as usize / PIECE].inputs[tick as usize % PIECE]
    }

    fn advance_own(&mut self, tick: u64) {
        if tick as usize % PIECE == 0 {
            self.own = self.drive[tick as usize / PIECE].start_at(tick);
        }
        let input = self.input(tick);
        let _ = sim::step(&self.world.car, &self.world.track, &mut self.own, &input);
        self.hashes[(tick + 1) as usize % ROOM] = sim::hash(&self.own);
    }

    /// A millisecond of its own time. It gives the packets that have become ready.
    pub fn pass(&mut self) -> Vec<Vec<u8>> {
        self.clock.pass();
        let mut packets = Vec::new();
        while self.clock.is_due() {
            packets.extend(self.step());
        }
        packets
    }

    fn step(&mut self) -> Option<Vec<u8>> {
        self.advance_own(self.tick);
        self.tick += 1;
        if self.watches {
            self.step_others();
        }
        (self.tick % BLOCK as u64 == 0).then(|| {
            let first = self.tick - BLOCK as u64;
            self.clock.sent(first);
            let wants_exact = std::mem::take(&mut self.wants_exact);
            write_inputs(first, wants_exact, |tick| self.input(tick))
        })
    }

    fn step_others(&mut self) {
        let start = Instant::now();
        for (car, other) in self.others.iter_mut().enumerate() {
            let Some(other) = other else { continue };
            let _ = sim::step(&self.world.car, &self.world.track, &mut other.state, &other.input);
            other.offset = other.offset * FADE;
            let place = other.state.chassis.position;
            self.shown.push(Shown { car, tick: self.tick, news: other.news, place, drawn: place + other.offset });
        }
        self.work += start.elapsed();
    }

    pub fn hear(&mut self, news: &News) {
        if self.last_news == 0 {
            // The first news. The way there and back is known from saying hello, but not here, so the margins will tell.
            self.tick = self.tick.max(news.tick + PERIOD);
            for tick in 0..self.tick {
                self.advance_own(tick);
            }
        }
        if let Some((margin, first)) = news.margin {
            self.clock.heard(margin, first);
        }
        self.check_own(news);
        if news.tick > self.last_news {
            self.last_news = news.tick;
            if self.watches {
                let start = Instant::now();
                self.carry(news);
                let took = start.elapsed();
                self.work += took;
                self.longest = self.longest.max(took);
            }
        }
    }

    fn check_own(&mut self, news: &News) {
        if news.tick > self.tick || news.tick + (ROOM as u64) < self.tick {
            return;
        }
        if self.hashes[news.tick as usize % ROOM] == news.own_hash {
            return;
        }
        let Some(exact) = &news.exact else {
            self.wants_exact = true;
            return;
        };
        let before = self.own.chassis.position;
        self.own = *exact;
        self.hashes[news.tick as usize % ROOM] = news.own_hash;
        for tick in news.tick..self.tick {
            self.advance_own(tick);
        }
        let distance = (self.own.chassis.position - before).length();
        self.corrections.push(Correction { tick: self.tick, distance });
    }

    fn carry(&mut self, news: &News) {
        let mut from = Reader::new(&news.cars);
        while from.remaining() > 0 {
            let Some(car) = from.read_u8() else { return };
            let Some((mut state, input)) = read_car(&mut from, &self.world.car, news.tick) else { return };
            for _ in news.tick..self.tick {
                let _ = sim::step(&self.world.car, &self.world.track, &mut state, &input);
            }
            let Some(slot) = self.others.get_mut(car as usize) else { return };
            let drawn = slot.as_ref().map(|old| old.state.chassis.position + old.offset);
            let offset = drawn.map_or(ZERO, |drawn| drawn - state.chassis.position);
            let offset = if offset.length() > FAR { ZERO } else { offset };
            *slot = Some(Other { state, input, news: news.tick, offset });
        }
    }
}
