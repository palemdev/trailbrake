//! A server and its players on a made-up net and with a made-up clock.

use guest::{Guest, OtherCar, Request, Stage as Online, To, Why};
use tb_types::{Aids, ControlInput, Lap, DT};
use wire::MOST_BYTES;

use super::*;

/// The way of packets in one direction.
#[derive(Clone, Copy)]
pub(super) struct Weather {
    /// In microseconds: the least that a packet takes, and up to how much more.
    pub(super) delay: u64,
    pub(super) jitter: u64,
    /// Of 1000 packets.
    pub(super) lost: u64,
    pub(super) twice: u64,
    /// These take 150 ms longer.
    pub(super) late: u64,
}

pub(super) const CALM: Weather = Weather { delay: 10_000, jitter: 0, lost: 0, twice: 0, late: 0 };
pub(super) const ROUGH: Weather = Weather { delay: 25_000, jitter: 20_000, lost: 20, twice: 20, late: 0 };

struct Flying {
    at: u64,
    /// `None` to the server, from this player.
    to: Option<usize>,
    from: Address,
    bytes: Vec<u8>,
}

/// Drives round the oval along a line beside its middle, and shifts gears.
pub(super) struct Hands {
    pub(super) speed: f64,
    pub(super) aside: f64,
    pub(super) ups: u32,
    downs: u32,
    rest: u32,
}

impl Hands {
    pub(super) fn new(speed: f64, aside: f64) -> Hands {
        Hands { speed, aside, ups: 0, downs: 0, rest: 0 }
    }

    pub(super) fn begin(&mut self) {
        *self = Hands::new(self.speed, self.aside);
    }

    pub(super) fn input(&mut self, track: &Track, car: &Snapshot) -> ControlInput {
        let Some(place) = car.place else { return ControlInput { aids: Aids::ALL, ..ControlInput::NONE } };
        let speed = car.body.velocity.length();
        let ahead = track.centre(place.distance + 6.0 + 0.5 * speed);
        let goal = ahead.position + ahead.left * self.aside - car.body.position;
        let own = car.body.orientation.inverse().rotate(goal);
        let steering = (6.0 * own.y / own.dot(own).max(1.0) * 2.4 / 0.5).clamp(-1.0, 1.0);
        self.rest = self.rest.saturating_sub(1);
        if self.rest == 0 && car.engine_speed > 600.0 && car.gear < 5 {
            (self.ups, self.rest) = (self.ups + 1, 400);
        } else if self.rest == 0 && car.engine_speed < 250.0 && car.gear > 1 {
            (self.downs, self.rest) = (self.downs + 1, 400);
        }
        let push = 0.3 * (self.speed - speed);
        ControlInput {
            steering,
            throttle: push.clamp(0.0, 1.0),
            brake: (-0.3 * push).clamp(0.0, 1.0),
            shift_up: self.ups,
            shift_down: self.downs,
            aids: Aids::ALL,
        }
    }
}

pub(super) struct Seat {
    pub(super) guest: Guest,
    pub(super) hands: Hands,
    pub(super) address: Address,
    /// Nothing gets through, in either direction.
    pub(super) is_cut: bool,
    /// Nothing gets through to the server.
    pub(super) is_mute: bool,
    /// Its computer stands still.
    pub(super) is_frozen: bool,
    pub(super) weather: Weather,
}

pub(super) struct Net {
    pub(super) host: Host,
    pub(super) world: World,
    pub(super) seats: Vec<Seat>,
    pub(super) now: u64,
    pub(super) random: Random,
    pub(super) notes: Vec<Note>,
    flying: Vec<Flying>,
    /// How many exact states the server has sent.
    pub(super) exacts: u64,
    /// The server doesn't get to run.
    pub(super) is_frozen: bool,
}

pub(super) const SECOND: u64 = 1000;

impl Net {
    pub(super) fn new(settings: Settings) -> Net {
        Net::on(settings, world())
    }

    /// The computer's drivers take the free places in races.
    pub(super) fn with_opponents(settings: Settings) -> Net {
        let world = world();
        let circuit = Circuit::unpractised(world.track.clone(), world.garage.car());
        Net::on(Settings { opponents: Some(70.0), ..settings }, World { circuit: Some(circuit), ..world })
    }

    fn on(settings: Settings, world: World) -> Net {
        Net {
            host: Host::new(settings, world.clone(), [1, 2], 0),
            world,
            seats: Vec::new(),
            now: 0,
            random: Random(99),
            notes: Vec::new(),
            flying: Vec::new(),
            exacts: 0,
            is_frozen: false,
        }
    }

    pub(super) fn join(&mut self, name: &str, weather: Weather) -> usize {
        self.join_with(name, weather, home(self.seats.len()), [None; 8])
    }

    pub(super) fn join_with(&mut self, name: &str, weather: Weather, address: Address, setup: Values) -> usize {
        let World { version, content, garage, track, .. } = self.world.clone();
        let request = Request { name: String::from(name), version, content, setup };
        let guest = Guest::new(request, guest::World { garage, track }, self.random.next(), self.now);
        let hands = Hands::new(20.0, 1.5 - (self.seats.len() % 3) as f64 * 1.5);
        self.seats.push(Seat { guest, hands, address, is_cut: false, is_mute: false, is_frozen: false, weather });
        self.seats.len() - 1
    }

    /// Another server in its place, which knows nobody.
    pub(super) fn start_anew(&mut self) {
        self.host = Host::new(self.host.settings().clone(), self.world.clone(), [3, 4], self.now);
    }

    fn send(&mut self, weather: Weather, to: Option<usize>, from: Address, bytes: Vec<u8>) {
        assert!(bytes.len() <= MOST_BYTES);
        let copies = if self.random.below(1000) < weather.twice { 2 } else { 1 };
        for _ in 0..copies {
            if self.random.below(1000) < weather.lost {
                continue;
            }
            let mut at = self.now + weather.delay + self.random.below(weather.jitter + 1);
            if weather.late > 0 && self.random.below(1000) < weather.late {
                at += 150_000;
            }
            self.flying.push(Flying { at, to, from, bytes: bytes.clone() });
        }
    }

    /// Milliseconds.
    pub(super) fn run(&mut self, time: u64) {
        for _ in 0..time {
            self.pass();
        }
    }

    /// Until it is so, but no longer than so many milliseconds.
    #[track_caller]
    pub(super) fn run_until(&mut self, most: u64, is_so: impl Fn(&Net) -> bool) -> u64 {
        for time in 0..most {
            if is_so(self) {
                return time;
            }
            self.pass();
        }
        panic!("it didn't come to that in {most} ms");
    }

    pub(super) fn pass(&mut self) {
        self.now += 1000;
        let now = self.now;
        let mut i = 0;
        while i < self.flying.len() {
            if self.flying[i].at > now {
                i += 1;
                continue;
            }
            // Those that arrive in the same millisecond change places.
            let Flying { to, from, bytes, .. } = self.flying.swap_remove(i);
            match to {
                None => self.host.hear(now, from, &bytes),
                Some(seat) if !self.seats[seat].is_cut => self.seats[seat].guest.hear(now, 0, &bytes),
                Some(_) => {}
            }
        }
        if !self.is_frozen {
            self.host.advance(now);
        }
        for (to, bytes) in self.host.take_packets() {
            self.exacts += matches!(wire::ToPlayer::read(&bytes), Some(wire::ToPlayer::Exact(_))) as u64;
            if let Some(seat) = self.seats.iter().position(|seat| seat.address == to) {
                let weather = self.seats[seat].weather;
                self.send(weather, Some(seat), to, bytes);
            }
        }
        self.notes.extend(self.host.take_notes());
        for i in 0..self.seats.len() {
            let Seat { guest, hands, address, is_cut, is_mute, is_frozen, weather } = &mut self.seats[i];
            if *is_frozen {
                continue;
            }
            for _ in 0..guest.pass(now) {
                if guest.take_jump() {
                    hands.begin();
                }
                let input = hands.input(&self.world.track, guest.own());
                guest.drive(&input);
            }
            for _ in 0..12 {
                guest.work();
            }
            let (address, is_cut, weather) = (*address, *is_cut || *is_mute, *weather);
            for (to, bytes) in guest.take_packets() {
                assert!(to == To::All || to == To::One(0));
                if !is_cut {
                    self.send(weather, None, address, bytes);
                }
            }
        }
    }

    pub(super) fn guest(&self, seat: usize) -> &Guest {
        &self.seats[seat].guest
    }

    pub(super) fn is_online(&self, seat: usize) -> bool {
        *self.guest(seat).stage() == Online::Online
    }

    pub(super) fn is_offline(&self, seat: usize, why: Why) -> bool {
        *self.guest(seat).stage() == Online::Offline(why)
    }

    pub(super) fn drives(&self, seat: usize) -> bool {
        self.is_online(seat) && self.guest(seat).has_car()
    }

    /// What the server has at this player's place.
    pub(super) fn player(&self, seat: usize) -> Option<&Player> {
        self.host.players[self.guest(seat).place()].as_ref()
    }

    pub(super) fn stage(&self, seat: usize) -> Option<Stage> {
        self.player(seat).map(|player| player.stage)
    }

    pub(super) fn has_note(&self, is_it: impl Fn(&Note) -> bool) -> bool {
        self.notes.iter().any(is_it)
    }

    /// How far a player has another one's car from where it was at that tick, by the server's own record.
    pub(super) fn other<'a>(&'a self, seat: usize, other: usize) -> Option<OtherCar<'a>> {
        let place = self.guest(other).place();
        self.guest(seat).others().find(|car| car.place == place)
    }

    pub(super) fn is_timed(&self, seat: usize) -> bool {
        matches!(self.guest(seat).laps().lap, Lap::Timed { .. })
    }

    pub(super) fn went(&self, seat: usize) -> f64 {
        self.guest(seat).own().body.velocity.length() * DT
    }
}

/// Each player lives somewhere else.
pub(super) fn home(number: usize) -> Address {
    let mut ip = [0; 16];
    (ip[10], ip[11], ip[12], ip[15]) = (0xff, 0xff, 10, number as u8 + 1);
    Address { ip, port: 5000 + number as u16 }
}
