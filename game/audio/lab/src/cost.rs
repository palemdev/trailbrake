//! How long the sound takes to make.

use crate::stage::{Stage, FLAT};
use audio::Voice;
use sim::Car;
use std::time::Instant;
use tb_types::SurfaceKind;

const BLOCK: usize = 480;
const BLOCKS: usize = 3000;

pub fn print(car: &Car) {
    let mut quiet = Stage::new(car, FLAT, 0.0, 0).latest;
    quiet.control.throttle = 0.0;
    let mut fast = Stage::new(car, FLAT, 60.0, 5).latest;
    fast.engine_speed = 780.0;
    fast.engine_torque = 190.0;
    let mut all = fast;
    for i in 0..4 {
        all.wheels[i].grip_used = 1.8;
        all.wheels[i].slip_tangent = 0.4;
        all.wheels[i].surface = [SurfaceKind::Asphalt, SurfaceKind::Kerb, SurfaceKind::Kerb, SurfaceKind::Gravel][i];
        all.wheels[i].load = 3000.0;
    }
    let mut stalled = quiet;
    stalled.is_stalled = true;
    stalled.engine_speed = 0.0;
    for (name, shot) in [("idling", Some(&quiet)), ("flat out", Some(&fast)), ("sliding over a kerb", Some(&all)), ("stalled for 30 s", Some(&stalled)), ("paused", None)] {
        let mut voice = Voice::new(&sim::info(car), 48000);
        let mut samples = [0.0f32; BLOCK];
        let mut times = Vec::with_capacity(BLOCKS);
        for _ in 0..BLOCKS {
            let start = Instant::now();
            voice.play(shot, &mut samples);
            times.push(start.elapsed().as_nanos() as f64 / 1000.0);
        }
        times.sort_by(|a, b| a.total_cmp(b));
        println!("{name:>20}: 10 ms of sound take {:6.1} us, 99% take less than {:6.1}", times[BLOCKS / 2], times[BLOCKS * 99 / 100]);
    }
}
