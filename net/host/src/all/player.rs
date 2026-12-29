//! Who has a place.

use sim::{Observer, State};
use tb_types::{Lap, LapTime, LapTimes, Snapshot, TrackPoint};
use timing::{Splits, Timer};
use wire::{Contact, Drive, Fate, Ruling, Stage, Values, Wish};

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

/// Of somebody whose connection was lost in qualifying or in the countdown after it.
pub(super) struct KeptLap {
    /// Its number, and the one before it if they may not have heard of a new one. 0 is none.
    pub(super) connections: [u64; 2],
    /// By the clock, in microseconds.
    pub(super) lost_at: u64,
    /// They drive on with it, since setups are fixed.
    pub(super) setup: Values,
    pub(super) best: Option<u64>,
    pub(super) sectors: Splits,
}

pub(super) struct Player {
    pub(super) address: Address,
    pub(super) connection: u64,
    /// The number that they came back with, until something comes from the new connection. 0 is none.
    pub(super) came_with: u64,
    /// From the hello, by which a repeated wish to join is known.
    pub(super) number: u64,
    pub(super) name: String,
    /// By `Host::free_livery`, and it stays the same.
    pub(super) livery: u8,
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
    /// The tick in which the present lap began, if it is timed.
    pub(super) lap_since: u64,
    /// Of this practice or race, also with another setup before.
    pub(super) best: Option<u64>,
    pub(super) best_sectors: Splits,
    pub(super) last: Option<LapTime>,
    /// Where it last was on the road with all wheels.
    pub(super) on_road: Option<TrackPoint>,
    /// The ticks of the last two faults, the older one first.
    pub(super) recent_faults: [Option<u64>; 2],
    pub(super) fate: Fate,
    /// In this race: the last ruling, when the last stretch off the road was judged, and how often its inputs stayed out,
    /// which they may be doing now.
    pub(super) ruling: Option<Ruling>,
    pub(super) judged_at: u64,
    pub(super) stalls: u32,
    pub(super) has_stalled: bool,
    /// In this race too: the penalties together in s, the points, the last contact that gave some, and the number and the
    /// points of the last charge.
    pub(super) penalty: u32,
    pub(super) points: u32,
    pub(super) contact: Option<Contact>,
    pub(super) charged: (u32, u32),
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
            came_with: 0,
            number,
            name,
            livery: 0,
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
            lap_since: 0,
            best: None,
            best_sectors: Splits::NONE,
            last: None,
            on_road: None,
            recent_faults: [None; 2],
            fate: Fate::None,
            ruling: None,
            judged_at: 0,
            stalls: 0,
            has_stalled: false,
            penalty: 0,
            points: 0,
            contact: None,
            charged: (0, 0),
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
        (self.best, self.last, self.best_sectors) = (None, None, Splits::NONE);
    }

    /// Nothing was ruled yet, as at the start of a practice or a race.
    pub(super) fn forget_rules(&mut self) {
        (self.ruling, self.judged_at, self.stalls, self.has_stalled) = (None, 0, 0, false);
        (self.penalty, self.points, self.contact, self.charged) = (0, 0, None, (0, 0));
    }

    /// The clock hears of the present snapshot, at the end of this tick. It gives the lap that has just ended with a time.
    pub(super) fn time(&mut self, tick: u64) -> Option<LapTime> {
        self.time_if(tick, true)
    }

    /// The same, but a lap that has just ended can only be the best one if it `counts`.
    pub(super) fn time_if(&mut self, tick: u64, counts: bool) -> Option<LapTime> {
        let before = self.laps.lap;
        self.laps = self.timer.after(&self.snapshot);
        if let Lap::Timed { ticks: 0, .. } = self.laps.lap {
            // So many ticks have been driven by then.
            self.lap_since = tick + 1;
        }
        let (Lap::Timed { ticks, .. }, Some(last)) = (before, self.laps.last) else { return None };
        let has_begun = matches!(self.laps.lap, Lap::Timed { ticks: 0, .. });
        // A lap that ends without a time leaves the last one as it was.
        if !has_begun || last.ticks != ticks + 1 {
            return None;
        }
        self.last = Some(last);
        if counts && last.is_valid && self.best.is_none_or(|best| last.ticks < best) {
            (self.best, self.best_sectors) = (Some(last.ticks), self.timer.details().last);
        }
        Some(last)
    }

    /// Whether the lap that this car is on had begun by the tick `last` and can still count.
    pub(super) fn is_on_a_lap_of(&self, last: u64) -> bool {
        self.has_car && self.lap_since <= last && matches!(self.laps.lap, Lap::Timed { is_valid: true, .. })
    }

    /// The lap for the board.
    pub(super) fn drive(&self) -> Drive {
        match self.laps.lap {
            Lap::None => Drive::None,
            Lap::Out => Drive::Out,
            Lap::Timed { sector, is_valid, .. } => Drive::Timed {
                since: self.lap_since,
                sector: sector.min(255) as u8,
                is_valid,
                is_whole: self.timer.details().is_whole,
            },
        }
    }
}
