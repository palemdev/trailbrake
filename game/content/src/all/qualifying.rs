//! The laps with which the opponents qualify. Each really drives them, alone on the track and much faster than real time,
//! on a thread beside the game. Their calculated laps would be up to 2.4 s too quick, as docs/RACE-WEEKENDS.md says.

use crate::files::{making, Making};
use race::{Dice, Phase};
use racecraft::{Circuit, Contest, Seat, Start, Tyres};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tb_types::Lap;
use timing::Timer;
use weekend::{Driven, LAPS};

/// In ticks. Whoever takes longer for a lap doesn't get any further.
const MOST_FOR_A_LAP: u64 = 300_000;

/// The laps of some opponents, which come when all have driven. Whoever drops it stops them.
pub struct Qualifying {
    making: Option<Making<Vec<Driven>>>,
    is_unwanted: Arc<AtomicBool>,
}

impl Qualifying {
    /// Each share of the grip is one opponent's, and the results have the same order. The same seed gives the same laps.
    pub fn start(circuit: &Circuit, shares: &[f64], tyres: Tyres, seed: u64) -> Qualifying {
        let is_unwanted = Arc::new(AtomicBool::new(false));
        let (circuit, shares, stop) = (circuit.clone(), shares.to_vec(), is_unwanted.clone());
        let making = making(move || drive_all(&circuit, &shares, tyres, seed, &stop));
        Qualifying { making: Some(making), is_unwanted }
    }

    pub fn is_done(&self) -> bool {
        self.making.as_ref().is_none_or(|making| making.is_done())
    }

    /// Waits until all have driven. An error is a fault of the program.
    pub fn driven(mut self) -> Result<Vec<Driven>, String> {
        self.making.take().ok_or(String::from("the opponents' laps are gone"))?.take()
    }
}

impl Drop for Qualifying {
    fn drop(&mut self) {
        self.is_unwanted.store(true, Ordering::Relaxed);
    }
}

fn drive_all(circuit: &Circuit, shares: &[f64], tyres: Tyres, seed: u64, is_unwanted: &AtomicBool) -> Vec<Driven> {
    // With one seed for all, those with the same share would drive the same laps.
    let mut dice = Dice::new(seed);
    shares.iter().map(|&share| drive(circuit, share, tyres, dice.number(), is_unwanted)).collect()
}

/// The laps that don't count. The first one begins on the grid, at rest, and only gets them going. The player begins 250 m
/// before the line and has none. With cold tyres that lap would be worth more than a second to the racing cars, so it counts
/// then, slow as it is: the lap after it has tyres like the player's second one.
fn laps_before(tyres: Tyres) -> usize {
    match tyres {
        Tyres::Warm => 1,
        Tyres::Cold => 0,
    }
}

/// It takes about half a second for each lap of a real track.
fn drive(circuit: &Circuit, share: f64, tyres: Tyres, seed: u64, is_unwanted: &AtomicBool) -> Driven {
    let mut driven = Driven { laps: [None; LAPS] };
    let first = laps_before(tyres);
    // One lap more than it needs, so that the race never ends first.
    let laps = (first + LAPS + 1) as u32;
    let start = Start { seats: vec![Seat::Driver(share)], grid: vec![0], laps, tyres, seed };
    let Ok(mut contest) = Contest::new(circuit, &start) else { return driven };
    let mut timer = Timer::new(circuit.track().info());
    // How many laps have begun, and when the last one did.
    let (mut begun, mut since) = (0, 0);
    let mut timed = 0;
    while begun <= first + LAPS && !is_unwanted.load(Ordering::Relaxed) {
        contest.step(&[]);
        let field = contest.field();
        if field.phase() == Phase::Ended || field.tick() - since > MOST_FOR_A_LAP {
            break;
        }
        let times = timer.after(field.runners()[0].snapshot());
        let count = timer.details().laps;
        if count != timed {
            timed = count;
            if let Some(lap) = begun.checked_sub(first + 1).and_then(|lap| driven.laps.get_mut(lap)) {
                *lap = times.last;
            }
        }
        if matches!(times.lap, Lap::Timed { ticks: 0, .. }) {
            (begun, since) = (begun + 1, field.tick());
        }
    }
    driven
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oval() -> Circuit {
        let track = track::parse_track(include_str!("shipped/reference.track")).unwrap();
        let car = car_file::parse_car(include_str!("shipped/roadster.car")).unwrap();
        Circuit::unpractised(Arc::new(track), &car)
    }

    /// Two with the same share drive laps of their own, and both come again from the same seed. The lap that begins at rest
    /// isn't among them: it would be seconds slower than the other.
    #[test]
    fn laps_come_again_and_leave_out_the_first() {
        let circuit = oval();
        let drive = || drive_all(&circuit, &[0.9, 0.9], Tyres::Warm, 5, &AtomicBool::new(false));
        let driven = drive();
        assert!(driven == drive() && driven[0] != driven[1], "{driven:?}");
        for Driven { laps } in &driven {
            let [Some(one), Some(two)] = laps else { panic!("{driven:?}") };
            assert!(one.is_valid && two.is_valid && one.ticks.abs_diff(two.ticks) < 500, "{driven:?}");
        }
    }

    /// So nobody has warmer tyres than the player.
    #[test]
    fn with_cold_tyres_the_lap_from_the_grid_counts() {
        let driven = drive(&oval(), 0.9, Tyres::Cold, 5, &AtomicBool::new(false));
        let [Some(one), Some(two)] = driven.laps else { panic!("{driven:?}") };
        assert!(one.ticks > two.ticks + 1_000, "{driven:?}");
    }

    #[test]
    fn whoever_is_unwanted_stops() {
        let driven = drive_all(&oval(), &[0.9; 11], Tyres::Warm, 5, &AtomicBool::new(true));
        assert!(driven == [Driven { laps: [None; LAPS] }; 11]);
    }
}
