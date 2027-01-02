//! A drive with others on a server, on the car's thread. All that counts is decided there, and `guest` has the player's
//! side of it. This gives that the driver's orders at the right time, and says what there is to see.
//!
//! It knows neither a socket nor a clock. `run` in `all.rt` has both, and hands over what arrives.
//!
//! Whoever broadcasts has no car, and all that drive are others to them. Who of these is in the picture is for `game` to
//! say, as with a race of the computer's drivers.
//!
//! There is no pause: in place of one the car rolls with nobody at the wheel. Nothing is recorded, and there are no notes
//! of laps, since only a drive alone counts there.

use std::sync::Arc;

use guest::{Guest, Request, Stage, To, Why, World};
use race::{limit_for, Charge, Fate, Finish, Flag, Kind, Outing, Ruling, What, MOST_CARS};
use sim::Observer;
use tb_types::{ControlInput, LapTime, RawInput, Road, Snapshot};
use timing::Details;
use wheel::Steering;
use wheel_seat::Feel;
use wire::{Board, Contact, Entry, Level, Phase};

use super::cockpit::CarNow;
use super::course::Course;
use super::engine::{Engine, News, Orders, Packets, IDLE};
use super::hands::Hands;
use super::notes::Note;
use super::others::Seen;
use super::practice::PracticeNow;
use super::racer::{RaceNow, RulesNow, Standing, NOBODY};
use super::runner::{speed_of, steering_of};
use super::tape::Jump;
use super::Timing;

/// Whom one wants to play with, and as whom.
pub struct Invitation {
    pub request: Request,
    pub world: World,
    pub place: link::Place,
}

/// How the connection is.
#[derive(Clone, Debug, PartialEq)]
pub enum Connection {
    /// Its name is being looked up.
    LookingUp,
    Asking,
    Online,
    /// Nothing comes any more. The car is hands off, and the game asks for its old place.
    Lost,
    Over(End),
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    /// In words.
    NotFound(String),
    Because(Why),
}

/// What changes more rarely than the cars.
#[derive(Clone, Debug, PartialEq)]
pub struct OnlineNow {
    pub connection: Connection,
    /// The player's, which is also the number of their car. `None` for whoever broadcasts, and before there is one.
    pub place: Option<usize>,
    /// Whether they broadcast.
    pub is_caster: bool,
    /// `None` until the server has sent it.
    pub board: Option<Arc<Board>>,
    /// How long a packet takes to the server and back, in ms. `None` while nobody knows, and for whoever broadcasts.
    pub ping: Option<u32>,
    /// The server's present tick, which `Board::ends` goes by.
    pub tick: u64,
    /// Whose car the picture follows, if that isn't the player's own.
    pub followed: Option<usize>,
    /// In a race: from the first to the last, how far each has come in m.
    pub standings: Vec<(u8, f64)>,
}

impl OnlineNow {
    /// The player's line on the board.
    pub fn own(&self) -> Option<&Entry> {
        self.board.as_ref().and_then(|board| board.player(self.place?))
    }

    pub fn phase(&self) -> Phase {
        self.board.as_ref().map_or(Phase::Empty, |board| board.phase)
    }
}

/// Steps of the other cars in one turn, at 12 cars about a quarter of a millisecond.
const WORK: usize = 6;
/// Between two looks at the socket, in microseconds.
const LOOK: u64 = 1000;
/// So often `OnlineNow` is new, also if nothing but the time has changed, in ticks.
const REFRESH: u64 = 100;
/// While the own car is put somewhere, the game has none for a moment. The picture then stays as it was for so many ticks.
const GAP: u64 = 300;
/// While the server rests, a caster has a new look so often, in microseconds.
const LOOK_AT_REST: u64 = 100_000;

pub(super) struct Online {
    /// `None` while the name is looked up.
    guest: Option<Guest>,
    invitation: Option<(Request, World)>,
    failure: Option<String>,
    hands: Hands,
    /// Of the player's car, or of the usual one until there is one.
    steering: Steering,
    /// A car at the start line, until there is another one to see.
    standing: Snapshot,
    /// Whose car is seen, in which of its epochs, and how many there were.
    seen: (Option<usize>, u64),
    epoch: u64,
    followed: Option<usize>,
    /// Ticks since the own car was there.
    missing: u64,
    last_lap: Option<LapTime>,
    laps: u64,
    /// The last ruling about the player that is news to them, and how many there were.
    ruling: Option<wire::Ruling>,
    rulings: u32,
    /// The same of contacts that gave points.
    contact: Option<Contact>,
    contacts: u32,
    /// The phase in the last turn, and whether "Ready" is still that of an earlier one.
    ready_in: Option<Phase>,
    is_ready_old: bool,
    has_more: bool,
    board: Option<Arc<Board>>,
    told: Option<Arc<OnlineNow>>,
    is_told: bool,
    /// When a caster at rest gets the next look.
    look_at: u64,
    is_caster: bool,
    /// Stays empty.
    no_notes: Vec<Note>,
    steps: u64,
}

impl Online {
    pub(super) fn new(request: Request, world: World) -> Online {
        let car = world.garage.car();
        let stand = world.track.start();
        let state = sim::standing(car, &*world.track, stand.point, stand.facing);
        let standing = Observer::new(car).begin(car, &*world.track, &state);
        Online {
            guest: None,
            failure: None,
            hands: Hands::new(&sim::info_in(car, world.track.weather())),
            steering: steering_of(car),
            standing,
            seen: (None, 0),
            epoch: 0,
            followed: None,
            missing: GAP,
            last_lap: None,
            laps: 0,
            ruling: None,
            rulings: 0,
            contact: None,
            contacts: 0,
            ready_in: None,
            is_ready_old: false,
            has_more: false,
            board: None,
            told: None,
            is_told: false,
            look_at: 0,
            is_caster: matches!(request.role, wire::Role::Caster(_)),
            no_notes: Vec::new(),
            steps: 0,
            invitation: Some((request, world)),
        }
    }

    pub(super) fn news(&self, at: u64) -> News {
        let laps = match &self.guest {
            Some(guest) => guest.laps(),
            None => tb_types::LapTimes { lap: tb_types::Lap::None, last: None, best: None },
        };
        News {
            snapshot: Snapshot { epoch: self.epoch, ..*self.picture() },
            at,
            is_faulted: false,
            laps: Some(laps),
            details: Details { laps: self.laps, ..Details::NONE },
            last_jump: if self.epoch == 0 { Jump::Start } else { Jump::Recovery },
            reloads: 0,
            has_rolled_over: self.guest.as_ref().is_some_and(|guest| {
                guest.has_car() && guest.place().and_then(|place| guest.state(place)).is_some_and(sim::has_rolled_over)
            }),
            has_car: self.seen_car().is_some(),
            race: self.race(),
            practice: PracticeNow::Off,
            has_no_pause: self.is_caster || self.seen.0.is_some(),
        }
    }

    /// What is in the middle of the picture. Without a car, that is one that stands at the start.
    fn picture(&self) -> &Snapshot {
        self.seen_car().unwrap_or(&self.standing)
    }

    /// The player's car, also if it has only just gone, or the one that is followed.
    fn seen_car(&self) -> Option<&Snapshot> {
        let guest = self.guest.as_ref().filter(|_| !self.is_caster)?;
        if self.missing < GAP {
            return Some(guest.own());
        }
        guest.others().find(|other| Some(other.place) == self.followed).map(|other| other.snapshot)
    }

    /// Whom to look at. It stays with one car as long as that is there.
    fn look(&mut self) {
        let Some(guest) = self.guest.as_ref().filter(|_| !self.is_caster) else { return };
        self.missing = if guest.has_car() { 0 } else { self.missing + 1 };
        let place = if self.missing < GAP {
            self.followed = None;
            guest.place()
        } else {
            if !guest.others().any(|other| Some(other.place) == self.followed) {
                self.followed = guest.others().next().map(|other| other.place);
            }
            self.followed
        };
        let now = (place, self.picture().epoch);
        if now != self.seen {
            self.seen = now;
            self.epoch += 1;
        }
    }

    fn follow_next(&mut self) {
        let Some(guest) = &self.guest else { return };
        let after = guest.others().map(|other| other.place).find(|place| Some(*place) > self.followed);
        self.followed = after.or(guest.others().next().map(|other| other.place));
    }

    /// The race as the display of one against the computer has it.
    fn race(&self) -> Option<RaceNow> {
        let (Some(guest), Some(board)) = (&self.guest, &self.board) else { return None };
        let has_begun = guest.tick() >= board.go_at;
        let phase = match board.phase {
            // The viewers' graphics are there in practice too.
            Phase::Empty | Phase::Practice | Phase::Qualifying if self.is_caster => race::Phase::Ready,
            Phase::Empty | Phase::Practice | Phase::Qualifying => return None,
            Phase::Countdown => race::Phase::Ready,
            Phase::Race if !has_begun => race::Phase::Lights,
            Phase::Race => race::Phase::Racing,
            Phase::Results => race::Phase::Over,
        };
        let fate = |entry: &Entry| match entry.fate {
            wire::Fate::None => Fate::Empty,
            wire::Fate::Racing if !has_begun => Fate::Held,
            wire::Fate::Racing if entry.stage == wire::Stage::Away => Fate::Waiting { since: 0 },
            wire::Fate::Racing => Fate::Racing,
            wire::Fate::Finished { ticks, laps } => Fate::Finished(Finish { ticks, past: 0.0, laps }),
            wire::Fate::Out => Fate::Out,
            // Since when is the server's to know.
            wire::Fate::Disqualified => Fate::Disqualified { since: 0 },
        };
        let mut order = [None; MOST_CARS];
        let is_race = !matches!(board.phase, Phase::Empty | Phase::Practice | Phase::Qualifying);
        let cars = if is_race { places(board, guest.standings()) } else { Vec::new() };
        for (row, (place, metres)) in order.iter_mut().zip(cars) {
            let entry = board.player(place);
            let (penalty, points) = entry.map_or((0, 0), |entry| (entry.penalty, entry.points));
            *row = Some(Standing { number: place, fate: entry.map_or(Fate::Empty, fate), metres, penalty, points });
        }
        let time = guest.tick().saturating_sub(board.go_at);
        let player = guest.place().unwrap_or(NOBODY);
        let rules = self.rules(guest, board);
        let can_be_passed = board.phase == Phase::Race && guest.rules().can_be_passed;
        Some(RaceNow { phase, time, laps: board.laps, player, are_results_open: false, can_be_passed, rules, order })
    }

    /// What the server's judge has to say to the player.
    fn rules(&self, guest: &Guest, board: &Board) -> RulesNow {
        if board.phase != Phase::Race || self.is_caster {
            return RulesNow::NONE;
        }
        let wire::Rules { flag, is_wrong_way, outing, can_be_passed: _ } = guest.rules();
        let own = guest.place().and_then(|place| board.player(place));
        RulesNow {
            flag: match flag {
                wire::Flag::None => Flag::None,
                wire::Flag::Blue => Flag::Blue,
                wire::Flag::Yellow { ahead } => Flag::Yellow { ahead },
            },
            is_wrong_way,
            is_see_through: board.level != Level::Off && guest.is_see_through(),
            has_penalties: board.level == Level::Penalties,
            charge: self.contact.map(|contact| Charge {
                // As with rulings.
                number: self.contacts,
                time: contact.tick.saturating_sub(board.go_at),
                // How hard it was, only the server knows.
                what: What::Contact { other: contact.other as usize, speed: 0.0 },
                points: contact.points as u32,
            }),
            limit: if board.level == Level::Off { 0 } else { limit_for(board.laps) },
            has_black_flag: guest.has_car() && own.is_some_and(|own| own.fate == wire::Fate::Disqualified),
            outing: match outing {
                wire::Outing::None => Outing::None,
                wire::Outing::Off => Outing::Off,
                wire::Outing::Back { since } => Outing::Back { since },
                wire::Outing::Cleared { at } => Outing::Cleared { at },
            },
            ruling: self.ruling.map(|ruling| Ruling {
                // The server's judge counts afresh in each race, and the game doesn't.
                number: self.rulings,
                time: ruling.tick.saturating_sub(board.go_at),
                car: guest.place().unwrap_or(NOBODY),
                kind: Kind::Gain { seconds: ruling.gained as f64 * tb_types::DT },
            }),
        }
    }

    /// A ruling is told once, however often the board comes, and not to somebody who has joined since.
    fn hear_ruling(&mut self) {
        let Some(guest) = &self.guest else { return };
        let own = self.board.as_ref().and_then(|board| board.player(guest.place()?)).and_then(|entry| entry.ruling);
        let own = own.filter(|ruling| ruling.tick >= guest.joined_at());
        if own != self.ruling {
            self.rulings += own.is_some() as u32;
            self.ruling = own;
        }
    }

    /// The same for contacts, but one that got worse is told once more, under its old number.
    fn hear_contact(&mut self) {
        let Some(guest) = &self.guest else { return };
        let own = self.board.as_ref().and_then(|board| board.player(guest.place()?)).and_then(|entry| entry.contact);
        let own = own.filter(|contact| contact.tick >= guest.joined_at());
        if own.map(|contact| contact.tick) != self.contact.map(|contact| contact.tick) {
            self.contacts += own.is_some() as u32;
        }
        self.contact = own;
    }

    fn connection(&self) -> Connection {
        match (&self.guest, &self.failure) {
            (_, Some(failure)) => Connection::Over(End::NotFound(failure.clone())),
            (None, None) => Connection::LookingUp,
            (Some(guest), None) => match guest.stage() {
                Stage::Asking => Connection::Asking,
                Stage::Online => Connection::Online,
                Stage::Lost => Connection::Lost,
                Stage::Offline(why) => Connection::Over(End::Because(why.clone())),
            },
        }
    }

    /// Notices what has changed for the pages.
    fn tell(&mut self) {
        let connection = self.connection();
        let tick = self.guest.as_ref().map_or(0, |guest| guest.tick());
        let place = self.guest.as_ref().and_then(|guest| guest.place());
        let board = self.guest.as_ref().and_then(|guest| guest.board());
        let has_same_board = board == self.board.as_deref();
        if let Some(told) = &self.told {
            let is_recent = tick >= told.tick && tick < told.tick + REFRESH;
            if has_same_board && is_recent && told.connection == connection && told.place == place && told.followed == self.followed {
                return;
            }
        }
        if !has_same_board {
            self.board = board.map(|board| Arc::new(board.clone()));
        }
        self.hear_ruling();
        self.hear_contact();
        let last = self.board.as_ref().and_then(|board| board.player(place?)).and_then(|entry| entry.last);
        if last != self.last_lap {
            self.laps += last.is_some() as u64;
            self.last_lap = last;
        }
        let standings = self.guest.as_ref().map_or(Vec::new(), |guest| guest.standings().to_vec());
        let board = self.board.clone();
        let ping = self.guest.as_ref().and_then(|guest| guest.ping());
        self.told = Some(Arc::new(OnlineNow { connection, place, is_caster: self.is_caster, board, ping, tick, followed: self.followed, standings }));
        self.is_told = false;
    }
}

/// Who is where, with how far they have come. Once the race is over, the server only says how each did.
fn places(board: &Board, standings: &[(u8, f64)]) -> Vec<(usize, f64)> {
    if !standings.is_empty() {
        return standings.iter().map(|(place, metres)| (*place as usize, *metres)).collect();
    }
    let mut racers: Vec<&Entry> = board.players.iter().filter(|entry| entry.fate != wire::Fate::None).collect();
    racers.sort_by_key(|entry| match entry.fate {
        wire::Fate::Finished { ticks, laps } => (0, u32::MAX - laps, Finish { ticks, past: 0.0, laps }.ticks_with(entry.penalty)),
        wire::Fate::Racing => (1, 0, 0),
        wire::Fate::Disqualified => (3, 0, 0),
        _ => (2, 0, 0),
    });
    racers.iter().map(|entry| (entry.place as usize, 0.0)).collect()
}

impl Engine for Online {
    fn turn(&mut self, now: u64, orders: Orders) -> Option<News> {
        let Some(guest) = &mut self.guest else {
            self.tell();
            return None;
        };
        // The game takes back what was said for the phase before, but only with its next picture. Until then it doesn't count,
        // or else those who were ready for qualifying would end it at once.
        let phase = guest.board().map(|board| board.phase);
        if self.ready_in.is_some() && phase != self.ready_in {
            self.is_ready_old = true;
        }
        self.ready_in = phase;
        self.is_ready_old &= orders.is_ready;
        guest.set_ready(orders.is_ready && !self.is_ready_old);
        if let Some(values) = orders.next_setup {
            guest.change_setup(values);
        }
        if orders.wants_reset {
            guest.restart();
        }
        let wants_other = orders.wants_recovery && !guest.has_car() && !self.is_caster;
        if orders.wants_recovery {
            guest.put_back();
        }
        let is_due = guest.pass(now) > 0;
        if let Some(place) = guest.place() {
            self.steering = steering_of(guest.car(place));
        }
        if guest.take_jump() {
            self.hands.begin(&orders.raw);
        }
        if is_due {
            let raw = if orders.is_paused {
                self.hands.ignore_shifts(&orders.raw);
                RawInput { shift_up: orders.raw.shift_up, shift_down: orders.raw.shift_down, ..nobody(&orders.raw) }
            } else {
                orders.raw
            };
            let input = if self.is_caster { ControlInput::NONE } else { self.hands.control(&raw, guest.own()) };
            guest.drive(&input);
            self.steps += 1;
        }
        self.has_more = true;
        for _ in 0..WORK {
            if !guest.work() {
                self.has_more = false;
                break;
            }
        }
        let at = now.saturating_sub(guest.behind());
        // No tick runs then, but the cars that have left have to go.
        let has_look = guest.is_at_rest() && now >= self.look_at;
        if has_look {
            self.look_at = now + LOOK_AT_REST;
        }
        if wants_other {
            self.follow_next();
        }
        self.tell();
        if !is_due && !has_look {
            return None;
        }
        self.look();
        Some(self.news(at))
    }

    fn next_turn(&self, now: u64) -> u64 {
        match &self.guest {
            Some(_) if self.has_more => now,
            Some(guest) if guest.is_connected() => now + guest.next_in().min(LOOK),
            _ => now + IDLE,
        }
    }

    /// The server hears of it, if the packets still go out.
    fn finish(&mut self) {
        if let Some(guest) = &mut self.guest {
            guest.leave();
        }
    }

    /// None, as said at the top.
    fn fresh_notes(&mut self) -> &mut Vec<Note> {
        &mut self.no_notes
    }

    fn see_others(&self, others: &mut Vec<Seen>) {
        others.clear();
        let Some(guest) = &self.guest else { return };
        for other in guest.others() {
            if Some(other.place) != self.followed {
                let (number, snapshot) = (other.place, *other.snapshot);
                others.push(Seen { number, is_there: true, snapshot, solid: other.visibility, laps: None, details: None });
            }
        }
    }

    /// A wheel feels only the player's own car, and only while the server hears what the player does.
    fn car(&self) -> CarNow {
        let driven = self.guest.as_ref().filter(|guest| guest.has_car() && *guest.stage() == Stage::Online);
        let feel = driven.map(|guest| Feel { rack_force: guest.own().rack_force, speed: speed_of(guest.own()) });
        CarNow { steering: self.steering, epoch: self.epoch, feel }
    }

    fn timing(&self) -> Timing {
        Timing { steps: self.steps, ..Timing::NONE }
    }

    fn connect(&mut self, now: u64, seed: u64) {
        if let Some((request, world)) = self.invitation.take() {
            self.guest = Some(Guest::new(request, world, seed, now));
        }
    }

    fn fail(&mut self, message: String) {
        self.failure = Some(message);
    }

    fn hear(&mut self, now: u64, from: usize, bytes: &[u8]) {
        if let Some(guest) = &mut self.guest {
            guest.hear(now, from, bytes);
        }
    }

    fn take_packets(&mut self) -> Packets {
        let Some(guest) = &mut self.guest else { return Vec::new() };
        let to = |to: To| match to {
            To::All => None,
            To::One(address) => Some(address),
        };
        guest.take_packets().into_iter().map(|(address, bytes)| (to(address), bytes)).collect()
    }

    fn fresh_online(&mut self) -> Option<Arc<OnlineNow>> {
        if std::mem::replace(&mut self.is_told, true) { None } else { self.told.clone() }
    }
}

/// Neither steers nor touches a pedal.
fn nobody(raw: &RawInput) -> RawInput {
    RawInput { aids: raw.aids, is_automatic: raw.is_automatic, ..RawInput::NONE }
}
