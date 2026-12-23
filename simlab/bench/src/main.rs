//! Replays a recorded drive, so that two compilers can be compared on exactly the same input.
//!
//!     step_bench record CAR INPUTS          drives for 60 s in a closed loop, and writes each step's input
//!     step_bench aided CAR INPUTS           the same with a foot flat on the pedals, and both aids at work
//!     step_bench time CAR INPUTS            the final hash, and the time of a step
//!     step_bench hashes CAR INPUTS OUT      the state's hash after every step
//!     step_bench state CAR INPUTS STEP      the state's bits before and after that step
//!     step_bench walls CAR INPUTS           the time of a step beside walls that the car doesn't touch, and against one

use math::{clamp, vec3, Vec3};
use sim::{Car, State};
use std::fs::File;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;
use tb_types::{Aids, Barrier, ControlInput, Ground, Plane, Road, Segment};

const STEPS: usize = 60_000;
const BATCH: usize = 20;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match words.len() {
        4 if words[1] == "record" => with_car(&words[2], |car| record(car, &words[3], false)),
        4 if words[1] == "aided" => with_car(&words[2], |car| record(car, &words[3], true)),
        4 if words[1] == "time" => with_car(&words[2], |car| time(car, &read(&words[3])?)),
        4 if words[1] == "walls" => with_car(&words[2], |car| walls(car, &read(&words[3])?)),
        5 if words[1] == "hashes" => with_car(&words[2], |car| hashes(car, &read(&words[3])?, &words[4])),
        5 if words[1] == "state" => with_car(&words[2], |car| states(car, &read(&words[3])?, &words[4])),
        _ => Err("usage: step_bench record|aided|time|walls|hashes|state CAR INPUTS [OUT|STEP]".to_string()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn said(error: io::Error) -> String {
    format!("{error}")
}

fn with_car(path: &str, run: impl Fn(&Car) -> Result<(), String>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(said)?;
    match car_file::parse_car(&text) {
        Ok(car) => run(&car),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

fn create(path: &str) -> Result<BufWriter<File>, String> {
    Ok(BufWriter::new(File::create(path).map_err(said)?))
}

fn read(path: &str) -> Result<Vec<ControlInput>, String> {
    let text = std::fs::read_to_string(path).map_err(said)?;
    let mut inputs = Vec::new();
    for line in text.lines() {
        let mut words = [0u64; 6];
        let mut count = 0;
        for word in line.split(' ') {
            if count < 6 {
                words[count] = u64::from_str_radix(word, 16).map_err(|_| format!("{path}: bad line: {line}"))?;
            }
            count += 1;
        }
        inputs.push(ControlInput {
            steering: f64::from_bits(words[0]),
            throttle: f64::from_bits(words[1]),
            brake: f64::from_bits(words[2]),
            shift_up: words[3] as u32,
            shift_down: words[4] as u32,
            aids: Aids { has_abs: words[5] & 1 != 0, has_traction_control: words[5] & 2 != 0 },
        });
    }
    Ok(inputs)
}

fn forward_speed(state: &State) -> f64 {
    state.chassis.orientation.inverse().rotate(state.chassis.velocity).x
}

/// Every twenty seconds: through the gears, hard braking, a slalom at 20 m/s, and a long bend.
fn drive(car: &Car, state: &State, tick: usize, shifts: &mut (u32, u32)) -> ControlInput {
    let speed = forward_speed(state);
    let powertrain = &state.powertrain;
    let slip_of = |spin: f64, radius: f64| (spin * radius - speed) / speed.abs().max(3.0);
    let spin = powertrain.wheel_spin;
    let driven = slip_of(spin[2].max(spin[3]), car.chassis.rear.tyre_radius);
    let locked = -slip_of(spin[0].min(spin[1]), car.chassis.front.tyre_radius).min(slip_of(spin[2].min(spin[3]), car.chassis.rear.tyre_radius));
    let is_free = powertrain.next_gear == powertrain.gear && powertrain.seen_up == shifts.0 && powertrain.seen_down == shifts.1;
    let share = powertrain.engine_speed / car.powertrain.speed_limit;
    let phase = tick % 20_000;
    if is_free && phase < 9_000 && share > 0.93 && powertrain.gear < car.powertrain.gear_ratios.len() as i32 {
        shifts.0 += 1;
    }
    if is_free && phase >= 9_000 && share < 0.42 && powertrain.gear > 1 {
        shifts.1 += 1;
    }
    let (steering, throttle, brake) = if phase < 9_000 {
        (0.0, clamp(2.0 - 12.0 * driven, 0.0, 1.0), 0.0)
    } else if phase < 12_500 {
        (0.0, 0.0, clamp(2.0 - 12.0 * locked, 0.0, 1.0))
    } else if phase < 18_000 {
        let swing = if (tick / 1_000) % 2 == 0 { 0.06 } else { -0.06 };
        (swing, clamp(0.1 + 0.5 * (20.0 - speed), 0.0, 1.0), 0.0)
    } else {
        (-0.04, 0.0, 0.2)
    };
    ControlInput { steering, throttle, brake, shift_up: shifts.0, shift_down: shifts.1, aids: Aids::NONE }
}

fn record(car: &Car, path: &str, is_aided: bool) -> Result<(), String> {
    let mut out = create(path)?;
    let mut state = sim::initial(car);
    let mut shifts = (0, 0);
    let mut fastest = 0.0_f64;
    let mut held = 0;
    for tick in 0..STEPS {
        let mut input = drive(car, &state, tick, &mut shifts);
        if is_aided {
            input.aids = Aids::ALL;
            // All or nothing on each pedal, which leaves the rest to the aids.
            input.throttle = if input.throttle > 0.05 { 1.0 } else { 0.0 };
            input.brake = if input.brake > 0.0 || (input.throttle == 0.0 && tick % 20_000 < 12_500) { 1.0 } else { 0.0 };
        }
        let (steering, throttle, brake) = (input.steering.to_bits(), input.throttle.to_bits(), input.brake.to_bits());
        let aids = input.aids.has_abs as u64 + 2 * input.aids.has_traction_control as u64;
        writeln!(out, "{steering:x} {throttle:x} {brake:x} {:x} {:x} {aids:x}", input.shift_up, input.shift_down).map_err(said)?;
        if let Err(fault) = sim::step(car, &Plane::FLAT, &mut state, &input) {
            return Err(format!("{fault:?} at step {tick}"));
        }
        fastest = fastest.max(forward_speed(&state));
        let caps = &state.aids.caps;
        held += (caps.throttle < 1.0 || caps.brakes != [1.0; 4]) as usize;
    }
    out.flush().map_err(said)?;
    let share = 100.0 * held as f64 / STEPS as f64;
    let (shifts, hash) = (shifts.0 + shifts.1, sim::hash(&state));
    println!("{STEPS} steps, up to {fastest:.1} m/s, {shifts} shifts, the aids at work in {share:.0}%, hash {hash:016x}");
    Ok(())
}

/// Level ground with a wall along x on each side.
struct Lane {
    half_width: f64,
}

impl Road for Lane {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        Plane::FLAT.ground(point, near)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        let side = if point.y > 0.0 { 1.0 } else { -1.0 };
        let depth = side * point.y - self.half_width;
        let normal = vec3(0.0, -side, 0.0);
        Some(Barrier { point: vec3(point.x, side * self.half_width, point.z), normal, depth })
    }
}

/// Nanoseconds for each `batch` steps.
fn step_times<R: Road>(car: &Car, road: &R, inputs: &[ControlInput], batch: usize) -> (Vec<u64>, State) {
    let mut times = Vec::with_capacity(inputs.len() / batch + 1);
    let mut state = sim::initial(car);
    let mut next = 0;
    let mut before = Instant::now();
    while next + batch <= inputs.len() {
        for i in next..next + batch {
            let _ = black_box(sim::step(car, road, &mut state, &inputs[i]));
        }
        next += batch;
        let now = Instant::now();
        times.push(now.duration_since(before).as_nanos() as u64);
        before = now;
    }
    times.sort_unstable();
    (times, state)
}

fn quantile(sorted: &[u64], share: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[(share * (sorted.len() - 1) as f64) as usize] as f64 / 1000.0
}

fn time(car: &Car, inputs: &[ControlInput]) -> Result<(), String> {
    let (_, warm) = step_times(car, &Plane::FLAT, inputs, BATCH);
    let (batches, _) = step_times(car, &Plane::FLAT, inputs, BATCH);
    let (singles, last) = step_times(car, &Plane::FLAT, inputs, 1);
    let (warm, hash) = (sim::hash(&warm), sim::hash(&last));
    println!(
        "median {:.3} us, 99th percentile {:.3} us, 99.9th {:.3} us, longest {:.1} us, {} steps, hash {hash:016x}{}",
        quantile(&batches, 0.5) / BATCH as f64,
        quantile(&singles, 0.99),
        quantile(&singles, 0.999),
        quantile(&singles, 1.0),
        inputs.len(),
        if warm == hash { "" } else { ", AND ANOTHER HASH BEFORE" }
    );
    Ok(())
}

/// Straight ahead on half throttle, so that the walls are all that differs. In the narrow lane the car steers a little
/// to the left, and scrapes along.
fn walls(car: &Car, inputs: &[ControlInput]) -> Result<(), String> {
    let straight = vec![ControlInput { throttle: 0.5, ..ControlInput::NONE }; inputs.len()];
    let left = vec![ControlInput { throttle: 0.5, steering: 0.02, ..ControlInput::NONE }; inputs.len()];
    step_times(car, &Plane::FLAT, &straight, BATCH);
    for (name, half_width, drive) in
        [("no wall near", 50.0, &straight), ("a wall 0.6 m beside it", 1.5, &straight), ("scraping along one", 1.5, &left)]
    {
        let road = Lane { half_width };
        let (batches, _) = step_times(car, &road, drive, BATCH);
        let (singles, last) = step_times(car, &road, drive, 1);
        println!(
            "{name:<24} median {:.3} us, 99th percentile {:.3} us, {:.1} m/s and {:.2} m to the left at the end",
            quantile(&batches, 0.5) / BATCH as f64,
            quantile(&singles, 0.99),
            forward_speed(&last),
            last.chassis.position.y
        );
    }
    Ok(())
}

fn hashes(car: &Car, inputs: &[ControlInput], path: &str) -> Result<(), String> {
    let mut out = create(path)?;
    let mut state = sim::initial(car);
    for input in inputs {
        let _ = sim::step(car, &Plane::FLAT, &mut state, input);
        writeln!(out, "{:016x}", sim::hash(&state)).map_err(said)?;
    }
    out.flush().map_err(said)
}

fn states(car: &Car, inputs: &[ControlInput], step: &str) -> Result<(), String> {
    let step = step.parse::<usize>().map_err(|_| "STEP is a number".to_string())?;
    let mut state = sim::initial(car);
    for i in 0..inputs.len().min(step + 1) {
        if i == step {
            println!("{state:?}");
        }
        let _ = sim::step(car, &Plane::FLAT, &mut state, &inputs[i]);
    }
    println!("{state:?}");
    Ok(())
}
