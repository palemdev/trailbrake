//! Has the computer's driver make every start that the first drive may want, and prints what each ghost does. It fails if one
//! can't be made, which a change to the physics, the track, the car or the drivers can cause, or if the ghosts aren't what
//! `firstdrive::PACES` says. A few seconds.
//!
//!   tools/rbuild quick //game/firstdrive/lab

use content::starts::Ground;
use firstdrive::{Part, Wanted, CAR, PACES, TRACK};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use tb_types::{Aids, DT, KMH_PER_M_S};

const THREADS: usize = 4;
/// In km/h, by which a ghost's lowest speed may differ from the one in `PACES`. The steps between them are 0.6 to 4.4.
const NEAR: f64 = 0.5;

/// The ghost's time in s and its lowest speed in km/h.
fn made(wanted: Wanted) -> Result<(f64, f64), String> {
    let track_path = format!("content/tracks/{TRACK}.track");
    let car_path = format!("content/cars/{CAR}.car");
    let read = |path: &str| std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"));
    let track = track::parse_track(&read(&track_path)?).map_err(|error| error.to_string())?;
    let ground = Ground { track, track_path, car: read(&car_path)?, car_path };
    let Wanted { place, end, speed, pace } = wanted;
    let lesson = ground.at_pace((place, end), speed, PACES[pace].share, Aids::ALL, true).map_err(|why| format!("{why:?}"))?;
    let ghost = lesson.now().and_then(|now| now.best).ok_or("its ghost isn't clean")?;
    Ok((ghost.ticks as f64 * DT, ghost.keys.lowest_speed * KMH_PER_M_S))
}

fn main() -> ExitCode {
    if PACES.map(|pace| pace.share) != roadline::SHARES {
        println!("FAILED: the paces aren't those of the racing line");
        return ExitCode::FAILURE;
    }
    let starts = firstdrive::all_starts();
    let (next, results) = (AtomicUsize::new(0), Mutex::new(vec![None; starts.len()]));
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((_, wanted)) = starts.get(at) else { break };
                let result = made(*wanted);
                results.lock().unwrap()[at] = Some(result);
            });
        }
    });
    let mut failures = 0;
    for ((part, wanted), result) in starts.iter().zip(results.into_inner().unwrap()) {
        let start = format!("{part:?} at {:.0} km/h, pace {}", wanted.speed * KMH_PER_M_S, wanted.pace);
        let wrong = match result {
            Some(Ok((time, lowest))) => {
                println!("{start}: {time:.2} s, lowest {lowest:.1} km/h");
                let expected = PACES[wanted.pace].lowest;
                (*part != Part::Rolling && (lowest - expected).abs() > NEAR).then(|| format!("its lowest speed is {lowest:.1} and not {expected} km/h"))
            }
            Some(Err(why)) => Some(why),
            None => Some(String::from("a thread ended early")),
        };
        if let Some(wrong) = wrong {
            println!("FAILED {start}: {wrong}");
            failures += 1;
        }
    }
    println!("{} starts, {failures} failures", starts.len());
    if failures == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
