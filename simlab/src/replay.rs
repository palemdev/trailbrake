//! What needs a long drive: determinism, telemetry and timing.

use crate::drive::{Driver, Run, rough, speed, standing_on, varied, yaw_rate};
use crate::estimate::KMH;
use crate::report::{Report, shown};
use math::{UP, vec3};
use sim::{Car, State};
use std::fs::File;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::thread;
use std::time::Instant;
use tb_types::{ControlInput, Plane, Surface};
use tyre::Tread;

/// Who drives: what to do in this state, after these seconds.
type Hands = fn(&mut Driver, &State, f64) -> ControlInput;

struct Recording {
    inputs: Vec<ControlInput>,
    hash: u64,
    /// The share of the steps in which ABS or traction control held a pedal back.
    aided: f64,
}

/// Drives in a closed loop for `seconds`, and keeps the input of every step.
fn record(car: &Car, report: &mut Report, seconds: f64, hands: Hands) -> Recording {
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    let mut driver = Driver::new(car);
    let mut inputs = Vec::new();
    let mut hashes = Hashes::new();
    let mut fastest = 0.0_f64;
    let mut aided = 0;
    while run.seconds() < seconds {
        let input = hands(&mut driver, &run.state, run.seconds());
        inputs.push(input);
        if !run.step(&input) {
            break;
        }
        hashes.add(&run.state);
        fastest = fastest.max(speed(&run.state));
        aided += is_aided(&run.state) as u32;
    }
    run.check_fault(report);
    report.at_least("greatest speed of the drive", fastest / KMH, 100.0, "km/h");
    let aided = aided as f64 / f64::max(inputs.len() as f64, 1.0);
    Recording { inputs, hash: hashes.value, aided }
}

fn is_aided(state: &State) -> bool {
    let caps = &state.aids.caps;
    caps.throttle < 1.0 || caps.brakes != [1.0; 4]
}

/// One number for the states of a whole run. It takes every 50th.
struct Hashes {
    value: u64,
}

impl Hashes {
    fn new() -> Hashes {
        Hashes { value: 0xcbf2_9ce4_8422_2325 }
    }

    fn add(&mut self, state: &State) {
        if state.tick % 50 == 0 {
            self.mix(state);
        }
    }

    fn mix(&mut self, state: &State) {
        self.value = (self.value ^ sim::hash(state)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn replay(car: &Car, inputs: &[ControlInput]) -> u64 {
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    let mut hashes = Hashes::new();
    for i in 0..inputs.len() {
        if !run.step(&inputs[i]) {
            break;
        }
        hashes.add(&run.state);
    }
    hashes.value
}

pub fn determinism(car: &Car, report: &mut Report) {
    for (name, hands) in [("", varied as Hands), (" with both aids at work", rough as Hands)] {
        report.title(&format!("determinism: 20 s of driving{name}, replayed"));
        replayed(car, report, hands);
    }
}

fn replayed(car: &Car, report: &mut Report, hands: Hands) {
    let recording = record(car, report, 20.0, hands);
    let (other_car, other_inputs) = (car.clone(), recording.inputs.clone());
    let other = thread::spawn(move || replay(&other_car, &other_inputs));
    let here = replay(car, &recording.inputs);
    let there = other.join().unwrap();
    let wanted = recording.hash;
    let wanted_text = format!("{wanted:016x}");
    report.of("Determinism").holds("replay on this thread", here == wanted, &format!("{here:016x}"), &wanted_text);
    report.of("Determinism").holds("replay on a second thread", there == wanted, &format!("{there:016x}"), &wanted_text);

    // Equal hashes say nothing if every state has the same one.
    let mut changed = recording.inputs.clone();
    let middle = changed.len() / 2;
    if middle > 0 {
        // Not the throttle, which is the gearbox's during a shift.
        changed[middle].steering += 0.1;
    }
    let differs = replay(car, &changed);
    report.holds("replay with one input changed", differs != wanted, &format!("{differs:016x}"), "another hash");
}

/// Prints a hash of all the states so far for each second of four drives. `ci.sh` compares what two compilers' programs
/// print, so nothing here may depend on the time or the machine.
pub fn hashes(car: &Car, report: &mut Report) {
    drive_hashes(car, report, "240 s on the flat", Plane::FLAT, sim::initial(car), 240, varied);
    let normal = vec3(0.06, -0.08, 1.0).normalized_or(UP);
    let slope = Plane { normal, surface: Surface { grip: 0.7, ..Surface::ASPHALT } };
    drive_hashes(car, report, "120 s on a slope with less grip", slope, standing_on(car, normal), 120, varied);
    drive_hashes(car, report, "120 s on that slope with both aids at work", slope, standing_on(car, normal), 120, rough);
    // Hot enough at the start that every part of the tyres' model has something to do.
    let Some(live) = garage::fitted(car, "live") else { return report.holds("live tyres", false, "none", "a set") };
    let hot = Tread { surface: 120.0, core: 85.0, wear: 0.4 };
    let start = State { treads: [hot; 4], ..sim::initial(&live) };
    drive_hashes(&live, report, "120 s on tyres that cool and wear", Plane::FLAT, start, 120, rough);
}

fn drive_hashes(car: &Car, report: &mut Report, name: &str, road: Plane, start: State, seconds: u32, hands: Hands) {
    report.title(&format!("hashes: {name}"));
    let mut run = Run::new(car, road, start);
    let mut driver = Driver::new(car);
    let mut hashes = Hashes::new();
    for second in 1..seconds + 1 {
        while run.fault.is_none() && run.seconds() < second as f64 {
            let input = hands(&mut driver, &run.state, run.seconds());
            run.step(&input);
            hashes.mix(&run.state);
        }
        report.note(&format!("{second:>3} s, {:>5.1} m/s, {:016x}", speed(&run.state), hashes.value));
    }
    run.check_fault(report);
}

const HEADER: &str = "time,x,y,z,speed,yaw_rate,acceleration_x,acceleration_y,acceleration_z,engine_speed,gear,\
throttle,brake,steering,rack_force,load_fl,load_fr,load_rl,load_rr,spin_fl,spin_fr,spin_rl,spin_rr,\
travel_fl,travel_fr,travel_rl,travel_rr,\
reference_speed,throttle_cap,brake_cap_fl,brake_cap_fr,brake_cap_rl,brake_cap_rr";

pub fn csv(car: &Car, report: &mut Report, path: &str) {
    report.title(&format!("csv: 20 s of driving, 100 rows a second, to {path}"));
    let (rows, last) = match write_channels(car, report, path) {
        Ok(written) => written,
        Err(error) => return report.holds("writing", false, &format!("{path}: {error}"), "no error"),
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return report.holds("reading back", false, &format!("{path}: {error}"), "no error"),
    };
    let columns = HEADER.split(',').count();
    let (mut lines, mut malformed, mut end) = (0, 0, 0.0);
    for line in text.lines() {
        lines += 1;
        if line.split(',').count() != columns {
            malformed += 1;
        }
        if let Some(first) = line.split(',').next() {
            end = first.parse::<f64>().unwrap_or(f64::NAN);
        }
    }
    report.count("lines read back, with the header", lines, rows + 1);
    report.count("lines without all columns", malformed, 0);
    report.near("last time read back", end, last, 0.0005, "s");
}

/// The number of rows and the last one's time.
fn write_channels(car: &Car, report: &mut Report, path: &str) -> io::Result<(u64, f64)> {
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "{HEADER}")?;
    let mut run = Run::new(car, Plane::FLAT, sim::initial(car));
    let mut driver = Driver::new(car);
    let (mut rows, mut last) = (0, 0.0);
    while run.seconds() < 20.0 {
        let input = varied(&mut driver, &run.state, run.seconds());
        if !run.step(&input) {
            break;
        }
        if run.state.tick % 10 == 0 {
            write_row(&mut out, &run, &input)?;
            rows += 1;
            last = run.seconds();
        }
    }
    out.flush()?;
    run.check_fault(report);
    Ok((rows, last))
}

fn write_row(out: &mut BufWriter<File>, run: &Run<'_, Plane>, input: &ControlInput) -> io::Result<()> {
    let (state, feedback) = (&run.state, &run.feedback);
    let (chassis, powertrain) = (&state.chassis, &state.powertrain);
    write!(out, "{:.3}", run.seconds())?;
    write_numbers(out, &[chassis.position.x, chassis.position.y, chassis.position.z])?;
    write_numbers(out, &[speed(state), yaw_rate(state)])?;
    write_numbers(out, &[feedback.acceleration.x, feedback.acceleration.y, feedback.acceleration.z])?;
    write_numbers(out, &[powertrain.engine_speed, powertrain.gear as f64])?;
    write_numbers(out, &[input.throttle, input.brake, input.steering, feedback.rack_force])?;
    write_numbers(out, &feedback.loads)?;
    write_numbers(out, &powertrain.wheel_spin)?;
    write_numbers(out, &chassis.travel)?;
    write_numbers(out, &[state.aids.forward, state.aids.caps.throttle])?;
    write_numbers(out, &state.aids.caps.brakes)?;
    writeln!(out)
}

fn write_numbers(out: &mut BufWriter<File>, numbers: &[f64]) -> io::Result<()> {
    for i in 0..numbers.len() {
        write!(out, ",{:.5}", numbers[i])?;
    }
    Ok(())
}

const BATCH: usize = 20;

/// The median comes from the time of 20 steps at once, which holds one reading of the clock. An average
/// would hide a slow step, so the 99th percentile comes from single steps, and includes the clock.
pub fn bench(car: &Car, report: &mut Report) {
    for (name, hands) in [("varied driving", varied as Hands), ("driving with both aids at work", rough as Hands)] {
        report.title(&format!("bench: 60 s of {name}"));
        time(car, report, hands);
    }
    if let Some(live) = garage::fitted(car, "live") {
        report.title("bench: the same with both aids, on tyres that warm and wear");
        time(&live, report, rough);
    }
}

fn time(car: &Car, report: &mut Report, hands: Hands) {
    let recording = record(car, report, 60.0, hands);
    report.note(&format!("the aids hold a pedal back in {:.0}% of the steps", 100.0 * recording.aided));
    let inputs = &recording.inputs;
    let warm = replay(car, inputs);
    let wanted = recording.hash;
    report.holds("replay as a warm-up", warm == wanted, &format!("{warm:016x}"), &format!("{wanted:016x}"));

    let clock = clock_times();
    let start = Instant::now();
    let batches = step_times(car, inputs, BATCH);
    let total = start.elapsed().as_nanos() as f64 / 1000.0;
    let singles = step_times(car, inputs, 1);
    report.note(&format!("reading the clock takes {} us", shown(clock.quantile(0.5))));
    report.note(&format!("mean {} us", shown(total / f64::max(inputs.len() as f64, 1.0))));
    let (single_median, longest) = (shown(singles.quantile(0.5)), shown(singles.quantile(1.0)));
    report.note(&format!("of single steps, median {single_median} us and longest {longest} us"));
    report.of("Speed").at_most("median of a step", batches.quantile(0.5), 10.0, "us");
    report.of("Speed").at_most("99th percentile of a step", singles.quantile(0.99), 50.0, "us");
}

/// Nanoseconds of equal amounts of work, sorted.
struct Times {
    sorted: Vec<u64>,
    steps: usize,
}

impl Times {
    fn new(mut times: Vec<u64>, steps: usize) -> Times {
        times.sort_unstable();
        Times { sorted: times, steps }
    }

    /// Microseconds per step. NaN if there are no times, which fails any check.
    fn quantile(&self, share: f64) -> f64 {
        let count = self.sorted.len();
        if count == 0 {
            return f64::NAN;
        }
        let at = (share * (count - 1) as f64).round() as usize;
        self.sorted[at.min(count - 1)] as f64 / 1000.0 / self.steps as f64
    }
}

/// Times each stretch of `batch` steps. What is left over at the end isn't timed.
fn step_times(car: &Car, inputs: &[ControlInput], batch: usize) -> Times {
    let mut times = Vec::with_capacity(inputs.len() / batch + 1);
    let mut state = sim::initial(car);
    let mut next = 0;
    let mut before = Instant::now();
    while next + batch <= inputs.len() {
        for i in next..next + batch {
            let _ = black_box(sim::step(car, &Plane::FLAT, &mut state, &inputs[i]));
        }
        next += batch;
        let now = Instant::now();
        times.push(now.duration_since(before).as_nanos() as u64);
        before = now;
    }
    black_box(state);
    Times::new(times, batch)
}

/// From one reading of the clock to the next.
fn clock_times() -> Times {
    let mut times = Vec::with_capacity(1001);
    let mut before = Instant::now();
    for _ in 0..1001 {
        let now = Instant::now();
        times.push(now.duration_since(before).as_nanos() as u64);
        before = now;
    }
    Times::new(times, 1)
}
