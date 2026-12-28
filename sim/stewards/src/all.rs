//! The judge of a race: flags, who is see-through, and who drove into whom or gained time off the road.
//!
//! `Stewards::see` gets each car after each tick as a `Seen`, and the blows of that tick. The judge knows neither the
//! track's shape nor the cars' physics: what is usual at a place is what the cars of this race did there. Only
//! time gained off the road is compared with a `Reference` as well, if there is one. docs/RACE-RULES.md has the rules and
//! the reasons for each number.
//!
//! **A wrong ruling is worse than none.** So whatever isn't clear is a racing incident, and its `Excuse` says why.
//!
//! **`Points` is apart from all that.** It counts what happened and not whose fault it was, and `Stewards` doesn't know it.
//!
//! **In a tick:** contacts, by how the cars were before the blow; then the times, and stretches off the road; then who is
//! in the way, who is see-through, and the flags. Equal calls give equal answers, and after `new` nothing is allocated.

mod contact;
mod detour;
mod flags;
mod pace;
mod past;
mod points;
mod reference;
mod shield;
mod sum;
#[cfg(test)]
mod tests;

pub use contact::{Contact, Excuse};
pub use detour::{Account, Against, Measure, Outing};
pub use flags::Flag;
pub use points::{limit_for, Charge, Ground, Points, Ride, What, CONTACT, HARD_CONTACT, TOGETHER};
pub use reference::{pieces, Reference};
pub use shield::Reasons;

use contact::Contacts;
use detour::Detour;
use flags::Flags;
use pace::Pace;
use past::Past;
use shield::Shield;

/// As many as a race has at most. The judge doesn't look at more.
pub const MOST_CARS: usize = 16;
/// The rulings that are kept.
pub const MOST_RULINGS: usize = 32;

/// What the judge has to know of a car beforehand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// Of its body in m.
    pub length: f64,
    pub width: f64,
    /// The hardest that it can brake, in m/s^2.
    pub brakes: f64,
}

/// A car after a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// Whether it is on the road or beside it, where others can see it. If not, nothing below is looked at.
    pub is_there: bool,
    /// Whether it raced before the tick. So it still does in the tick in which it finishes.
    pub is_racing: bool,
    /// Whether somebody steers it. Without news from a player, nobody does.
    pub is_driven: bool,
    /// Another number after each time that it is put back.
    pub epoch: u64,
    /// Since the line at the start of the race in m, by the laps that count.
    pub metres: f64,
    /// Since the line in m, and to the left of the centreline.
    pub distance: f64,
    pub offset: f64,
    /// Its speed along the track in m/s, below 0 the wrong way.
    pub along: f64,
    /// Its speed to the side as a share of that forwards, as the car itself sees it, from 0 up.
    pub slide: f64,
    /// It touches the ground, and no wheel is on asphalt or kerb.
    pub is_off: bool,
    /// It touched a wall in this tick.
    pub is_at_wall: bool,
}

impl Seen {
    pub const NOWHERE: Seen = Seen {
        is_there: false,
        is_racing: false,
        is_driven: false,
        epoch: 0,
        metres: 0.0,
        distance: 0.0,
        offset: 0.0,
        along: 0.0,
        slide: 0.0,
        is_off: false,
        is_at_wall: false,
    };
}

/// Two cars that hit each other, at this speed in m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub cars: [usize; 2],
    pub speed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// It drove into the back of the other car.
    Hit { ahead: usize, speed: f64 },
    /// It gained so many s off the road.
    Gain { seconds: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ruling {
    /// From 1 on.
    pub number: u32,
    /// Since the lights went out, in ticks.
    pub time: u64,
    /// The car that it is about.
    pub car: usize,
    pub kind: Kind,
}

/// One car, as the judge remembers it.
#[derive(Clone, Copy, Debug)]
struct Known {
    /// After the last tick.
    last: Seen,
    past: Past,
    /// What others drive at its place in m/s, as of the last look, or what it did a lap earlier if there are too few of
    /// them. Below 0, nobody knows.
    usual: f64,
    /// What it drove there itself a lap earlier, but at least `OWN` of `usual`. Below 0 without enough others: alone,
    /// it could do the same trick in each lap.
    own: f64,
    /// Since the lights went out, in ticks. 0 is never.
    put_back: u64,
    was_off: u64,
    was_at_wall: u64,
    saw_yellow: u64,
}

/// The judge, with all that it remembers.
#[derive(Clone, Debug)]
pub struct Stewards {
    /// Of the track in m.
    length: f64,
    builds: Vec<Build>,
    time: u64,
    known: Vec<Known>,
    pace: Pace,
    contacts: Contacts,
    detours: Vec<Detour>,
    shields: Vec<Shield>,
    flags: Flags,
    rulings: Vec<Ruling>,
    count: u32,
    rules_hits: bool,
}

/// So much of what others drive at a place is asked of each car there. Below that, its own last lap doesn't count: it may
/// have braked for nothing there too.
const OWN: f64 = 0.95;
/// In ticks between two looks at a car's past.
const LOOK: u64 = 40;

impl Stewards {
    /// `length` is the track's in m. A car's number is its place among the builds. A reference that doesn't fit them is
    /// none.
    pub fn new(length: f64, builds: &[Build], reference: Option<&Reference>) -> Stewards {
        let count = builds.len().min(MOST_CARS);
        let known = Known {
            last: Seen::NOWHERE,
            past: Past::new(),
            usual: -1.0,
            own: -1.0,
            put_back: 0,
            was_off: 0,
            was_at_wall: 0,
            saw_yellow: 0,
        };
        let length = if length > 1.0 { length } else { 1.0 };
        Stewards {
            length,
            builds: builds[..count].to_vec(),
            time: 0,
            known: vec![known; count],
            pace: Pace::new(length, count, reference.filter(|reference| reference.fits(length, count))),
            contacts: Contacts::new(),
            detours: vec![Detour::NONE; count],
            shields: vec![Shield::new(); count],
            flags: Flags::new(),
            rulings: Vec::with_capacity(MOST_RULINGS),
            count: 0,
            rules_hits: false,
        }
    }

    /// Also rules on who drove into whom, and lets whoever did it twice be see-through. It isn't good enough for a race yet:
    /// see "What step 1 found" in docs/RACE-RULES.md. Without it, `contacts` still tells.
    pub fn with_hits(mut self) -> Stewards {
        self.rules_hits = true;
        self
    }

    /// The next tick. `time` is in ticks since the lights went out, and before that, nothing is judged. `cars` has one for
    /// each build.
    pub fn see(&mut self, time: u64, cars: &[Seen], blows: &[Blow]) {
        let count = self.known.len().min(cars.len());
        if time == 0 {
            for car in 0..count {
                self.known[car].last = cars[car];
            }
            self.shield_the_unsteered(count);
            return;
        }
        self.time = time;
        let mut hits = [None; MOST_CARS];
        self.judge_contacts(cars, blows, &mut hits);
        for car in 0..count {
            let gained = self.follow(car, &cars[car]);
            // By the number of the car, contact first.
            if let Some(kind) = hits[car].filter(|_| self.rules_hits) {
                self.shields[car].has_hit(time);
                self.rule(car, kind);
            }
            if let Some(seconds) = gained {
                self.rule(car, Kind::Gain { seconds });
            }
        }
        self.shield(count);
        self.show_flags(count);
    }

    fn rule(&mut self, car: usize, kind: Kind) {
        if self.rulings.len() >= MOST_RULINGS {
            self.rulings.remove(0);
        }
        self.count = self.count.wrapping_add(1);
        self.rulings.push(Ruling { number: self.count, time: self.time, car, kind });
    }

    /// Takes in how the car is now, and says what it gained off the road if that is certain now.
    fn follow(&mut self, car: usize, now: &Seen) -> Option<f64> {
        let time = self.time;
        let last = self.known[car].last;
        let is_put_back = now.is_there && now.epoch != last.epoch;
        let is_racing = now.is_there && now.is_racing;
        let mut gained = None;
        if is_put_back || !is_racing {
            let is_home = now.is_there && !is_put_back;
            gained = self.detours[car].end(&last, time - 1, is_home, car, &self.pace);
            self.pace.forget(car);
        }
        let known = &mut self.known[car];
        if is_put_back {
            known.put_back = time;
            known.past = Past::new();
            (known.usual, known.own) = (-1.0, -1.0);
            self.shields[car].is_put_back(time);
        }
        known.last = *now;
        if !now.is_there {
            return gained;
        }
        if now.is_off {
            known.was_off = time;
        }
        if now.is_at_wall {
            known.was_at_wall = time;
        }
        if is_racing {
            let is_clean = !now.is_off && !self.shields[car].is_see_through();
            if !is_put_back {
                self.pace.pass(car, &last, now, time, is_clean);
            }
            let is_excused = since(time, known.saw_yellow) < 3_000 || since(time, self.contacts.last_hit(car)) < 2_000;
            gained = gained.or(self.detours[car].go_on(&last, now, time, is_excused, car, &self.pace));
        }
        if (time + car as u64) % LOOK == 0 {
            let (others, own) = (self.pace.others(car, now.distance), self.pace.own(car, now.distance));
            known.usual = others.or(own).unwrap_or(-1.0);
            known.own = others.map_or(-1.0, |others| own.unwrap_or(others).max(OWN * others));
            known.past.add(now.offset, now.along, known.own);
        }
        gained
    }

    /// The last ones, the oldest first.
    pub fn rulings(&self) -> &[Ruling] {
        &self.rulings
    }

    /// Those that aren't over yet, or only just.
    pub fn contacts(&self) -> &[Contact] {
        self.contacts.open()
    }

    pub fn flag(&self, car: usize) -> Flag {
        self.flags.of(car)
    }

    /// Whether to tell its driver that it goes the wrong way.
    pub fn is_wrong_way(&self, car: usize) -> bool {
        self.shields.get(car).is_some_and(|shield| shield.is_wrong_way(self.time))
    }

    /// Whether it can touch nobody. It stays so until there is room around it, also without a reason.
    pub fn is_see_through(&self, car: usize) -> bool {
        self.shields.get(car).is_some_and(|shield| shield.is_see_through())
    }

    pub fn reasons(&self, car: usize) -> Reasons {
        self.shields.get(car).map_or(Reasons::default(), |shield| shield.reasons(self.time))
    }

    /// How it is off the road, or how that ended.
    pub fn outing(&self, car: usize) -> Outing {
        self.detours.get(car).map_or(Outing::None, |detour| detour.outing())
    }

    /// What a car gained in s when it was last off the road, or lost if it is below 0. `None` if there was nothing to
    /// compare it with yet.
    pub fn last_detour(&self, car: usize) -> Option<f64> {
        self.detours.get(car)?.compared
    }

    /// How the last stretch off the road was judged. It isn't in the hash, since nothing goes by it.
    pub fn account(&self, car: usize) -> Option<&Account> {
        self.detours.get(car)?.account.as_ref()
    }

    /// What the judge would compare this car with now if it had been off the road between two places, in m since the start
    /// of the race. For trials.
    pub fn measure(&self, car: usize, from: f64, to: f64) -> Option<Measure> {
        if car < self.known.len() { Measure::of(&self.pace, car, from, to) } else { None }
    }

    /// The shortest way from one distance along the track to another in m, positive forward.
    fn between(&self, from: f64, to: f64) -> f64 {
        let away = to - from;
        away - (away / self.length).round() * self.length
    }
}

/// How long ago that was, where 0 is never.
fn since(time: u64, then: u64) -> u64 {
    if then == 0 { u64::MAX } else { time.saturating_sub(then) }
}
