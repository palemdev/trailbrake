//! Incident points: what happened to each car, what it costs, and the sum.
//!
//! They say nothing about whose fault it was. docs/PENALTIES.md has the table and the reasons for each number.
//!
//! **What happens within 3 s counts once,** by the worst of it. The 3 s run from the first thing that gives points.

use super::{Blow, MOST_CARS};

/// What a contact, a wall and leaving the road need at least, in m/s and ticks.
pub const CONTACT: f64 = 1.5;
pub const HARD_CONTACT: f64 = 3.0;
pub const WALL: f64 = 2.0;
pub const OFF: u64 = 300;
/// What counts once, in ticks.
pub const TOGETHER: u64 = 3_000;
/// A car goes off or loses itself anew only after so many ticks in which it did neither.
const SETTLED: u64 = 1_000;

/// So many points end a race of so many laps.
pub fn limit_for(laps: u32) -> u32 {
    laps.saturating_mul(3).saturating_add(10)
}

/// What the points need to know of a car after a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    /// Whether it is on the road or beside it, raced before the tick, and somebody steers it. If not, nothing counts.
    pub counts: bool,
    /// Another number after each time that it is put back.
    pub epoch: u64,
    /// How fast it closed on a wall in this tick in m/s, or 0.
    pub wall: f64,
    /// It points more than 60 degrees away from where it goes, and isn't slow.
    pub is_lost: bool,
    pub ground: Ground,
}

/// What a car's wheels touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// At least one is on asphalt or kerb.
    Road,
    /// At least one touches the ground, and none asphalt or kerb.
    Beside,
    /// None touches anything, so it is still where it was.
    Air,
}

impl Ride {
    pub const NOWHERE: Ride = Ride { counts: false, epoch: 0, wall: 0.0, is_lost: false, ground: Ground::Road };
}

/// What happened to a car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// It and the other car hit each other at this speed in m/s.
    Contact { other: usize, speed: f64 },
    /// It hit a wall at this speed.
    Wall { speed: f64 },
    Lost,
    Off,
}

impl What {
    /// The table.
    pub fn points(&self) -> u32 {
        match *self {
            What::Contact { speed, .. } if speed >= HARD_CONTACT => 4,
            What::Contact { speed, .. } if speed >= CONTACT => 2,
            What::Contact { .. } => 0,
            What::Wall { speed } if speed >= WALL => 2,
            What::Wall { .. } => 0,
            What::Lost => 2,
            What::Off => 1,
        }
    }
}

/// What a car got points for. It can still become worse within `TOGETHER`, and keeps its number then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    /// From 1 on, for each car by itself.
    pub number: u32,
    /// Since the lights went out, in ticks: of the first thing that gave points, also if something worse came later.
    pub time: u64,
    pub what: What,
    pub points: u32,
}

/// Something that lasts, and counts once for each time.
#[derive(Clone, Copy, Debug, Default)]
struct Spell {
    /// So many ticks of it, without one in which it was over.
    lasted: u64,
    /// So many ticks without it.
    over: u64,
    has_counted: bool,
}

impl Spell {
    /// Whether this is the tick from which on it counts.
    fn goes_on(&mut self, is_on: bool, least: u64) -> bool {
        if is_on {
            (self.lasted, self.over) = (self.lasted + 1, 0);
        } else {
            (self.lasted, self.over) = (0, self.over + 1);
            self.has_counted &= self.over < SETTLED;
        }
        let counts = is_on && !self.has_counted && self.lasted >= least;
        self.has_counted |= counts;
        counts
    }
}

/// One car's.
#[derive(Clone, Copy, Debug)]
struct Account {
    epoch: u64,
    off: Spell,
    lost: Spell,
    total: u32,
    /// For contacts with each other car.
    by_other: [u32; MOST_CARS],
    last: Option<Charge>,
}

/// Everybody's points in one race.
#[derive(Clone, Debug)]
pub struct Points {
    limit: u32,
    accounts: Vec<Account>,
}

impl Points {
    /// For so many cars and laps.
    pub fn new(count: usize, laps: u32) -> Points {
        let account = Account {
            epoch: 0,
            off: Spell::default(),
            lost: Spell::default(),
            total: 0,
            by_other: [0; MOST_CARS],
            last: None,
        };
        Points { limit: limit_for(laps), accounts: vec![account; count.min(MOST_CARS)] }
    }

    /// The next tick. `time` is in ticks since the lights went out, and before that nothing counts.
    pub fn see(&mut self, time: u64, rides: &[Ride], blows: &[Blow]) {
        let count = self.accounts.len().min(rides.len());
        for (car, ride) in rides[..count].iter().enumerate() {
            let account = &mut self.accounts[car];
            if ride.epoch != account.epoch || !ride.counts || time == 0 {
                account.epoch = ride.epoch;
                (account.off, account.lost) = (Spell::default(), Spell::default());
            }
            if !ride.counts || time == 0 {
                continue;
            }
            for blow in blows {
                let other = match blow.cars {
                    [a, b] if a == car && b != car => b,
                    [a, b] if b == car && a != car => a,
                    _ => continue,
                };
                if other < count {
                    self.charge(car, time, What::Contact { other, speed: blow.speed });
                }
            }
            self.charge(car, time, What::Wall { speed: ride.wall });
            let account = &mut self.accounts[car];
            let is_lost = account.lost.goes_on(ride.is_lost, 1);
            let is_off = match ride.ground {
                Ground::Air => false,
                ground => account.off.goes_on(ground == Ground::Beside, OFF),
            };
            if is_lost {
                self.charge(car, time, What::Lost);
            }
            if is_off {
                self.charge(car, time, What::Off);
            }
        }
    }

    fn charge(&mut self, car: usize, time: u64, what: What) {
        let most = self.limit / 2;
        let account = &mut self.accounts[car];
        let open = account.last.filter(|last| time.saturating_sub(last.time) < TOGETHER);
        // What the open charge brought, which this one would take the place of.
        let (was, was_by) = match open {
            Some(Charge { what: What::Contact { other, .. }, points, .. }) => (points, Some(other)),
            Some(Charge { points, .. }) => (points, None),
            None => (0, None),
        };
        let points = match what {
            What::Contact { other, .. } => {
                let before = account.by_other[other] - if was_by == Some(other) { was } else { 0 };
                what.points().min(most.saturating_sub(before))
            }
            _ => what.points(),
        };
        if points <= was {
            return;
        }
        if let Some(other) = was_by {
            account.by_other[other] -= was;
        }
        if let What::Contact { other, .. } = what {
            account.by_other[other] += points;
        }
        account.total = account.total - was + points;
        account.last = Some(match open {
            Some(open) => Charge { what, points, ..open },
            None => Charge { number: account.last.map_or(1, |last| last.number.wrapping_add(1)), time, what, points },
        });
    }

    pub fn limit(&self) -> u32 {
        self.limit
    }

    pub fn of(&self, car: usize) -> u32 {
        self.accounts.get(car).map_or(0, |account| account.total)
    }

    /// Whether its points end its race.
    pub fn is_at_limit(&self, car: usize) -> bool {
        self.of(car) >= self.limit
    }

    /// Over all that the next tick goes by.
    pub fn words(&self) -> impl Iterator<Item = u64> + '_ {
        self.accounts.iter().flat_map(|account| {
            // It names every field, so that a new one can't be forgotten. The epoch is the car's own.
            let Account { epoch, off, lost, total, by_other, last } = account;
            let spell = |Spell { lasted, over, has_counted }: &Spell| [*lasted, *over, *has_counted as u64];
            let charge = last.map_or([0; 6], |Charge { number, time, what, points }| {
                let (kind, other, speed) = match what {
                    What::Contact { other, speed } => (1, other as u64, speed.to_bits()),
                    What::Wall { speed } => (2, 0, speed.to_bits()),
                    What::Lost => (3, 0, 0),
                    What::Off => (4, 0, 0),
                };
                [number as u64, time, points as u64, kind, other, speed]
            });
            let words = [*epoch, *total as u64];
            words.into_iter().chain(spell(off)).chain(spell(lost)).chain(charge).chain(by_other.iter().map(|sum| *sum as u64))
        })
    }

    /// What it got points for last.
    pub fn last(&self, car: usize) -> Option<&Charge> {
        self.accounts.get(car)?.last.as_ref()
    }
}
