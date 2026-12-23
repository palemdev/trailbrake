//! The simulation on a thread of its own, as the game runs it. It publishes its latest two states under a
//! mutex, and the reader blends them unless something discontinuous came between.

use crate::drive::{Driver, Run, varied};
use crate::report::Report;
use math::Vec3;
use sim::{Car, State};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tb_types::{Fault, Plane};

const STEPS: u64 = 1000;
/// The car is put back to its start after this many steps, which is a discontinuity.
const RESET_AT: u64 = 600;

#[derive(Clone, Copy)]
struct Frame {
    /// Changes with every discontinuity.
    epoch: u64,
    state: State,
}

struct Shared {
    previous: Frame,
    latest: Frame,
    fault: Option<Fault>,
    is_over: bool,
}

fn publish(shared: &Mutex<Shared>, frame: Frame) {
    let mut held = shared.lock().unwrap();
    let latest = held.latest;
    held.previous = latest;
    held.latest = frame;
}

fn read(shared: &Mutex<Shared>) -> (Frame, Frame, bool) {
    let held = shared.lock().unwrap();
    (held.previous, held.latest, held.is_over)
}

/// Steps about once a millisecond, so that the reader sees it under way.
fn simulate(car: &Car, shared: &Mutex<Shared>) {
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    let mut driver = Driver::new(car);
    let mut epoch = 0;
    for step in 0..STEPS {
        if step == RESET_AT {
            epoch += 1;
            run = Run::new(car, Plane::FLAT, sim::initial(car));
            driver = Driver::new(car);
        } else {
            let input = varied(&mut driver, &run.state, run.seconds());
            if !run.step(&input) {
                break;
            }
        }
        publish(shared, Frame { epoch, state: run.state });
        thread::sleep(Duration::from_millis(1));
    }
    let mut held = shared.lock().unwrap();
    held.fault = run.fault;
    held.is_over = true;
}

/// Where the car is drawn, `share` of the way from the previous state to the latest.
fn blend(previous: &Frame, latest: &Frame, share: f64) -> Vec3 {
    let (from, to) = (previous.state.chassis.position, latest.state.chassis.position);
    if previous.epoch == latest.epoch { from.blend(to, share) } else { to }
}

pub fn threads(car: &Car, report: &mut Report) {
    report.title("threads: a second of simulation on its own thread, read by this one");
    let first = Frame { epoch: 0, state: sim::initial(car) };
    let shared = Arc::new(Mutex::new(Shared { previous: first, latest: first, fault: None, is_over: false }));
    let (its_car, its_shared) = (car.clone(), shared.clone());
    let simulation = thread::spawn(move || simulate(&its_car, &its_shared));

    let (mut reads, mut new_states, mut torn, mut backwards, mut jumps) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut seen = first;
    loop {
        let (previous, latest, is_over) = read(&shared);
        reads += 1;
        if latest.epoch != seen.epoch || latest.state.tick != seen.state.tick {
            new_states += 1;
        }
        if latest.epoch < seen.epoch || (latest.epoch == seen.epoch && latest.state.tick < seen.state.tick) {
            backwards += 1;
        }
        if latest.epoch == previous.epoch && latest.state.tick > previous.state.tick + 1 {
            torn += 1;
        }
        // Two neighbouring states are within a step's travel, and so is what lies between them. The car
        // stays below 100 m/s here, which is 0.1 m a step.
        let drawn = blend(&previous, &latest, 0.5);
        if !((latest.state.chassis.position - drawn).length() < 0.1) {
            jumps += 1;
        }
        seen = latest;
        if is_over {
            break;
        }
        thread::sleep(Duration::from_millis(4));
    }
    simulation.join().unwrap();

    let fault = shared.lock().unwrap().fault;
    report.holds("fault", fault.is_none(), &format!("{fault:?}"), "None");
    report.note(&format!("{reads} reads"));
    report.holds("reads that found a new state", new_states >= 20, &format!("{new_states}"), "at least 20");
    report.count("reads that went back in time", backwards, 0);
    report.count("pairs that aren't neighbours", torn, 0);
    report.count("jumps between blended states", jumps, 0);
    report.count("last epoch", seen.epoch, 1);
    report.count("last tick", seen.state.tick, STEPS - RESET_AT - 1);
}
