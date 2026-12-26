//! Who has a place.

use sim::{Observer, State};
use tb_types::{Lap, LapTime, LapTimes, Snapshot, TrackPoint};
use timing::Timer;
use wire::{Fate, Stage, Values, Wish};

use super::inbox::Inbox;
use super::{Address, World};

/// Packets in a second of the clock.
#[derive(Clone, Copy)]
pub(super) struct Rate {
    second: u64,
    count: u32,
}

impl Rate {
    pub(super) fn new() -> Rate {
        Rate { second: 0, count: 0 }
    }

    /// Whether one more is within the limit. `now` is in microseconds.
    pub(super) fn allows(&mut self, now: u64, most: u32) -> bool {
        let second = now / 1_000_000;
        if second != self.second {
            *self = Rate { second, count: 0 };
        }
        self.count = self.count.saturating_add(1);
        self.count <= most
    }
}

pub(super) struct Player {
    pub(super) address: Address,
    pub(super) connection: u64,
    /// From the hello, by which a repeated wish to join is known.
    pub(super) number: u64,
    pub(super) name: String,
    pub(super) stage: Stage,
    /// A driver of the computer, whom no packet comes from and none goes to.
    pub(super) is_computer: bool,
    /// Of the clock, in microseconds: the last packet, and since when it is away.
    pub(super) heard: u64,
    pub(super) away_since: u64,
    pub(super) rate: Rate,
    /// As fitted to the car.
    pub(super) setup: Values,
    pub(super) setup_number: u32,
    /// What was asked for and hasn't been dealt with.
    pub(super) wish: Wish,
    pub(super) wants_to_leave: bool,
    pub(super) is_ready: bool,
    pub(super) wants_exact: bool,
    /// An input has come.
    pub(super) has_driven: bool,
    /// The version of the board that has arrived.
    pub(super) board: u32,

    pub(super) has_car: bool,
    /// Nobody touches it yet, since it was put among others.
    pub(super) is_apart: bool,
    /// Takes part in the race that is on, or has just been.
    pub(super) is_racing: bool,
    pub(super) epoch: u32,
    pub(super) inbox: Inbox,
    pub(super) observer: Observer,
    pub(super) snapshot: Snapshot,
    pub(super) timer: Timer,
    pub(super) laps: LapTimes,
    /// Of this practice or race, also with another setup before.
    pub(super) best: Option<u64>,
    pub(super) last: Option<LapTime>,
    /// Where it last was on the road with all wheels.
    pub(super) on_road: Option<TrackPoint>,
    /// The ticks of the last two faults, the older one first.
    pub(super) recent_faults: [Option<u64>; 2],
    pub(super) fate: Fate,
}

impl Player {
    pub(super) fn new(address: Address, connection: u64, number: u64, name: String, setup: Values, world: &World, now: u64) -> Player {
        let car = world.garage.car();
        let mut observer = Observer::new(car);
        let state: State = sim::initial(car);
        let snapshot = observer.begin(car, &*world.track, &state);
        let timer = Timer::new(world.track.info());
        let laps = timer.times();
        Player {
            address,
            connection,
            number,
            name,
            stage: Stage::Accepted,
            is_computer: false,
            heard: now,
            away_since: 0,
            rate: Rate::new(),
            setup,
            setup_number: 0,
            wish: Wish::None,
            wants_to_leave: false,
            is_ready: false,
            wants_exact: false,
            has_driven: false,
            board: 0,
            has_car: false,
            is_apart: false,
            is_racing: false,
            epoch: 0,
            inbox: Inbox::new(),
            observer,
            snapshot,
            timer,
            laps,
            best: None,
            last: None,
            on_road: None,
            recent_faults: [None; 2],
            fate: Fate::None,
        }
    }

    /// A driver of the computer, in the car as it is and ready to race.
    pub(super) fn computer(name: String, world: &World, now: u64) -> Player {
        let nowhere = Address { ip: [0; 16], port: 0 };
        let player = Player::new(nowhere, 0, 0, name, [None; 8], world, now);
        Player { stage: Stage::Present, is_computer: true, ..player }
    }

    /// No laps yet, as at the start of a practice or a race.
    pub(super) fn forget_laps(&mut self, world: &World) {
        self.timer = Timer::new(world.track.info());
        self.laps = self.timer.times();
        (self.best, self.last) = (None, None);
    }

    /// The clock hears of the present snapshot. It gives the lap that has just ended with a time.
    pub(super) fn time(&mut self) -> Option<LapTime> {
        let before = self.laps.lap;
        self.laps = self.timer.after(&self.snapshot);
        let (Lap::Timed { ticks, .. }, Some(last)) = (before, self.laps.last) else { return None };
        let has_begun = matches!(self.laps.lap, Lap::Timed { ticks: 0, .. });
        // A lap that ends without a time leaves the last one as it was.
        if !has_begun || last.ticks != ticks + 1 {
            return None;
        }
        self.last = Some(last);
        if last.is_valid && self.best.is_none_or(|best| last.ticks < best) {
            self.best = Some(last.ticks);
        }
        Some(last)
    }
}
