//! A stand-in for the simulation: a 1 ms loop on its own thread, which publishes its latest two states under a mutex.

use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const STEP_US: u64 = 1000;
/// A thread that is further behind than this drops the debt.
const MAX_DEBT: u64 = 20;
/// The state jumps back to its start after this many steps, which is a discontinuity.
const STEPS_PER_EPOCH: u64 = 5000;
/// Radians each step.
const TURN: f32 = 0.0015;

#[derive(Clone, Copy)]
pub struct State {
    pub tick: u64,
    /// Changes with every discontinuity.
    pub epoch: u64,
    pub angle: f32,
}

const FIRST: State = State { tick: 0, epoch: 0, angle: 0.0 };

struct Shared {
    previous: State,
    latest: State,
    should_stop: bool,
}

/// What the thread saw of its own timing.
#[derive(Clone, Copy)]
pub struct Timing {
    pub steps: u64,
    pub dropped: u64,
    /// The longest delay of a step.
    pub latest_us: u64,
    /// Sleeps that ended too soon, as one that a signal interrupts would.
    pub early: u64,
}

pub struct Simulation {
    shared: Arc<Mutex<Shared>>,
    thread: JoinHandle<Timing>,
}

impl Simulation {
    pub fn start() -> Simulation {
        let shared = Arc::new(Mutex::new(Shared { previous: FIRST, latest: FIRST, should_stop: false }));
        let its_shared = shared.clone();
        Simulation { shared, thread: thread::spawn(move || run(&its_shared)) }
    }

    /// The latest two states.
    pub fn read(&self) -> (State, State) {
        let held = self.shared.lock().unwrap();
        (held.previous, held.latest)
    }

    pub fn stop(self) -> Timing {
        self.shared.lock().unwrap().should_stop = true;
        self.thread.join().unwrap()
    }
}

/// The angle to draw, `share` of the way between two states of one epoch.
pub fn blend(previous: &State, latest: &State, share: f32) -> f32 {
    if previous.epoch == latest.epoch {
        previous.angle + (latest.angle - previous.angle) * share
    } else {
        latest.angle
    }
}

fn step(state: &State) -> State {
    let tick = state.tick + 1;
    if tick % STEPS_PER_EPOCH == 0 {
        State { tick, epoch: state.epoch + 1, angle: 0.0 }
    } else {
        State { tick, epoch: state.epoch, angle: state.angle + TURN }
    }
}

/// False once the loop has to end.
fn publish(shared: &Mutex<Shared>, state: State) -> bool {
    let mut held = shared.lock().unwrap();
    let latest = held.latest;
    held.previous = latest;
    held.latest = state;
    !held.should_stop
}

fn micros(since: &Instant) -> u64 {
    since.elapsed().as_micros() as u64
}

fn run(shared: &Mutex<Shared>) -> Timing {
    let start = Instant::now();
    let mut timing = Timing { steps: 0, dropped: 0, latest_us: 0, early: 0 };
    let mut state = FIRST;
    let mut due = 0;
    loop {
        due += STEP_US;
        let now = micros(&start);
        if now < due {
            thread::sleep(Duration::from_micros(due - now));
        }
        let now = micros(&start);
        if now < due {
            timing.early += 1;
        } else {
            let late = now - due;
            timing.latest_us = timing.latest_us.max(late);
            if late > MAX_DEBT * STEP_US {
                timing.dropped += late / STEP_US;
                due += late / STEP_US * STEP_US;
            }
        }
        state = step(&state);
        timing.steps += 1;
        if !publish(shared, state) {
            return timing;
        }
    }
}
