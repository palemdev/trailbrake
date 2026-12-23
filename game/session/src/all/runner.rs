//! All that the thread does with the car. It is told the time and the driver's orders, and gives back what to publish,
//! so that the tests can run it without a thread.

use input::Filter;
use play::{RawInput, Snapshot};
use chassis::ChassisState;
use math::{FORWARD, Quat, UP, ZERO, vec3, wrap_turn};
use sim::{Car, ControlInput, DT, Feedback, Plane, State, Surface};

use super::clock::Clock;

/// How often a car that stands still because of a pause or a fault looks for new orders, in microseconds.
const IDLE: u64 = 4000;
/// A third fault within so many ticks, which are ten seconds, ends the run.
const FAULT_WINDOW: u64 = 10_000;

const HANDS_OFF: ControlInput = ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 };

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

pub(super) struct Runner {
    car: Car,
    surface: Plane,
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

impl Runner {
    pub(super) fn new(car: Car, surface: Plane, now: u64) -> Runner {
        let state = sim::initial(&car);
        let latest = standing_still(&car, &surface, &state, 0);
        Runner {
            car,
            surface,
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
        match sim::step(&self.car, &self.surface, &mut self.state, &control) {
            Ok(feedback) => {
                let wheel_angle = turned(&self.latest.wheel_angle, &self.state.powertrain.wheel_spin);
                self.latest = Snapshot { state: self.state, epoch: self.latest.epoch, wheel_angle, control, feedback };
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
        let last = self.latest.state;
        let mut state = sim::initial(&self.car);
        state.tick = last.tick;
        stand(&mut state.chassis, &last.chassis, self.car.chassis.mass_height, &self.surface);
        self.begin(state, raw);
    }

    /// Goes on from a car at rest, with nothing left of what the driver did before.
    fn begin(&mut self, state: State, raw: &RawInput) {
        self.state = state;
        self.filter = Filter::new();
        self.up = Presses::after(raw.shift_up);
        self.down = Presses::after(raw.shift_down);
        self.latest = standing_still(&self.car, &self.surface, &state, self.latest.epoch + 1);
    }
}

/// The snapshot of a car at rest. No step led to it, so its feedback is what the first one will give.
fn standing_still(car: &Car, surface: &Plane, state: &State, epoch: u64) -> Snapshot {
    let mut next = *state;
    let feedback = match sim::step(car, surface, &mut next, &HANDS_OFF) {
        Ok(feedback) => feedback,
        Err(_) => Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO },
    };
    Snapshot { state: *state, epoch, wheel_angle: [0.0; 4], control: HANDS_OFF, feedback }
}

/// Moves a car at rest above the origin to where `last` is, square on the ground and with the same heading.
fn stand(chassis: &mut ChassisState, last: &ChassisState, height: f64, surface: &Plane) {
    let ground = surface.below(last.position);
    let tilt = Quat::between(UP, ground.normal);
    let ahead = tilt.inverse().rotate(last.orientation.rotate(FORWARD));
    chassis.position = ground.point + ground.normal * height;
    chassis.orientation = tilt.times(Quat::about(UP, elementary::atan2(ahead.y, ahead.x)));
}

/// The wheels' angles one tick later. No wheel gets near a full turn in a tick.
fn turned(angles: &[f64; 4], spin: &[f64; 4]) -> [f64; 4] {
    let mut next = *angles;
    for wheel in 0..4 {
        next[wheel] = wrap_turn(angles[wheel] + spin[wheel] * DT);
    }
    next
}
