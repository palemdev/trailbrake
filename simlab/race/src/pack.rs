//! What opponents lose to each other: twelve of them from the grid, and no person. docs/RACECRAFT.md says what for.

use race::Phase;
use racecraft::{field_of, Contest, Seat, Start, Tyres};
use tb_types::DT;

use crate::limits::{follow, side_by_side, Findings, CARS};
use crate::whole::{Choice, Ring};

/// A race ends after so many s. By then the field has sorted itself out, and most of the fighting is over.
const LASTS: f64 = 62.0;
/// So many races from the first seed, unless one asks for others.
const RACES: (u64, u64) = (4, 101);
/// It counts from so many m after the line on, when the cars go one behind the other for the first time.
const BEGINS: f64 = 240.0;
/// The way of a car is kept every so many ticks.
const KEEPS: u64 = 10;

/// How far a car alone has come from the grid, every `KEEPS` ticks after the lights, in m.
struct Alone {
    share: f64,
    ways: Vec<f64>,
}

impl Alone {
    fn new(ring: &Ring, share: f64) -> Result<Alone, String> {
        let mut contest = contest(ring, &[share], 0)?;
        let mut ways = Vec::new();
        // Nobody takes longer than that for the way of a race.
        while (contest.field().time() as f64) * DT < LASTS + 1.0 {
            contest.step(&[]);
            if contest.field().phase() == Phase::Racing && contest.field().time() % KEEPS == 0 {
                ways.push(contest.field().runners()[0].progress().metres());
            }
        }
        Ok(Alone { share, ways })
    }

    /// When it has come so far, in s.
    fn time(&self, metres: f64) -> f64 {
        let i = self.ways.partition_point(|way| *way < metres).clamp(1, self.ways.len() - 1);
        let (from, to) = (self.ways[i - 1], self.ways[i]);
        let past = math::clamp(math::divide_or(metres - from, to - from, 0.0), 0.0, 1.0);
        (i as f64 + past) * KEEPS as f64 * DT
    }
}

fn contest(ring: &Ring, shares: &[f64], seed: u64) -> Result<Contest, String> {
    let seats = shares.iter().map(|share| Seat::Driver(*share)).collect();
    ring.contest(&Start { seats, grid: (0..shares.len()).collect(), laps: 3, tyres: Tyres::Warm, seed })
}

/// By how many s the flying lap of the best driver alone is slower than the one that it plans. Drivers that are slow without
/// anybody near would else seem to lose nothing to others.
fn slower_alone(ring: &Ring) -> Result<f64, String> {
    let length = ring.circuit.track().info().length;
    let mut contest = contest(ring, &[1.0], 0)?;
    let mut began = None;
    while contest.field().time() < 600_000 {
        contest.step(&[]);
        let (time, metres) = (contest.field().time() as f64 * DT, contest.field().runners()[0].progress().metres());
        match began {
            None if metres >= length => began = Some(time),
            Some(began) if metres >= 2.0 * length => return Ok(time - began - ring.circuit.plan_beside(1.0, &[]).time),
            _ => {}
        }
    }
    Err(String::from("an opponent alone doesn't get round"))
}

/// `races pack [RACES [SEED]] [trace]`
pub fn pack(choice: &Choice, words: &[String]) -> Result<(), String> {
    let has_trace = words.last().is_some_and(|word| word == "trace");
    let numbers: Result<Vec<u64>, String> = words[..words.len() - has_trace as usize]
        .iter()
        .map(|word| word.parse().map_err(|_| String::from("see src/main.rs")))
        .collect();
    let numbers = numbers?;
    let count = numbers.first().copied().unwrap_or(RACES.0).max(1);
    let seed = numbers.get(1).copied().unwrap_or(RACES.1);
    let ring = Ring::real(choice)?;
    // Each field of this strength has the same shares, and only who has which differs.
    let shares = field_of(100.0, CARS, 0);
    let alone: Result<Vec<Alone>, String> =
        side_by_side(CARS as u64, |i| Alone::new(&ring, shares[i as usize])).into_iter().collect();
    let alone = alone?;
    let slower = slower_alone(&ring)?;
    let races = side_by_side(count, |i| -> Result<(Findings, f64, f64), String> {
        let shares = field_of(100.0, CARS, seed + i);
        let contest = contest(&ring, &shares, seed + i)?;
        let mut last = vec![0.0; CARS];
        let mut begun = vec![0.0; CARS];
        let watched = |contest: &Contest| {
            let time = contest.field().time() as f64 * DT;
            for (car, runner) in contest.field().runners().iter().enumerate() {
                last[car] = runner.progress().metres();
                if last[car] < BEGINS {
                    begun[car] = time;
                }
            }
            time >= LASTS
        };
        let found = follow(&ring, contest, |_| race::Order::NONE, watched)?;
        let lost = |car: usize| {
            let alone = alone.iter().find(|alone| alone.share == shares[car]).unwrap_or(&alone[0]);
            found.time - begun[car] - (alone.time(last[car]) - alone.time(BEGINS))
        };
        let lost = (0..CARS).map(lost).sum::<f64>();
        let raced = begun.iter().map(|begun| found.time - begun).sum::<f64>();
        Ok((found, lost, raced / 60.0))
    });
    let (mut lost, mut time, mut passes, mut returns, mut off, mut put_back) = (0.0, 0.0, 0, 0, 0.0_f64, 0);
    let mut hits = Vec::new();
    for (i, race) in races.into_iter().enumerate() {
        let (found, its, raced) = race?;
        (lost, time) = (lost + its, time + raced);
        (passes, returns, put_back) = (passes + found.passes, returns + found.back_and_forth, put_back + found.returns);
        off = off.max(found.worst_off);
        for trip in found.trips.iter().filter(|trip| has_trace && trip.time > 0.3) {
            println!("  race {}: {trip:.1?}", seed + i as u64);
        }
        for contact in found.contacts.iter().filter(|contact| contact.speed > 1.0) {
            hits.push(contact.speed);
            if has_trace {
                println!("  race {}: {contact:.1?}", seed + i as u64);
            }
        }
    }
    let above = |speed: f64| hits.iter().filter(|hit| **hit > speed).count();
    println!(
        "{}: {count} races of {CARS} opponents from seed {seed}, {LASTS} s each: each loses {:.2} s a minute, with {:.1} passes \
         a race and {:.2} changes there and back a minute and car | hits above 1 m/s: {}, above 2: {}, the hardest {:.1} | \
         longest off the road {off:.2} s, {put_back} put back | the best alone is {slower:+.2} s a lap from its plan",
        choice.car,
        lost / time,
        passes as f64 / count as f64,
        returns as f64 / time,
        above(1.0),
        above(2.0),
        hits.iter().fold(0.0_f64, |most, hit| most.max(*hit)),
    );
    Ok(())
}
