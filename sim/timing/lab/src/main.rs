//! What the clock costs: three laps of 4.3 km at 45 m/s, tick by tick.
//!
//!     tools/rbuild run //sim/timing/lab

use math::{FORWARD, IDENTITY, ZERO};
use std::hint::black_box;
use std::time::Instant;
use tb_types::{AidsReport, Body, ControlInput, LapTime, Ribs, Snapshot, SurfaceKind, TrackInfo, TrackPoint, Wheel};
use timing::Timer;

const LENGTH: f64 = 4300.0;
/// In m for each tick.
const STEP: f64 = 0.045;
const TICKS: usize = 300_000;
const BATCH: usize = 100;

fn main() {
    let track = TrackInfo {
        length: LENGTH,
        sector_starts: vec![1400.0, 2900.0],
        start: ZERO,
        start_facing: FORWARD,
    };
    let wheel = Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    let mut now = Snapshot {
        tick: 0,
        epoch: 0,
        fault: None,
        body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: ZERO,
        wheels: [wheel; 4],
        engine_speed: 0.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    };
    for wants_details in [false, true] {
        let mut timer = Timer::new(&track);
        let mut distance = LENGTH - 20.0;
        now.tick = 0;
        let mut costs = Vec::with_capacity(TICKS / BATCH);
        for _ in 0..TICKS / BATCH {
            let start = Instant::now();
            for _ in 0..BATCH {
                now.tick += 1;
                distance += STEP;
                if distance >= LENGTH {
                    distance -= LENGTH;
                }
                now.place = Some(TrackPoint { distance, offset: 0.0 });
                black_box(timer.after(black_box(&now)));
                if wants_details {
                    black_box(timer.details());
                }
            }
            costs.push(start.elapsed().as_nanos() as f64 / BATCH as f64);
        }
        costs.sort_unstable_by(f64::total_cmp);
        let at = |share: f64| costs[(share * (costs.len() - 1) as f64) as usize];
        let (median, late, most) = (at(0.5), at(0.99), at(1.0));
        let name = if wants_details { "after and details" } else { "after" };
        println!("{name}: median {median:.1} ns, 99% {late:.1} ns, most {most:.1} ns, over {BATCH} ticks each");
        if let Some(LapTime { ticks, .. }) = timer.times().last {
            println!("  the last lap took {ticks} ticks, and {:.1} are right", LENGTH / STEP);
        }
    }
}
