//! How long the step and the whole tick take.

use math::vec3;
use sim::{Car, Observer};
use std::hint::black_box;
use std::time::Instant;
use tb_types::{ControlInput, DT};

use crate::along::beside;
use crate::field::{field, Kerb};
use crate::trip::{pedals, Line, Trip};
use crate::{KMH, RIBS};

const ROUNDS: usize = 200;
const BATCH: usize = 20;

/// The same drive again and again, with inputs from a first one, so that nothing but the step is timed.
pub fn time(car: &Car) {
    println!("at 120 km/h for 8 s, {ROUNDS} times, in batches of {BATCH}");
    let speed = 120.0 * KMH;
    for (name, kerb, is_on) in [
        ("on asphalt", Kerb::wide(0.0), false),
        ("left wheels on a smooth kerb", Kerb::wide(0.0), true),
        ("left wheels on ribs", Kerb::wide(RIBS), true),
    ] {
        let track = field(kerb, 0.0);
        let line = Line { offset: if is_on { beside(car, &kerb) } else { 0.0 } };
        let mut trip = Trip::new(car, &track, vec3(80.0, line.offset, 0.0), math::FORWARD, speed, DT);
        let start = trip.state;
        let mut inputs: Vec<ControlInput> = Vec::new();
        while inputs.len() < 8000 {
            let input = pedals(trip.steer(&line), trip.hold(speed), 0.0);
            inputs.push(input);
            if !trip.step(input, None) {
                println!("{name}: a fault");
                return;
            }
        }
        let mut steps = Vec::new();
        let mut ticks = Vec::new();
        for round in 0..2 * ROUNDS {
            let is_whole = round % 2 == 1;
            let mut state = start;
            let mut observer = Observer::new(car);
            for batch in inputs.chunks(BATCH) {
                let before = Instant::now();
                for input in batch {
                    let feedback = sim::step(car, &track, &mut state, input);
                    if let (true, Ok(feedback)) = (is_whole, &feedback) {
                        black_box(observer.after(car, &track, &state, input, feedback));
                    }
                    let _ = black_box(feedback);
                }
                let each = before.elapsed().as_nanos() as f64 / (1e3 * batch.len() as f64);
                if is_whole { ticks.push(each) } else { steps.push(each) }
            }
        }
        let shown = |times: &mut Vec<f64>| {
            times.sort_by(f64::total_cmp);
            let at = |share: f64| times[(share * (times.len() - 1) as f64) as usize];
            format!("median {:.3} us, 99th percentile {:.3} us", at(0.5), at(0.99))
        };
        println!("  {name:<30} a step: {}; with its snapshot: {}", shown(&mut steps), shown(&mut ticks));
    }
}
