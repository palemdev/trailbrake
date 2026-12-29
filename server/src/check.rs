//! `--check`: whether everything can be read, and whether this computer drives as all others do and is quick enough.

use std::time::Instant;

use host::{Level, Settings, World};
use race::Phase;
use racecraft::{field_of, Circuit, Contest, Seat, Start, Tyres};
use sim::{State, Together};
use tb_types::{Aids, ControlInput, DT};
use wire::MOST_PLAYERS;

use super::log::say;

/// How many ticks all cars drive.
const TICKS: usize = 3000;
/// Of a tick. Above that, a full server would be late too often.
const MOST_SHARE: f64 = 0.5;

pub fn check(world: &World, settings: &Settings) -> Result<(), String> {
    say(&format!("version {}, content {:016x}, {} on {}", world.version, world.content, world.car, world.track_name));
    if !drives::are_as_built() {
        return Err(String::from("this computer drives in another way than the game, so nobody could play here"));
    }
    say("the reference drives are the same as everywhere");
    let share = share_of_a_tick(world);
    say(&format!("{MOST_PLAYERS} cars take {:.1}% of one processor core", 100.0 * share));
    if share > MOST_SHARE {
        return Err(String::from("this computer is too slow for a full server"));
    }
    if let Some(circuit) = world.circuit.as_ref().filter(|_| settings.opponents.is_some()) {
        let (begin, share) = opponents(circuit, settings.level != Level::Off)?;
        say(&format!("with the computer's drivers in them {:.1}%, and {:.0} ms to begin a race", 100.0 * share, 1000.0 * begin));
        if share > MOST_SHARE {
            return Err(String::from("this computer is too slow for a full server with `opponents`"));
        }
    }
    Ok(())
}

/// How long it takes to begin a race of the computer's drivers alone, in s, and their share of a tick after the start,
/// where all of them are close together.
fn opponents(circuit: &Circuit, has_rules: bool) -> Result<(f64, f64), String> {
    let seats = field_of(70.0, MOST_PLAYERS, 1).into_iter().map(Seat::Driver).collect();
    let start = Start { seats, grid: (0..MOST_PLAYERS).collect(), laps: 1, tyres: Tyres::Warm, seed: 1 };
    let clock = Instant::now();
    let mut contest = Contest::new(circuit, &start).map_err(|refusal| refusal.to_string())?;
    if has_rules {
        contest = contest.with_rules().map_err(|refusal| refusal.to_string())?;
    }
    let begin = clock.elapsed().as_secs_f64();
    while contest.field().phase() != Phase::Racing {
        contest.step(&[]);
    }
    let clock = Instant::now();
    for _ in 0..TICKS {
        contest.step(&[]);
    }
    Ok((begin, clock.elapsed().as_secs_f64() / (TICKS as f64 * DT)))
}

/// A full field, side by side in rows along the track, as before a race.
fn share_of_a_tick(world: &World) -> f64 {
    let car = world.garage.car();
    let cars = vec![car.clone(); MOST_PLAYERS];
    let mut states: Vec<State> = Vec::new();
    for i in 0..MOST_PLAYERS {
        let centre = world.track.centre((i / 2) as f64 * 10.0);
        let aside = if i % 2 == 0 { 2.0 } else { -2.0 };
        states.push(sim::standing(car, &*world.track, centre.position + centre.left * aside, centre.forward));
    }
    let inputs = [ControlInput { throttle: 0.6, aids: Aids::ALL, ..ControlInput::NONE }; MOST_PLAYERS];
    let mut together = Together::new(MOST_PLAYERS);
    let start = Instant::now();
    for _ in 0..TICKS {
        together.step(&cars, &*world.track, &mut states, &inputs);
    }
    start.elapsed().as_secs_f64() / (TICKS as f64 * DT)
}
