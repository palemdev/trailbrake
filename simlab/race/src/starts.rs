//! How opponents get away from the grid, against a person who holds the throttle down.

use race::{Fate, Order};
use racecraft::{Contest, Seat, Start, Tyres};
use tb_types::{Aids, ControlInput, DT};

use crate::whole::Ring;

/// The way that is timed, in m.
const WAY: f64 = 60.0;
/// How much later than the person the strongest and the weakest opponent may be there, in s.
const STRONGEST: f64 = 0.01;
const WEAKEST: f64 = 0.21;

/// The time in s that the first car on the grid takes for `WAY`. A person stands behind it, or is it.
fn time(ring: &Ring, share: Option<f64>) -> Result<f64, String> {
    let mut seats = vec![Seat::Person(ring.car())];
    let mut grid = vec![0];
    if let Some(share) = share {
        seats.push(Seat::Driver(share));
        grid.insert(0, 1);
    }
    let car = grid[0];
    let start = Start { seats, grid, laps: 1, tyres: Tyres::Warm, seed: 1 };
    let mut contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let speeds = sim::info(&ring.car()).shift_speeds;
    let begin = contest.field().runners()[car].progress().metres();
    let mut input = ControlInput { throttle: 1.0, aids: Aids::ALL, ..ControlInput::NONE };
    while contest.field().time() < 20_000 {
        let runner = &contest.field().runners()[0];
        let snapshot = runner.snapshot();
        let is_first = car == 0 && runner.fate() == Fate::Racing;
        let up = speeds.get((snapshot.gear.max(1) - 1) as usize);
        if is_first && snapshot.next_gear == snapshot.gear && up.is_some_and(|up| snapshot.engine_speed >= *up) {
            input.shift_up = input.shift_up.wrapping_add(1);
        }
        contest.step(&[if car == 0 { Order { input, ..Order::NONE } } else { Order::NONE }]);
        if contest.field().runners()[car].progress().metres() - begin >= WAY {
            return Ok(contest.field().time() as f64 * DT);
        }
    }
    Err(String::from("a car doesn't get away"))
}

/// `races starts`
pub fn starts() -> Result<(), String> {
    let ring = Ring::real()?;
    let (person, strongest, weakest) = (time(&ring, None)?, time(&ring, Some(1.0))?, time(&ring, Some(0.6))?);
    println!(
        "{WAY} m from the grid: {person:.3} s at full throttle, {strongest:.3} s at strength 100 and {weakest:.3} s at 0"
    );
    if strongest > person + STRONGEST || weakest > person + WEAKEST || weakest < strongest {
        return Err(String::from("the opponents don't get away as they should"));
    }
    Ok(())
}
