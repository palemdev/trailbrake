//! A whole field against one person, for what that person feels: how easily they get past, whether the opponents slow down
//! for them, attack them, and hold their own place.

use math::FORWARD;
use race::Phase;
use racecraft::{field_of, Contest, Seat, Start, Tyres, Yields};
use tb_types::{SurfaceKind, DT};

use crate::attacker::{Attacker, Skill};
use crate::limits::{follow, side_by_side, Findings, CARS};
use crate::whole::{Choice, Ring};

/// A race lasts so many s.
const LASTS: f64 = 60.0;
const RACES: (u64, u64) = (8, 501);
/// The place is read every so many s.
const READS: usize = 10;
const READINGS: usize = (LASTS as usize) / READS;
/// An opponent is near the person with less than so many m between their middles.
const NEAR: f64 = 30.0;

/// How many cars are ahead of the person on the grid.
const BACK: usize = CARS - 1;
const FRONT: usize = 2;
/// Their share of the grip there. In front, that is so little that most opponents want to get past.
const SLOWER: f64 = 0.96;
/// Whoever slides at more than this angle, as a cosine, has lost the car, unless they are slower than this in m/s.
const SPINS: (f64, f64) = (0.8, 6.0);

/// What one race was like for the person.
#[derive(Clone, Default)]
struct Felt {
    places: [f64; READINGS],
    /// How long opponents were near the person, and how long they were slower for the person or for others then, in s.
    near: f64,
    for_person: f64,
    for_others: f64,
    /// Times that an opponent went past the person, and the other way round.
    lost: u32,
    won: u32,
    /// Places in m from the start line at which the person won them.
    where_won: Vec<f64>,
    /// How long the person had no wheel on the road, in s, and how often they lost the car.
    off: f64,
    spins: u32,
    /// How long opponents that race were slower than 8 m/s after the first 10 s, in s.
    crawls: f64,
}

fn race_of(ring: &Ring, skill: &Skill, ahead: usize, seed: u64) -> Result<(Felt, Findings), String> {
    let mut seats = vec![Seat::Person(ring.car())];
    seats.extend(field_of(100.0, CARS - 1, seed).iter().map(|share| Seat::Driver(*share)));
    let mut grid: Vec<usize> = (1..seats.len()).collect();
    grid.insert(ahead, 0);
    let mut is_ahead: Vec<bool> = (0..CARS).map(|seat| grid.iter().position(|car| *car == seat) < Some(ahead)).collect();
    let contest = ring.contest(&Start { seats, grid, laps: 3, tyres: Tyres::Warm, seed })?;
    let mut attacker = Attacker::new(ring, skill);
    let mut felt = Felt::default();
    let mut spins = false;
    let length = ring.car_length();
    let watched = |contest: &Contest| {
        let field = contest.field();
        if field.phase() != Phase::Racing {
            return false;
        }
        let ticks = field.time();
        if ticks % 100 == 0 {
            let time = ticks as f64 * DT;
            let own = field.runners()[0].progress().metres();
            let reading = ticks as usize / (READS * 1000);
            if ticks as usize % (READS * 1000) == 0 && reading > 0 && reading <= READINGS {
                felt.places[reading - 1] = 1.0 + field.order().iter().position(|seat| *seat == 0).unwrap_or(0) as f64;
            }
            let snapshot = field.runners()[0].snapshot();
            let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
            if !snapshot.wheels.iter().any(|wheel| is_on(wheel.surface)) {
                felt.off += 0.1;
            }
            let body = &snapshot.body;
            let along = body.velocity.normalized_or(FORWARD).dot(body.orientation.rotate(FORWARD));
            let has_lost_it = along < SPINS.0 && body.velocity.length() > SPINS.1;
            felt.spins += (has_lost_it && !spins) as u32;
            spins = has_lost_it;
            for seat in 1..CARS {
                let runner = &field.runners()[seat];
                let gap = runner.progress().metres() - own;
                if (is_ahead[seat] && gap < -length) || (!is_ahead[seat] && gap > length) {
                    is_ahead[seat] = !is_ahead[seat];
                    if is_ahead[seat] {
                        felt.lost += 1;
                    } else {
                        felt.won += 1;
                        felt.where_won.push(own);
                    }
                }
                if time > 10.0 && runner.snapshot().body.velocity.length() < 8.0 {
                    felt.crawls += 0.1;
                }
                let (Some(reason), Some(order)) = (contest.reason(seat), contest.orders().get(seat)) else { continue };
                if gap.abs() < NEAR && time > 3.0 {
                    felt.near += 0.1;
                    let is_held = order.input.brake > reason.brake + 0.05 || order.input.throttle < reason.throttle - 0.05;
                    match reason.yields {
                        Yields::Beside(0) | Yields::Behind(0) if is_held => felt.for_person += 0.1,
                        Yields::Beside(_) | Yields::Behind(_) if is_held => felt.for_others += 0.1,
                        _ => {}
                    }
                }
            }
        }
        ticks as f64 * DT >= LASTS
    };
    let found = follow(ring, contest, |contest| attacker.order(contest, 0), watched)?;
    Ok((felt, found))
}

/// `races fight [RACES [SEED]] [WAY...] [trace]`
pub fn fight(choice: &Choice, words: &[String]) -> Result<(), String> {
    let has_trace = words.last().is_some_and(|word| word == "trace");
    let (words, ways): (Vec<&String>, Vec<&String>) =
        words[..words.len() - has_trace as usize].iter().partition(|word| word.parse::<u64>().is_ok());
    let numbers: Result<Vec<u64>, String> = words
        .iter()
        .map(|word| word.parse().map_err(|_| String::from("see src/main.rs")))
        .collect();
    let numbers = numbers?;
    let count = numbers.first().copied().unwrap_or(RACES.0).max(1);
    let seed = numbers.get(1).copied().unwrap_or(RACES.1);
    let ring = Ring::real(choice)?;
    let mut kinds: Vec<(Skill, usize, String)> = vec![(Skill::stubborn(&ring, SLOWER), FRONT, String::from("from third, slower"))];
    if ways.is_empty() {
        kinds.push((Skill::practised(&ring), BACK, String::from("from the back")));
    }
    for way in ways {
        kinds.push((Skill::recorded(&ring, way)?, BACK, way.rsplit('/').next().unwrap_or("").to_string()));
    }
    let parts = kinds.len() as u64;
    let races = side_by_side(count * parts, |i| {
        let (skill, ahead, _) = &kinds[(i % parts) as usize];
        race_of(&ring, skill, *ahead, seed + i / parts)
    });
    let mut told: Vec<Vec<(Felt, Findings)>> = vec![Vec::new(); kinds.len()];
    for (i, race) in races.into_iter().enumerate() {
        told[i % kinds.len()].push(race?);
    }
    println!("{}: {count} races of {LASTS} s from seed {seed} against {} opponents of strength 100", choice.car, CARS - 1);
    for ((_, _, name), races) in kinds.iter().zip(&told) {
        let mean = |of: &dyn Fn(&(Felt, Findings)) -> f64| races.iter().map(of).sum::<f64>() / count as f64;
        let places: Vec<String> = (0..READINGS).map(|k| format!("{:.1}", mean(&|race| race.0.places[k]))).collect();
        let near = mean(&|race| race.0.near).max(0.1);
        println!(
            "  {}: place {} every {READS} s | gets past {:.1} times a race, and they past them {:.1} times",
            name,
            places.join(" "),
            mean(&|race| race.0.won as f64),
            mean(&|race| race.0.lost as f64)
        );
        println!(
            "    opponents near the person: {near:.0} s a race, slowed down by them {:.1}% and by others {:.1}% of it",
            100.0 * mean(&|race| race.0.for_person) / near,
            100.0 * mean(&|race| race.0.for_others) / near
        );
        let hits = |is_theirs: bool, least: f64| {
            mean(&|race| {
                let is_it = |contact: &&crate::limits::Contact| {
                    (contact.behind == 0 || contact.ahead == 0) == is_theirs && contact.speed > least
                };
                race.1.contacts.iter().filter(is_it).count() as f64
            })
        };
        let hardest = |is_theirs: bool| {
            let of = |race: &(Felt, Findings)| {
                let theirs = race.1.contacts.iter().filter(|it| (it.behind == 0 || it.ahead == 0) == is_theirs);
                theirs.fold(0.0_f64, |most, contact| most.max(contact.speed))
            };
            races.iter().map(of).fold(0.0_f64, f64::max)
        };
        println!(
            "    contacts a race with the person {:.1}, above 2 m/s {:.1}, above 5 {:.1}, hardest {:.1} | among opponents {:.1}, \
             above 2 {:.1}, above 5 {:.1}, hardest {:.1}",
            hits(true, 0.0),
            hits(true, 2.0),
            hits(true, 5.0),
            hardest(true),
            hits(false, 0.0),
            hits(false, 2.0),
            hits(false, 5.0),
            hardest(false)
        );
        let rammed = |least: f64| {
            mean(&|race| {
                let is_it = |it: &&crate::limits::Contact| it.ahead == 0 && it.speed > least;
                race.1.contacts.iter().filter(is_it).count() as f64
            })
        };
        println!(
            "    of those a race by somebody behind the person {:.1}, above 1 m/s {:.1}, above 2 {:.1}, above 4 {:.1}",
            rammed(0.0),
            rammed(1.0),
            rammed(2.0),
            rammed(4.0)
        );
        println!(
            "    a race: the person off the road {:.1} s, and loses the car {:.1} times | opponents off the road {:.1} s and slower \
             than 8 m/s {:.1} s, {:.1} put back, {:.1} out",
            mean(&|race| race.0.off),
            mean(&|race| race.0.spins as f64),
            mean(&|race| race.1.trips.iter().map(|trip| trip.time).sum::<f64>()),
            mean(&|race| race.0.crawls),
            mean(&|race| race.1.returns as f64),
            mean(&|race| race.1.out as f64)
        );
        if has_trace {
            let length = ring.circuit.track().info().length;
            let mut won: Vec<f64> = races.iter().flat_map(|race| race.0.where_won.iter().map(|at| at.rem_euclid(length))).collect();
            won.sort_by(f64::total_cmp);
            println!("    got past at {won:.0?} m");
            for (i, race) in races.iter().enumerate() {
                for contact in race.1.contacts.iter().filter(|contact| contact.speed > 3.0) {
                    println!("    race {}: {contact:.1?}", seed + i as u64);
                }
                for trip in race.1.trips.iter().filter(|trip| trip.time > 0.3 || trip.wall > 1.0) {
                    println!("    race {}: {trip:.1?}", seed + i as u64);
                }
            }
        }
    }
    Ok(())
}
