//! Replays a recorded drive, so that two compilers can be compared on exactly the same input.
//!
//!     s2_bench record CAR INPUTS          drives for 60 s in a closed loop, and writes each step's input
//!     s2_bench time CAR INPUTS            the final hash, and the time of a step
//!     s2_bench hashes CAR INPUTS OUT      the state's hash after every step
//!     s2_bench state CAR INPUTS STEP      the state's bits before and after that step
//!     s2_bench functions OUT              the elementary functions' results on fixed inputs

use s2_math::{Vec3, clamp};
use s2_sim::{Car, ControlInput, Plane, State};
use std::fs::File;
use std::hint::black_box;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;

const FLAT: Plane = Plane { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, grip: 1.0 };
const STEPS: usize = 60_000;
const BATCH: usize = 20;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let done = match words.len() {
        3 if words[1] == "functions" => functions(&words[2]),
        4 if words[1] == "record" => with_car(&words[2], |car| record(car, &words[3])),
        4 if words[1] == "time" => with_car(&words[2], |car| time(car, &read(&words[3])?)),
        5 if words[1] == "hashes" => with_car(&words[2], |car| hashes(car, &read(&words[3])?, &words[4])),
        5 if words[1] == "state" => with_car(&words[2], |car| states(car, &read(&words[3])?, &words[4])),
        _ => Err("usage: s2_bench record|time|hashes|state CAR INPUTS [OUT|STEP], or s2_bench functions OUT".to_string()),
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
    match s2_data::parse_car(&text) {
        Ok(car) => run(&car),
        Err(error) => Err(format!("{path}: line {}: {}", error.line, error.message)),
    }
}

fn create(path: &str) -> Result<BufWriter<File>, String> {
    Ok(BufWriter::new(File::create(path).map_err(said)?))
}

fn read(path: &str) -> Result<Vec<ControlInput>, String> {
    let text = std::fs::read_to_string(path).map_err(said)?;
    let mut inputs = Vec::new();
    for line in text.lines() {
        let mut words = [0u64; 5];
        let mut count = 0;
        for word in line.split(' ') {
            if count < 5 {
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
    ControlInput { steering, throttle, brake, shift_up: shifts.0, shift_down: shifts.1 }
}

fn record(car: &Car, path: &str) -> Result<(), String> {
    let mut out = create(path)?;
    let mut state = s2_sim::initial(car);
    let mut shifts = (0, 0);
    let mut fastest = 0.0_f64;
    for tick in 0..STEPS {
        let input = drive(car, &state, tick, &mut shifts);
        let (steering, throttle, brake) = (input.steering.to_bits(), input.throttle.to_bits(), input.brake.to_bits());
        writeln!(out, "{steering:x} {throttle:x} {brake:x} {:x} {:x}", input.shift_up, input.shift_down).map_err(said)?;
        if let Err(fault) = s2_sim::step(car, &FLAT, &mut state, &input) {
            return Err(format!("{fault:?} at step {tick}"));
        }
        fastest = fastest.max(forward_speed(&state));
    }
    out.flush().map_err(said)?;
    println!("{STEPS} steps, up to {fastest:.1} m/s, {} shifts, hash {:016x}", shifts.0 + shifts.1, s2_sim::hash(&state));
    Ok(())
}

/// Nanoseconds for each `batch` steps.
fn step_times(car: &Car, inputs: &[ControlInput], batch: usize) -> (Vec<u64>, u64) {
    let mut times = Vec::with_capacity(inputs.len() / batch + 1);
    let mut state = s2_sim::initial(car);
    let mut next = 0;
    let mut before = Instant::now();
    while next + batch <= inputs.len() {
        for i in next..next + batch {
            let _ = black_box(s2_sim::step(car, &FLAT, &mut state, &inputs[i]));
        }
        next += batch;
        let now = Instant::now();
        times.push(now.duration_since(before).as_nanos() as u64);
        before = now;
    }
    times.sort_unstable();
    (times, s2_sim::hash(&state))
}

fn quantile(sorted: &[u64], share: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[(share * (sorted.len() - 1) as f64) as usize] as f64 / 1000.0
}

fn time(car: &Car, inputs: &[ControlInput]) -> Result<(), String> {
    let (_, warm) = step_times(car, inputs, BATCH);
    let (batches, _) = step_times(car, inputs, BATCH);
    let (singles, hash) = step_times(car, inputs, 1);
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

fn hashes(car: &Car, inputs: &[ControlInput], path: &str) -> Result<(), String> {
    let mut out = create(path)?;
    let mut state = s2_sim::initial(car);
    for input in inputs {
        let _ = s2_sim::step(car, &FLAT, &mut state, input);
        writeln!(out, "{:016x}", s2_sim::hash(&state)).map_err(said)?;
    }
    out.flush().map_err(said)
}

fn states(car: &Car, inputs: &[ControlInput], step: &str) -> Result<(), String> {
    let step = step.parse::<usize>().map_err(|_| "STEP is a number".to_string())?;
    let mut state = s2_sim::initial(car);
    for i in 0..inputs.len().min(step + 1) {
        if i == step {
            println!("{state:?}");
        }
        let _ = s2_sim::step(car, &FLAT, &mut state, &inputs[i]);
    }
    println!("{state:?}");
    Ok(())
}

/// A few million angles would hide nothing, but 100,000 of each size already show a difference.
fn functions(path: &str) -> Result<(), String> {
    let mut out = create(path)?;
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    for _ in 0..100_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        // Between -8 and 8, which holds every angle, slip and slope of the simulation.
        let x = (seed >> 11) as f64 / (1u64 << 49) as f64 - 8.0;
        let y = ((seed.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 49) as f64) - 8.0;
        let (sin, cos, atan, atan2, sqrt) = (x.sin(), x.cos(), x.atan(), x.atan2(y), x.abs().sqrt());
        write!(out, "{:x} {:x}", x.to_bits(), y.to_bits()).map_err(said)?;
        for result in [sin, cos, atan, atan2, sqrt, x * y + x / y] {
            write!(out, " {:x}", result.to_bits()).map_err(said)?;
        }
        writeln!(out).map_err(said)?;
    }
    out.flush().map_err(said)
}
