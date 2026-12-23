//! All that the thread does with the car. It is told the time and the driver's orders, and gives back what to publish,
//! so that the tests can run it without a thread.

use input::Filter;
use math::{vec3, FORWARD};
use sim::{Car, Observer, State};
use tb_types::{RawInput, Road, Snapshot, DT};

use super::clock::Clock;

/// How often a car that stands still because of a pause or a fault looks for new orders, in microseconds.
const IDLE: u64 = 4000;
/// A third fault within so many ticks, which are ten seconds, ends the run.
const FAULT_WINDOW: u64 = 10_000;

/// What the main thread wants now.
#[derive(Clone, Copy)]
pub(super) struct Orders {
    pub(super) raw: RawInput,
    pub(super) is_paused: bool,
    pub(super) wants_reset: bool,
    pub(super) should_stop: bool,
}

/// What a turn has to publish.
pub(super) struct News {
    pub(super) snapshot: Snapshot,
    /// When the snapshot was due.
    pub(super) at: u64,
    pub(super) is_faulted: bool,
}

/// Counts the presses that are meant for the car. The devices' count also has those from before this run and from
/// pauses.
struct Presses {
    seen: u32,
    count: u32,
}

impl Presses {
    fn after(seen: u32) -> Presses {
        Presses { seen, count: 0 }
    }

    fn take(&mut self, now: u32) -> u32 {
        self.count = self.count.wrapping_add(now.wrapping_sub(self.seen));
        self.seen = now;
        self.count
    }

    fn ignore(&mut self, now: u32) {
        self.seen = now;
    }
}

pub(super) struct Runner<R> {
    car: Car,
    road: R,
    observer: Observer,
    pub(super) clock: Clock,
    pub(super) state: State,
    filter: Filter,
    up: Presses,
    down: Presses,
    /// The last good one.
    pub(super) latest: Snapshot,
    /// The last turn found the car paused or faulted.
    is_held: bool,
    is_faulted: bool,
    /// The steps at which the last two faults of this run came, the older one first.
    recent_faults: [Option<u64>; 2],
    pub(super) steps: u64,
    pub(super) faults: u64,
}

impl<R: Road> Runner<R> {
    pub(super) fn new(car: Car, road: R, now: u64) -> Runner<R> {
        let state = sim::initial(&car);
        let mut observer = Observer::new(&car);
        let latest = observer.begin(&car, &road, &state);
        Runner {
            car,
            road,
            observer,
            clock: Clock::new(now),
            state,
            filter: Filter::new(),
            up: Presses::after(0),
            down: Presses::after(0),
            latest,
            is_held: false,
            is_faulted: false,
            recent_faults: [None; 2],
            steps: 0,
            faults: 0,
        }
    }

    /// Does what is due, which is one tick at most, and gives what there is to publish.
    pub(super) fn turn(&mut self, now: u64, orders: &Orders) -> Option<News> {
        if orders.wants_reset {
            self.is_faulted = false;
            self.recent_faults = [None; 2];
            self.begin(sim::initial(&self.car), &orders.raw);
            return Some(self.news(now));
        }
        if orders.is_paused || self.is_faulted {
            self.is_held = true;
            return None;
        }
        if self.is_held {
            self.is_held = false;
            self.clock.restart(now);
            self.up.ignore(orders.raw.shift_up);
            self.down.ignore(orders.raw.shift_down);
        }
        let at = self.clock.take(now)?;
        self.tick(&orders.raw);
        Some(self.news(at))
    }

    /// When to call `turn` again.
    pub(super) fn next_turn(&self, now: u64) -> u64 {
        if self.is_held { now + IDLE } else { self.clock.due() }
    }

    fn news(&self, at: u64) -> News {
        News { snapshot: self.latest, at, is_faulted: self.is_faulted }
    }

    fn tick(&mut self, raw: &RawInput) {
        let counted =
            RawInput { shift_up: self.up.take(raw.shift_up), shift_down: self.down.take(raw.shift_down), ..*raw };
        let velocity = self.state.chassis.velocity;
        let speed = vec3(velocity.x, velocity.y, 0.0).length();
        let control = self.filter.step(&counted, speed, DT);
        self.steps += 1;
        match sim::step(&self.car, &self.road, &mut self.state, &control) {
            Ok(feedback) => {
                self.latest = self.observer.after(&self.car, &self.road, &self.state, &control, &feedback);
            }
            Err(_) => self.recover(raw),
        }
    }

    /// Puts the car back on its wheels where it last was in order.
    fn recover(&mut self, raw: &RawInput) {
        self.faults += 1;
        if let Some(step) = self.recent_faults[0] {
            self.is_faulted = self.steps - step <= FAULT_WINDOW;
        }
        self.recent_faults = [self.recent_faults[1], Some(self.steps)];
        let last = &self.latest.body;
        let mut state = sim::standing(&self.car, &self.road, last.position, last.orientation.rotate(FORWARD));
        state.tick = self.latest.tick;
        self.begin(state, raw);
    }

    /// Goes on from a car at rest, with nothing left of what the driver did before.
    fn begin(&mut self, state: State, raw: &RawInput) {
        self.state = state;
        self.filter = Filter::new();
        self.up = Presses::after(raw.shift_up);
        self.down = Presses::after(raw.shift_down);
        self.latest = self.observer.begin(&self.car, &self.road, &state);
    }
}
