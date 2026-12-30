//! Tries changed plans until one leads to the wish.

use driver::{Driver, Hands, Limits, Plan};
use math::clamp;
use racecraft::Circuit;
use sim::{Car, Observer, State};
use tb_types::{ControlInput, Road, Snapshot, SurfaceKind, DT};
use track::Track;

use super::changed::{Change, COMES, LEAD};
use super::{NoWay, Reached, Way, Wish, NEAR};

/// The share of the grip that the driver uses. With all of it, there would be none left to correct anything.
const SHARE: f64 = 0.97;
/// With less than this, nobody has tried whether the driver gets round.
const LEAST_SHARE: f64 = 0.3;
/// The usual drive before the place, in ticks: the change, and some time to get used to other tyres.
const BEFORE: usize = 8000;
/// A state is kept every so many ticks of the usual drive.
const KEPT_EVERY: usize = 500;
/// A place that comes sooner than this after the standing start waits for the second time round, in ticks.
const WARM_UP: usize = 20_000;
/// No lap takes longer, in ticks.
const MOST_TICKS: usize = 700_000;
/// Nor the way on from the place.
const MOST_AFTER: usize = 90_000;
/// It goes on for so long in any case, since a shorter piece is no exercise.
const LEAST_AFTER: usize = 1100;
const TRIES: usize = 9;
/// Good enough to stop, as a share of `NEAR`.
const GOOD: f64 = 0.5;
/// Further to the side than its wish in m, or by more of its speed, the driver never aims.
const MOST_BEYOND: f64 = 2.5;
const LEAST_TIMES: f64 = 0.3;
const MOST_TIMES: f64 = 1.6;
const ASKS_EVERY: usize = 1000;

/// A car with its driver on the way.
#[derive(Clone)]
struct Ride {
    state: State,
    observer: Observer,
    seen: Snapshot,
    driver: Driver,
    /// What the gearbox was told, which isn't what the driver wanted if the wish has a gear.
    shifts: (u32, u32),
    wanted: (u32, u32),
}

impl Ride {
    fn new(circuit: &Circuit, car: &Car, limits: &Limits, wish: &Wish) -> Ride {
        let track = circuit.track();
        let state = State { treads: wish.treads, ..sim::standing(car, track, track.info().start, track.info().start_facing) };
        let mut observer = Observer::new(car);
        let seen = observer.begin(car, track, &state);
        let driver = Driver::new(limits, &sim::info(car), Hands::QUICK, DT);
        Ride { state, observer, seen, driver, shifts: (0, 0), wanted: (0, 0) }
    }

    /// One tick. `gear` is the one to be in, or `None` for the driver's own choice. `None` if the simulation fails.
    fn step(&mut self, car: &Car, track: &Track, plan: &Plan, wish: &Wish, gear: Option<i32>) -> Option<ControlInput> {
        let mut input = self.driver.drive(plan, &self.seen);
        let wanted = (input.shift_up, input.shift_down);
        match gear {
            None => {
                self.shifts.0 = self.shifts.0.wrapping_add(wanted.0.wrapping_sub(self.wanted.0));
                self.shifts.1 = self.shifts.1.wrapping_add(wanted.1.wrapping_sub(self.wanted.1));
            }
            Some(gear) if self.seen.gear == self.seen.next_gear => {
                let now = self.seen.gear;
                self.shifts.0 = self.shifts.0.wrapping_add((now < gear) as u32);
                self.shifts.1 = self.shifts.1.wrapping_add((now > gear) as u32);
            }
            Some(_) => {}
        }
        self.wanted = wanted;
        (input.shift_up, input.shift_down) = self.shifts;
        input.aids = wish.aids;
        let feedback = sim::step(car, track, &mut self.state, &input).ok()?;
        self.seen = self.observer.after(car, track, &self.state, &input, &feedback);
        Some(input)
    }
}

fn speed_of(seen: &Snapshot) -> f64 {
    let velocity = seen.body.velocity;
    velocity.length()
}

fn is_off(seen: &Snapshot) -> bool {
    !seen.wheels.iter().any(|wheel| matches!(wheel.surface, SurfaceKind::Asphalt | SurfaceKind::Kerb))
}

fn how(seen: &Snapshot) -> Reached {
    Reached { offset: seen.place.map_or(0.0, |place| place.offset), speed: speed_of(seen), gear: seen.gear }
}

/// Follows a car along the track, over the start line and on.
struct Along {
    length: f64,
    last: f64,
    gone: f64,
}

impl Along {
    fn new(track: &Track, seen: &Snapshot) -> Along {
        Along { length: track.info().length, last: seen.place.map_or(0.0, |place| place.distance), gone: 0.0 }
    }

    /// How far it has come since the beginning, in m.
    fn after(&mut self, seen: &Snapshot) -> f64 {
        if let Some(place) = seen.place {
            // The shorter way round, so that it goes on over the line.
            let step = place.distance - self.last;
            self.gone += (step + 0.5 * self.length).rem_euclid(self.length) - 0.5 * self.length;
            self.last = place.distance;
        }
        self.gone
    }
}

/// The usual drive up to the wished place.
struct Usual {
    /// Some seconds before it, and how far before it that is in m.
    from: Ride,
    before: f64,
    speed: f64,
    offset: f64,
    gear: i32,
}

fn usual(
    circuit: &Circuit,
    car: &Car,
    limits: &Limits,
    plan: &Plan,
    wish: &Wish,
    is_wanted: &impl Fn() -> bool,
) -> Result<Usual, NoWay> {
    let track = circuit.track();
    let mut ride = Ride::new(circuit, car, limits, wish);
    let mut along = Along::new(track, &ride.seen);
    let mut kept: Vec<(Ride, f64)> = Vec::new();
    let mut target = (wish.place - along.last).rem_euclid(along.length);
    for tick in 0..MOST_TICKS {
        if tick % ASKS_EVERY == 0 && !is_wanted() {
            return Err(NoWay::GivenUp);
        }
        if tick % KEPT_EVERY == 0 {
            if kept.len() > BEFORE / KEPT_EVERY {
                kept.remove(0);
            }
            kept.push((ride.clone(), along.gone));
        }
        ride.step(car, track, plan, wish, None).ok_or(NoWay::Lost)?;
        if along.after(&ride.seen) < target {
            continue;
        }
        if tick < WARM_UP {
            target += along.length;
            continue;
        }
        let (mut from, gone) = kept.swap_remove(0);
        from.state.treads = wish.treads;
        let Reached { offset, speed, gear } = how(&ride.seen);
        return Ok(Usual { from, before: target - gone, speed, offset, gear });
    }
    Err(NoWay::Lost)
}

/// Drives to the place, and on to the end if `goes_on`.
fn drive(circuit: &Circuit, car: &Car, plan: &Plan, wish: &Wish, usual: &Usual, goes_on: bool) -> Result<Way, NoWay> {
    let track = circuit.track();
    let mut ride = usual.from.clone();
    let mut way = Way { state: ride.state, inputs: Vec::new(), start: 0, reached: how(&ride.seen) };
    let mut along = Along::new(track, &ride.seen);
    // The gear is right as the lead-in begins, and the driver's own again after the place.
    let shifts_from = usual.before - (LEAD + 0.3 * COMES) * usual.speed;
    let mut gone = 0.0;
    while way.start == 0 {
        if way.inputs.len() > 3 * BEFORE || is_off(&ride.seen) {
            return Err(NoWay::Lost);
        }
        let gear = if gone < shifts_from { None } else { wish.gear };
        way.inputs.push(ride.step(car, track, plan, wish, gear).ok_or(NoWay::Lost)?);
        gone = along.after(&ride.seen);
        if gone >= usual.before {
            way.start = way.inputs.len();
            way.reached = how(&ride.seen);
        }
    }
    // A little further, since whoever drives this again looks at the end a tick later.
    while goes_on && (gone < usual.before + wish.length + 1.0 || way.inputs.len() < way.start + LEAST_AFTER) {
        if way.inputs.len() > way.start + MOST_AFTER {
            return Err(NoWay::TooLong);
        }
        way.inputs.push(ride.step(car, track, plan, wish, None).ok_or(NoWay::Lost)?);
        gone = along.after(&ride.seen);
    }
    Ok(way)
}

/// The next aim after one that led to `error`: between the nearest ones that were too little and too much, once there are both.
struct Aim {
    low: Option<(f64, f64)>,
    high: Option<(f64, f64)>,
    now: f64,
}

impl Aim {
    fn at(now: f64) -> Aim {
        Aim { low: None, high: None, now }
    }

    fn learn(&mut self, error: f64) {
        if error < 0.0 {
            self.low = Some((self.now, error));
        } else {
            self.high = Some((self.now, error));
        }
        self.now = match (self.low, self.high) {
            (Some((low, under)), Some((high, over))) => {
                // As a straight line would have it, but not at the very ends, or one bad end stays for ever.
                let share = clamp(math::divide_or(-under, over - under, 0.5), 0.15, 0.85);
                low + share * (high - low)
            }
            _ => self.now - error,
        };
    }
}

/// The way to a wish. This takes a tenth of a second for each lap of the track and the same for the tries, or so.
/// `circuit` has to be for this car, whose setup may be another one. It asks `is_wanted` now and then.
pub fn approach(circuit: &Circuit, car: &Car, wish: &Wish, is_wanted: impl Fn() -> bool) -> Result<Way, NoWay> {
    if !has_room(circuit, &Limits::in_weather(car, circuit.track().weather()), wish) {
        return Err(NoWay::NoRoom);
    }
    Near::new(circuit, car, wish, &is_wanted)?.approach(wish, is_wanted)
}

fn has_room(circuit: &Circuit, limits: &Limits, wish: &Wish) -> bool {
    let centre = circuit.track().centre(wish.place);
    let room = 0.5 * limits.width;
    wish.offset <= centre.width_left - room && wish.offset >= room - centre.width_right
}

/// The driver a few seconds before a place, from where the ways to several wishes there begin.
pub struct Near<'a> {
    circuit: &'a Circuit,
    car: &'a Car,
    limits: Limits,
    /// Of the grip, which the driver uses all the way.
    share: f64,
    plan: Plan,
    usual: Usual,
}

impl<'a> Near<'a> {
    /// Goes for the lap that leads there, which takes most of the time. Of the wish, the place, the tyres and the aids count,
    /// and those of all later wishes have to be the same.
    pub fn new(circuit: &'a Circuit, car: &'a Car, wish: &Wish, is_wanted: impl Fn() -> bool) -> Result<Near<'a>, NoWay> {
        Near::at_pace(circuit, car, wish, SHARE, is_wanted)
    }

    /// The same for a driver who uses only this share of the grip, from 0.3 on, also after the place. No more than the usual
    /// one counts.
    pub fn at_pace(circuit: &'a Circuit, car: &'a Car, wish: &Wish, share: f64, is_wanted: impl Fn() -> bool) -> Result<Near<'a>, NoWay> {
        let share = clamp(share, LEAST_SHARE, SHARE);
        let limits = Limits::in_weather(car, circuit.track().weather());
        let plan = circuit.plan_beside(share, &[]);
        let usual = usual(circuit, car, &limits, &plan, wish, &is_wanted)?;
        Ok(Near { circuit, car, limits, share, plan, usual })
    }

    /// How the driver is at the place when nothing is wished of it.
    pub fn reached(&self) -> Reached {
        Reached { offset: self.usual.offset, speed: self.usual.speed, gear: self.usual.gear }
    }

    /// As `approach`, but if that misses with the wished gear, then with one that the driver likes.
    pub fn approach_in_any_gear(&self, wish: &Wish, is_wanted: impl Fn() -> bool) -> Result<Way, NoWay> {
        match self.approach(wish, &is_wanted) {
            Err(NoWay::Missed(_)) if wish.gear.is_some() => self.approach(&Wish { gear: None, ..*wish }, &is_wanted),
            found => found,
        }
    }

    /// The way to a wish at this place, in some tenths of a second.
    pub fn approach(&self, wish: &Wish, is_wanted: impl Fn() -> bool) -> Result<Way, NoWay> {
        let Near { circuit, car, limits, share, plan, usual } = self;
        if !has_room(circuit, limits, wish) {
            return Err(NoWay::NoRoom);
        }
        let beside = wish.offset - usual.offset;
        let mut speed = Aim::at(wish.speed);
        let mut offset = Aim::at(beside);
        let mut best: Option<(f64, Change, Reached)> = None;
        for _ in 0..TRIES {
            if !is_wanted() {
                return Err(NoWay::GivenUp);
            }
            let times = clamp(math::divide_or(speed.now, usual.speed, 1.0), LEAST_TIMES, MOST_TIMES);
            let change = Change { place: wish.place, usual: usual.speed, beside: offset.now, times };
            let Ok(way) = drive(circuit, car, &change.plan(circuit, *share, plan), wish, usual, false) else {
                // It went off, so that was too much.
                speed.learn(0.1 * wish.speed);
                offset.now = beside;
                continue;
            };
            let errors = (way.reached.speed - wish.speed, way.reached.offset - wish.offset);
            let missed = errors.0.abs().max(errors.1.abs()) / NEAR;
            if best.as_ref().is_none_or(|(least, _, _)| missed < *least) {
                best = Some((missed, change, way.reached));
            }
            if missed <= GOOD {
                break;
            }
            speed.learn(errors.0);
            offset.learn(errors.1);
            offset.now = clamp(offset.now, beside - MOST_BEYOND, beside + MOST_BEYOND);
        }
        let Some((missed, change, reached)) = best else { return Err(NoWay::Lost) };
        if missed > 1.0 || wish.gear.is_some_and(|gear| gear != reached.gear) {
            return Err(NoWay::Missed(reached));
        }
        drive(circuit, car, &change.plan(circuit, *share, plan), wish, usual, true)
    }
}
