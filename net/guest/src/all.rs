//! A player's side of a connection, without its sockets and its clock.
//!
//! Whoever runs it hands each packet to `hear`, calls `pass` with the time, calls `drive` once for each tick that is due,
//! and sends what `take_packets` gives. In the time that is left, `work` brings the latest news up to the present. All
//! times are in microseconds since any moment, and never go back.
//!
//! **The own car answers at once.** The game drives it with the same physics and the same numbers as the server, so as
//! a rule both agree to the last bit. If a hash says otherwise, the game asks for the exact state and drives from there
//! with the inputs that it has kept.
//!
//! **All others are shown where they are now.** The server's news are old when they arrive. So the game takes the cars
//! as they were then and drives all of them up to the present, each with its last known input. That happens beside the
//! `Scene` that is shown, a few steps at a time, and then takes its place. What is off then goes in 200 ms.
//!
//! **Whoever broadcasts** has no car and drives nothing. Each tick then only shows the others, and the clock goes by when
//! news arrive.
//!
//! **It doesn't trust the server either.** Any bytes are fine, and the physics refuses states that make no sense.
//!
//! The tests are those of `net/host`, which run both sides on a made-up net.

mod asking;
mod clock;
mod ping;
mod scene;
mod show;

use std::sync::Arc;

use car_file::{Garage, Setup};
use sim::Car;
use tb_types::{ControlInput, Lap, LapTimes, Snapshot};
use track::Track;
use wire::{hands_off, is_newer, rounded, Board, Inputs, Kept, News, Parts, Phase, Play, Refusal, Role, Rules, ToPlayer, ToServer};
use wire::{Values, Wish, BLOCK, BLOCKS, MOST_PLAYERS};

use asking::Asking;
use clock::Clock;
use ping::Ping;
use scene::Scene;
use show::Shown;

/// Who wants to play, and with what.
#[derive(Clone, Debug)]
pub struct Request {
    pub name: String,
    /// Of the program.
    pub version: String,
    /// By `wire::content_of`.
    pub content: u64,
    pub role: Role,
}

#[derive(Clone, Debug)]
pub struct World {
    pub garage: Garage,
    pub track: Arc<Track>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Says hello, and joins.
    Asking,
    Online,
    /// Nothing comes any more. The car is hands off, and the game asks for its old place after a while.
    Lost,
    Offline(Why),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The player wanted to.
    Left,
    NoAnswer,
    Refused(Refusal),
    /// The server's version.
    OtherVersion(String),
    /// The same version, but the car, the track or the physics is another one. Everybody drives this car on this track there,
    /// with this `wire::content_of`.
    Elsewhere { car: String, track: String, content: u64 },
}

/// To whom a packet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// A name may stand for several addresses, and which one works isn't known yet.
    All,
    /// The address with this number.
    One(usize),
}

/// How well the connection does, since the start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub news: u64,
    /// How often the own car wasn't where the server had it, and by how much at most, in m.
    pub corrections: u64,
    pub largest: f64,
    /// Of the server's last news, how many ticks they had to be carried on.
    pub carried: u64,
}

/// Another car, as it is shown.
#[derive(Clone, Copy, Debug)]
pub struct OtherCar<'a> {
    pub place: usize,
    pub snapshot: &'a Snapshot,
    /// 0 to 1. It goes down if nothing is heard of the car, and near the own one if they drive through each other.
    pub visibility: f64,
}

/// In microseconds. Nothing has come for so long, and what follows from it.
const LOST: u64 = 2_000_000;
const ASKS_ANEW: u64 = 5_000_000;
/// The same while the server rests, for then a caster hears of it once a second.
const LOST_AT_REST: u64 = 3_500_000;
/// How often a caster says that they are there.
const WATCHES: u64 = 64_000;
/// Inputs and own states are kept for so many ticks.
const ROOM: usize = 2048;
/// Whoever is further behind than this, in ticks, leaves them out.
const MOST_BEHIND: u64 = 500;

pub struct Guest {
    world: World,
    request: Request,
    stage: Stage,
    asking: Asking,
    now: u64,
    /// The last packet of this server.
    heard: u64,
    connection: u64,
    /// The own one. Casters have none.
    place: Option<usize>,
    joined_at: u64,
    address: usize,

    clock: Clock,
    ping: Ping,
    /// How many ticks the game has driven.
    tick: u64,
    epoch: u32,
    /// By tick.
    inputs: Vec<ControlInput>,
    /// The counts of shifts that the present epoch began with.
    shifts: [u32; 2],
    has_jumped: bool,
    wants_exact: bool,

    cars: Vec<Car>,
    present: Scene,
    /// On its way to the present.
    next: Option<Scene>,
    /// Kept for its memory.
    spare: Option<Scene>,
    /// The latest news that nothing has been made of yet, and the exact state that belongs to them.
    news: Option<News>,
    exact: Option<Box<Kept>>,
    /// Of the news that came last, for what isn't driven: laps and standings.
    latest: Option<News>,
    /// When those came.
    latest_at: u64,
    shown: Shown,

    board: Option<Board>,
    board_version: u32,
    parts: Parts,

    /// When a caster last said that they are there.
    said_at: u64,

    wants_back: Wish,
    /// Wanted by the player, with the number that the server will know it by.
    next_setup: Option<(u32, Values)>,
    is_ready: bool,
    watches: bool,

    packets: Vec<(To, Vec<u8>)>,
    counts: Counts,
}

impl Guest {
    /// It says hello at once. `seed` has to be random.
    pub fn new(request: Request, world: World, seed: u64, now: u64) -> Guest {
        let car = world.garage.car().clone();
        let scene = Scene::new(&car);
        let mut guest = Guest {
            stage: Stage::Asking,
            asking: Asking::new(seed, now),
            now,
            heard: now,
            connection: 0,
            place: None,
            joined_at: 0,
            address: 0,
            clock: Clock::new(clock::EARLY),
            ping: Ping::new(),
            tick: 0,
            epoch: 0,
            inputs: vec![ControlInput::NONE; ROOM],
            shifts: [0; 2],
            has_jumped: false,
            wants_exact: false,
            present: scene.clone(),
            next: None,
            spare: Some(scene),
            news: None,
            exact: None,
            latest: None,
            latest_at: now,
            shown: Shown::new(&car),
            cars: vec![car; MOST_PLAYERS],
            board: None,
            board_version: 0,
            parts: Parts::new(),
            said_at: now,
            wants_back: Wish::None,
            next_setup: None,
            is_ready: false,
            watches: true,
            packets: Vec::new(),
            counts: Counts::default(),
            request,
            world,
        };
        guest.ask();
        guest
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Whether they broadcast, and never have a car.
    pub fn is_caster(&self) -> bool {
        matches!(self.request.role, Role::Caster(_))
    }

    /// The own place on the server, if they drive there.
    pub fn place(&self) -> Option<usize> {
        self.place
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Whether there are ticks to drive. That is also so while the connection is lost.
    pub fn is_connected(&self) -> bool {
        self.connection != 0
    }

    /// How long ago the last tick was due, in microseconds.
    pub fn behind(&self) -> u64 {
        self.clock.behind()
    }

    /// How long it takes until the next one is due.
    pub fn next_in(&self) -> u64 {
        1000 - self.clock.behind().min(1000)
    }

    pub fn board(&self) -> Option<&Board> {
        self.board.as_ref()
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// How long a packet takes to the server and back, in ms. `None` until that is known, while nothing gets through in either
    /// direction, and for casters, who send nothing that the server would tell of.
    pub fn ping(&self) -> Option<u32> {
        self.ping.answer(self.now).filter(|_| self.stage == Stage::Online)
    }

    /// The own car. It is from before, or any car at all, if `has_car` says that there is none now.
    pub fn own(&self) -> &Snapshot {
        &self.shown.of(self.place.unwrap_or(0)).snapshot
    }

    pub fn has_car(&self) -> bool {
        self.place.is_some_and(|place| self.present.is_there(place))
    }

    /// As the physics has it, without what is still to be corrected in the picture.
    pub fn state(&self, place: usize) -> Option<&sim::State> {
        if self.present.is_there(place) { Some(&self.present.states[place]) } else { None }
    }

    /// The car that this place drives, by the setup on the board.
    pub fn car(&self, place: usize) -> &Car {
        &self.cars[place.min(MOST_PLAYERS - 1)]
    }

    pub fn others(&self) -> impl Iterator<Item = OtherCar<'_>> {
        let has_contact = self.board.as_ref().is_some_and(|board| board.has_contact);
        let own = if self.has_car() { Some(self.own().body.position) } else { None };
        let fresh = show::freshness(self.now - self.latest_at.min(self.now));
        let is_own_apart = self.place.is_some_and(|place| self.present.is_apart(place));
        // In a race it says that somebody is in the way or drives the wrong way, so one can see it from far.
        let is_race = self.board.as_ref().is_some_and(|board| board.phase == Phase::Race);
        (0..MOST_PLAYERS).filter(|place| Some(*place) != self.place && self.present.is_there(*place)).map(move |place| {
            let snapshot = &self.shown.of(place).snapshot;
            let is_apart = !has_contact || self.present.is_apart(place) || is_own_apart;
            let distance = own.map(|own| (snapshot.body.position - own).length()).filter(|_| is_apart);
            let solid = distance.map_or(1.0, show::nearness);
            let most = if is_race && self.present.is_apart(place) { show::HALF_CLEAR } else { 1.0 };
            OtherCar { place, snapshot, visibility: fresh * solid.min(most) }
        })
    }

    /// The server's clock for laps, carried on to now.
    pub fn laps(&self) -> LapTimes {
        let entry = self.board.as_ref().and_then(|board| board.player(self.place?));
        let (last, best) = entry.map_or((None, None), |entry| (entry.last, entry.best));
        let lap = match &self.latest {
            Some(News { lap: Lap::Timed { ticks, sector, is_valid }, tick, .. }) => {
                Lap::Timed { ticks: ticks + self.tick.saturating_sub(*tick), sector: *sector, is_valid: *is_valid }
            }
            Some(news) => news.lap,
            None => Lap::None,
        };
        LapTimes { lap, last, best }
    }

    /// In a race: the places from the first to the last, each with how far it has come in m.
    pub fn standings(&self) -> &[(u8, f64)] {
        self.latest.as_ref().map_or(&[], |news| &news.standings)
    }

    /// What the judge of a race shows the driver. While nothing comes from the server, it is nothing.
    pub fn rules(&self) -> Rules {
        self.latest.as_ref().filter(|_| self.stage == Stage::Online).map_or(Rules::NONE, |news| news.rules)
    }

    /// Whether nobody can touch the own car.
    pub fn is_see_through(&self) -> bool {
        self.has_car() && self.place.is_some_and(|place| self.present.is_apart(place))
    }

    /// The server's tick when it last took the player in. What it had decided before is old.
    pub fn joined_at(&self) -> u64 {
        self.joined_at
    }

    /// Whether the own car has been put somewhere else since the last call. The steering filter has to begin afresh then,
    /// and the counts of shifts from 0.
    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.has_jumped)
    }

    /// Onto the road again.
    pub fn put_back(&mut self) {
        if self.wants_back == Wish::None {
            self.wants_back = Wish::PutBack;
        }
    }

    /// To the start on new tyres. In a race it is the same as `put_back`.
    pub fn restart(&mut self) {
        self.wants_back = Wish::Restart;
    }

    /// The server takes it up in practice, and puts the car at the start then.
    pub fn change_setup(&mut self, setup: Values) {
        if self.is_caster() {
            return;
        }
        // The next wish to join has it too.
        if let Role::Driver { setup: own, .. } = &mut self.request.role {
            *own = setup;
        }
        let dealt = self.board.as_ref().and_then(|board| board.player(self.place?)).map_or(0, |entry| entry.setup_number);
        // One that is on its way already has a number, and this one comes after it.
        let last = self.next_setup.map_or(dealt, |(number, _)| if is_newer(number, dealt) { number } else { dealt });
        self.next_setup = Some((last.wrapping_add(1), setup));
    }

    /// Whether what comes next, qualifying or the race, may begin before the time is up.
    pub fn set_ready(&mut self, is_ready: bool) {
        self.is_ready = is_ready;
    }

    /// A program that only drives needn't see the others, which takes most of the time.
    pub fn watch(&mut self, watches: bool) {
        self.watches = watches;
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready
    }

    /// For good. The packets still have to be sent.
    pub fn leave(&mut self) {
        if self.connection != 0 {
            // One of them will arrive, or else the server notices by itself.
            for _ in 0..3 {
                self.send(To::One(self.address), &ToServer::Leave { connection: self.connection });
            }
        }
        self.stage = Stage::Offline(Why::Left);
    }

    pub fn take_packets(&mut self) -> Vec<(To, Vec<u8>)> {
        std::mem::take(&mut self.packets)
    }

    fn send(&mut self, to: To, packet: &ToServer) {
        self.packets.push((to, packet.write()));
    }

    fn run(&mut self, now: u64) {
        let time = now.saturating_sub(self.now);
        self.now += time;
        if self.connection != 0 {
            self.clock.pass(time as f64 / 1000.0);
        }
    }

    /// The time has come this far. It gives how many ticks are due, and `drive` wants to be called for each.
    pub fn pass(&mut self, now: u64) -> u64 {
        self.run(now);
        let silent = self.now - self.heard.min(self.now);
        match self.stage {
            Stage::Offline(_) => return 0,
            Stage::Asking => self.ask(),
            Stage::Online if silent >= if self.is_at_rest() { LOST_AT_REST } else { LOST } => {
                self.stage = Stage::Lost;
                // It may be another way when packets come again.
                self.ping = Ping::new();
            }
            Stage::Lost if silent >= ASKS_ANEW => self.ask_anew(),
            _ => {}
        }
        if self.connection == 0 {
            return 0;
        }
        if self.is_caster() && self.now - self.said_at >= WATCHES {
            self.said_at = self.now;
            self.send(To::One(self.address), &ToServer::Watch { connection: self.connection, board: self.board_version });
        }
        let due = self.clock.due();
        if self.is_at_rest() {
            self.clock.take(due);
            return 0;
        }
        if due > MOST_BEHIND {
            self.clock.take(due - 1);
            self.leave_out(due - 1);
            return 1;
        }
        due
    }

    /// Whether no tick runs on the server, since nobody drives there. A driver is somebody.
    pub fn is_at_rest(&self) -> bool {
        self.is_caster() && self.board.as_ref().is_some_and(|board| board.phase == Phase::Empty)
    }

    /// Ticks that nobody drives. The server says afterwards where the car is.
    fn leave_out(&mut self, ticks: u64) {
        let last = hands_off(self.input(self.tick.saturating_sub(1)));
        self.tick += ticks;
        self.inputs.fill(last);
        self.present.clear();
        if let Some(next) = self.next.take() {
            self.spare = Some(next);
        }
        self.wants_exact = true;
    }

    fn input(&self, tick: u64) -> &ControlInput {
        &self.inputs[tick as usize % ROOM]
    }

    /// The first tick that isn't driven on the brakes.
    fn go_at(&self) -> u64 {
        self.board.as_ref().map_or(0, |board| board.go_at)
    }

    /// The next tick. While the connection is lost, the car is hands off, whatever the input says. A caster's input says
    /// nothing.
    pub fn drive(&mut self, input: &ControlInput) {
        if self.connection == 0 {
            return;
        }
        let [up, down] = self.shifts;
        let counted =
            ControlInput { shift_up: up.wrapping_add(input.shift_up), shift_down: down.wrapping_add(input.shift_down), ..*input };
        let input = if self.stage == Stage::Online { rounded(&counted) } else { hands_off(self.input(self.tick.saturating_sub(1))) };
        let tick = self.tick;
        self.inputs[tick as usize % ROOM] = input;
        self.present.step(&self.cars, &self.world.track, self.place, &input, self.go_at());
        self.shown.after(&self.present, &self.cars, &self.world.track);
        if let Some(place) = self.place {
            self.present.keep_own(place);
        }
        self.tick += 1;
        self.clock.take(1);
        if self.place.is_some() && self.tick % BLOCK as u64 == 0 {
            self.play();
        }
    }

    /// The latest block, and those before it.
    fn play(&mut self) {
        let first = self.tick - BLOCK as u64;
        self.clock.sent(first);
        self.ping.sent(first, self.now);
        let mut blocks = [None; BLOCKS];
        for (age, block) in blocks.iter_mut().enumerate() {
            if let Some(begin) = first.checked_sub((age * BLOCK) as u64) {
                *block = Some(std::array::from_fn(|i| *self.input(begin + i as u64)));
            }
        }
        let is_practice = self.board.as_ref().is_some_and(|board| board.phase == Phase::Practice);
        let wish = match &self.next_setup {
            Some((number, values)) if is_practice => Wish::Setup { number: *number, values: *values },
            _ => self.wants_back.clone(),
        };
        let play = Play {
            connection: self.connection,
            epoch: self.epoch,
            board: self.board_version,
            wants_exact: self.wants_exact,
            is_ready: self.is_ready,
            wish,
            inputs: Inputs { first, blocks },
        };
        self.send(To::One(self.address), &ToServer::Play(play));
    }

    /// A packet from the address with this number.
    pub fn hear(&mut self, now: u64, from: usize, bytes: &[u8]) {
        self.run(now);
        let Some(packet) = ToPlayer::read(bytes) else { return };
        if self.hear_answer(from, &packet) || self.connection == 0 || from != self.address {
            return;
        }
        match packet {
            ToPlayer::Unknown { connection } if connection == self.connection => {
                if matches!(self.stage, Stage::Online | Stage::Lost) {
                    self.ask_anew();
                }
            }
            ToPlayer::News(news) if news.connection == self.connection => {
                self.is_heard();
                self.hear_news(news);
            }
            // A caster has no use for one, and a good server sends them none.
            ToPlayer::Exact(kept) if kept.connection == self.connection && self.place.is_some() => {
                self.is_heard();
                // A good server never sends one that no car could be in.
                if kept.state.is_in_range() && self.exact.as_ref().is_none_or(|exact| exact.tick < kept.tick) {
                    self.exact = Some(kept);
                }
            }
            ToPlayer::Board { connection, version, part, count, bytes } if connection == self.connection => {
                self.is_heard();
                if version > self.board_version {
                    if let Some(whole) = self.parts.add(version, part, count, &bytes) {
                        self.hear_board(version, &whole);
                    }
                }
            }
            _ => {}
        }
    }

    fn is_heard(&mut self) {
        self.heard = self.now;
        if self.stage == Stage::Lost {
            self.stage = Stage::Online;
        }
    }

    fn hear_board(&mut self, version: u32, bytes: &[u8]) {
        let Some(board) = Board::read(bytes) else { return };
        self.board_version = version;
        for entry in &board.players {
            let place = entry.place as usize;
            let is_new = self.board.as_ref().and_then(|old| old.player(place)).is_none_or(|old| old.setup != entry.setup);
            if is_new {
                // As the server fitted it. Fitting it again changes nothing, unless the server is a bad one.
                let garage = &self.world.garage;
                self.cars[place] = garage.car_with(&garage.fit(&Setup { values: entry.setup, ..Setup::new("") }));
                self.shown.change_car(place, &self.cars[place]);
            }
            if Some(place) == self.place {
                let dealt = entry.setup_number;
                self.next_setup = self.next_setup.filter(|(number, _)| *number != dealt);
                if let Some((number, _)) = self.next_setup.as_mut().filter(|(number, _)| !is_newer(*number, dealt)) {
                    *number = dealt.wrapping_add(1);
                }
            }
        }
        // Who was ready for qualifying isn't yet ready for the race.
        let is_new = self.board.as_ref().is_none_or(|old| old.phase != board.phase);
        if board.phase != Phase::Practice && (is_new || board.phase != Phase::Qualifying) {
            self.is_ready = false;
        }
        self.board = Some(board);
        if self.is_at_rest() {
            self.forget_cars();
        }
    }

    /// Nobody drives any more, and maybe no later tick says so.
    fn forget_cars(&mut self) {
        self.news = None;
        self.present.clear();
        if let Some(next) = self.next.take() {
            self.spare = Some(next);
        }
        if let Some(latest) = &mut self.latest {
            (latest.others, latest.standings) = (Vec::new(), Vec::new());
        }
    }

    fn hear_news(&mut self, mut news: News) {
        if self.latest.as_ref().is_some_and(|latest| latest.tick >= news.tick) {
            return;
        }
        self.counts.news += 1;
        if self.is_at_rest() {
            // Some may have been under way for longer than the board.
            (news.others, news.standings) = (Vec::new(), Vec::new());
        }
        if let Some(margin) = news.margin {
            self.clock.heard(margin.ticks, margin.first);
            self.ping.heard(margin, news.tick, self.now);
        }
        // What is due and hasn't been driven yet is no reason: the computer may just have stood still.
        let now = self.tick + self.clock.due();
        if self.place.is_none() {
            // Whatever a bad server says.
            news.own = None;
            if now.abs_diff(news.tick) > MOST_BEHIND {
                // The server has rested or stood still.
                self.start_clock(news.tick);
            }
            self.clock.arrived(self.tick + self.clock.due(), news.tick);
        } else if news.tick > now {
            let ticks = news.tick - now + 2 * BLOCK as u64;
            self.clock.skip(ticks);
            self.leave_out(ticks);
        }
        self.check_own(&news);
        if !self.watches {
            news.others.clear();
        }
        self.latest_at = self.now;
        // News with an exact state wait until something has been made of them.
        let has_exact = |news: &News| self.exact.as_ref().is_some_and(|exact| exact.tick == news.tick);
        if has_exact(&news) || !self.news.as_ref().is_some_and(has_exact) {
            self.news = Some(news.clone());
        }
        self.latest = Some(news);
    }

    /// Whether the own car is what the server says.
    fn check_own(&mut self, news: &News) {
        let Some(own) = news.own else { return };
        let is_same = own.epoch == self.epoch && self.present.own_hash(news.tick) == Some(own.hash);
        let is_here = self.exact.as_ref().is_some_and(|exact| exact.tick == news.tick && exact.epoch == own.epoch);
        self.wants_exact = !is_same && !is_here;
    }

    /// One step towards the present for what the last news said. It gives whether there is more to do. Between two ticks,
    /// call it as long as there is time, and at least three times.
    pub fn work(&mut self) -> bool {
        if self.connection == 0 {
            return false;
        }
        if self.next.is_none() {
            self.begin_next();
        }
        let Some(next) = &mut self.next else { return false };
        if next.tick < self.tick {
            let input = self.inputs[next.tick as usize % ROOM];
            let go_at = self.board.as_ref().map_or(0, |board| board.go_at);
            next.step(&self.cars, &self.world.track, self.place, &input, go_at);
            // It is right, and what the present one kept for this tick may not be.
            if let Some(place) = self.place {
                self.present.keep_own_of(next, place);
            }
        }
        if next.tick >= self.tick {
            self.take_next();
        }
        true
    }

    /// The cars as the news have them.
    fn begin_next(&mut self) {
        // News from the future wait until all has been driven that is due.
        let Some(news) = self.news.take_if(|news| news.tick <= self.tick) else { return };
        if self.tick - news.tick >= ROOM as u64 / 2 {
            return;
        }
        let has_contact = self.board.as_ref().is_some_and(|board| board.has_contact);
        let Some(mut next) = self.spare.take() else { return };
        next.set(&news, &self.cars, self.place, has_contact);
        if let (Some(own), Some(place)) = (news.own, self.place) {
            let exact = self.exact.as_ref().filter(|exact| exact.tick == news.tick && exact.epoch == own.epoch);
            if let Some(exact) = exact {
                next.set_own(place, &exact.state);
                if own.epoch != self.epoch {
                    let input = hands_off(&exact.input);
                    self.epoch = own.epoch;
                    self.jump(place, news.tick, &input);
                }
            } else if let Some(state) = self.present.own(news.tick).filter(|_| own.epoch == self.epoch).copied() {
                next.set_own(place, &state);
            }
        }
        self.counts.carried = self.tick - news.tick;
        self.next = Some(next);
    }

    /// The own car has been put somewhere at this tick, and has been hands off since then.
    fn jump(&mut self, place: usize, tick: u64, input: &ControlInput) {
        for tick in tick.saturating_sub(BLOCK as u64 * BLOCKS as u64)..self.tick {
            self.inputs[tick as usize % ROOM] = *input;
        }
        self.shifts = [input.shift_up, input.shift_down];
        self.has_jumped = true;
        self.wants_back = Wish::None;
        self.present.remove(place);
    }

    fn take_next(&mut self) {
        let Some(mut next) = self.next.take() else { return };
        if let Some(place) = self.place.filter(|place| self.present.is_there(*place)) {
            if next.is_there(place) {
                let off = (self.present.states[place].chassis.position - next.states[place].chassis.position).length();
                if off > 0.0 {
                    self.counts.corrections += 1;
                    self.counts.largest = self.counts.largest.max(off);
                }
            } else if !next.has_known_own {
                // The exact state is on its way, and until then the car is where it was.
                next.set_own(place, &self.present.states[place]);
            }
        }
        next.take_kept(&mut self.present);
        self.shown.jump_to(&next, self.place, self.epoch, &self.cars, &self.world.track);
        self.spare = Some(std::mem::replace(&mut self.present, next));
    }
}
