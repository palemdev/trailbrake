//! Incident points as docs/PENALTIES.md wants them, counted from outside: any race can be counted, also a recorded one.
//!
//! `Backs` looks into a question that is still open: whether who was hit from behind could be spared the points, and how
//! often that would spare somebody who had braked for nothing.

use driver::Limits;
use race::{Counted, Dice, Fate, Phase, Reference};
use racecraft::{field_of, Contest, Seat, Start, Tyres};
use stewards::{Charge, Points, What};
use tb_types::{SurfaceKind, DT};

use crate::judge;
use crate::limits::{side_by_side, Stranger, CARS, STRANGER};
use crate::whole::{Choice, Ring};

pub struct Tally {
    counted: Counted,
    /// All that gave points, with the car that got them.
    charges: Vec<(usize, Charge)>,
}

/// Since the lights went out, in ticks.
fn time_of(contest: &Contest) -> u64 {
    let field = contest.field();
    if matches!(field.phase(), Phase::Racing | Phase::Over) { field.time() } else { 0 }
}

impl Tally {
    /// Before the first tick.
    fn new(contest: &Contest) -> Tally {
        Tally { counted: Counted::new(contest.race()), charges: Vec::new() }
    }

    fn points(&self) -> &Points {
        self.counted.points()
    }

    /// After each tick.
    fn see(&mut self, contest: &Contest) {
        let field = contest.field();
        self.counted.see(field.runners(), field.together().touches(), time_of(contest), |_| true);
        self.counted.prepare(field.runners());
        for car in 0..field.runners().len() {
            let Some(last) = self.counted.points().last(car) else { continue };
            match self.charges.iter_mut().rev().find(|known| known.0 == car) {
                // It can still become worse.
                Some(known) if known.1.number == last.number => known.1 = *last,
                _ => self.charges.push((car, *last)),
            }
        }
    }

    fn told(&self, contest: &Contest, cars: impl Fn(usize) -> bool) -> Vec<String> {
        let name = |car: usize| if contest.people().contains(&car) { format!("person {car}") } else { format!("car {car}") };
        let mut lines = Vec::new();
        let mut sums = vec![0; contest.race().count()];
        for (car, Charge { time, what, points, .. }) in &self.charges {
            sums[*car] += points;
            if !cars(*car) {
                continue;
            }
            let what = match what {
                What::Contact { other, speed } => format!("contact with {} at {speed:.1} m/s", name(*other)),
                What::Wall { speed } => format!("a wall at {speed:.1} m/s"),
                What::Lost => String::from("lost the car"),
                What::Off => String::from("off the road"),
            };
            lines.push(format!("{:6.1} s: {}: {points} for {what}, {} now", *time as f64 * DT, name(*car), sums[*car]));
        }
        lines
    }
}

/// `races points [RACES [LAPS [SEED]]] [trace]`, `races points back [--tune]` or `races points FILE...`
pub fn points(car: &Choice, words: &[String]) -> Result<(), String> {
    match words.first().map(|word| word.as_str()) {
        Some("back") => judge::backs(car, words.iter().any(|word| word == "--tune")),
        Some(word) if word != "trace" && word.parse::<u64>().is_err() => files(car, words),
        _ => races(car, words),
    }
}

/// Eleven opponents and the stranger of `races limits`, from a grid in any order.
fn races(car: &Choice, words: &[String]) -> Result<(), String> {
    let is_traced = words.last().is_some_and(|word| word == "trace");
    let numbers = &words[..words.len() - is_traced as usize];
    let number = |at: usize, usual: u64| {
        numbers.get(at).map_or(Ok(usual), |word| word.parse().map_err(|_| format!("{word} is no number")))
    };
    let (count, laps, from) = (number(0, 8)?, number(1, 3)? as u32, number(2, 90_000)?);
    let ring = Ring::real(car)?;
    let stranger = Stranger::new(&ring);
    let found = side_by_side(count, |at| -> Result<(Vec<u32>, Vec<String>), String> {
        let seed = from + at;
        let mut seats = vec![Seat::Person(ring.car())];
        seats.extend(field_of(40.0 + (seed * 13 % 50) as f64, CARS - 1, seed).iter().map(|share| Seat::Driver(*share)));
        let mut grid: Vec<usize> = (0..seats.len()).collect();
        Dice::new(seed.wrapping_mul(77)).shuffle(&mut grid);
        let mut contest = ring.contest(&Start { seats, grid, laps, tyres: Tyres::Warm, seed })?;
        let mut stranger = stranger.clone();
        let mut tally = Tally::new(&contest);
        // Until all are home, and not only the stranger.
        while contest.field().phase() != Phase::Ended && contest.field().tick() < 1_500_000 {
            let order = stranger.order(&contest);
            contest.step(&[order]);
            tally.see(&contest);
        }
        let sums = (0..CARS).map(|car| tally.points().of(car)).collect();
        Ok((sums, tally.told(&contest, |_| true)))
    });
    let limit = stewards::limit_for(laps);
    let (mut all, mut strangers) = (Vec::new(), Vec::new());
    for (at, race) in found.into_iter().enumerate() {
        let (sums, notes) = race?;
        if is_traced {
            println!("  race {}", from + at as u64);
            notes.iter().for_each(|note| println!("    {note}"));
        }
        strangers.push(sums[STRANGER]);
        all.extend(sums.iter().enumerate().filter(|sum| sum.0 != STRANGER).map(|sum| *sum.1));
    }
    let told = |sums: &[u32]| {
        let none = sums.iter().filter(|sum| **sum == 0).count();
        format!("{} points in all, {} at most, none for {none}", sums.iter().sum::<u32>(), sums.iter().max().unwrap_or(&0))
    };
    println!("  {count} races of {laps} laps, limit {limit}");
    println!("  {} opponents: {}", all.len(), told(&all));
    println!("  {} strangers: {}", strangers.len(), told(&strangers));
    let out = all.iter().filter(|sum| **sum >= limit).count();
    if out > 0 { Err(format!("{out} opponents reached the limit")) } else { Ok(()) }
}

fn files(car: &Choice, files: &[String]) -> Result<(), String> {
    let ring = Ring::real(car)?;
    for path in files {
        println!("{path}");
        let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        let opened = tape::Recording::open(bytes).map_err(|error| error.to_string());
        let mut player = match opened.and_then(|it| tape::Player::new(it, &ring.files, &ring.circuit).map_err(|error| error.to_string())) {
            Ok(player) => player,
            Err(message) => {
                println!("  can't be played: {message}");
                continue;
            }
        };
        let mut tally = Tally::new(player.contest());
        while player.advance() {
            tally.see(player.contest());
        }
        if player.divergence().is_some() {
            println!("  it went otherwise than when it was recorded, so this says nothing");
            continue;
        }
        let contest = player.contest();
        tally.told(contest, |car| contest.people().contains(&car)).iter().for_each(|line| println!("  {line}"));
        for (car, runner) in contest.field().runners().iter().enumerate() {
            let is_person = contest.people().contains(&car);
            let sum = tally.points().of(car);
            if is_person || sum > 0 {
                let (what, limit) = (if is_person { "person" } else { "car" }, tally.points().limit());
                println!("  {what} {car}: {sum} of {limit} points in {:.0} m", runner.progress().metres());
            }
        }
    }
    Ok(())
}

/// A hit into somebody's back that gives points.
#[derive(Clone, Copy, Debug)]
pub struct Back {
    pub time: u64,
    pub behind: usize,
    pub ahead: usize,
    /// For each of `SHARES`, how long the one ahead braked or lifted shortly before without a need for it, in ticks.
    pub idle: [u32; SHARES.len()],
}

/// The one ahead had to brake or lift if the next bends asked for more than this share of what it can brake.
pub const SHARES: [f64; 4] = [0.1, 0.3, 0.5, 0.7];
/// Whoever did so for longer than this without a need, in ticks, braked for nothing.
pub const IDLE: u32 = 100;
/// How far back one looks, in ticks.
const BEFORE: usize = 2_500;
/// Of what the quickest car drives in a bend. Hardly anybody drives as fast as that.
const USUAL: f64 = 0.9;
/// How far one looks ahead for bends, in m.
const AHEAD: f64 = 300.0;
/// As in `sim/stewards`: their middles are further apart along the track than this share of a car's length, and less
/// than so many m across it.
const BEHIND: f64 = 0.7;
const ACROSS: f64 = 1.5;
/// And a car is in trouble that is slower than this in m/s, or slides by more than this share of its speed.
const CREEPS: f64 = 5.0;
const SLIDES: f64 = 0.21;

/// Finds hits from behind, and whether the one ahead had braked or lifted for nothing by its pedals.
pub struct Backs {
    reference: Reference,
    length: f64,
    /// Of each car: its length in m, and the hardest that it can brake in m/s^2.
    cars: Vec<(f64, f64)>,
    /// Where each was after the last tick, along the track and across it. `None` for whoever doesn't race, or is in trouble.
    places: Vec<Option<(f64, f64)>>,
    /// For each car, the last `BEFORE` ticks, and for which shares it had no need.
    idle: Vec<Vec<u8>>,
    pub found: Vec<Back>,
}

impl Backs {
    pub fn new(contest: &Contest) -> Backs {
        let race = contest.race();
        let of = |place: usize| {
            race.car(place).map_or((1.0, 1.0), |car| {
                let brakes = Limits::of(car).rows.iter().fold(0.0_f64, |most, row| most.max(row.brake));
                (car.body.nose - car.body.tail, brakes)
            })
        };
        Backs {
            reference: contest.reference(),
            length: race.track().info().length,
            cars: (0..race.count()).map(of).collect(),
            places: vec![None; race.count()],
            idle: vec![vec![0; BEFORE]; race.count()],
            found: Vec::new(),
        }
    }

    /// How hard this car has to brake for what is ahead, in m/s^2.
    fn need(&self, car: usize, distance: f64, speed: f64) -> f64 {
        let times = &self.reference.times[self.reference.kinds[car]];
        let size = self.length / times.len() as f64;
        let at = (distance / size) as usize;
        let mut most = 0.0_f64;
        for i in 0..(AHEAD / size) as usize {
            let usual = USUAL * size / times[(at + i) % times.len()];
            // To the middle of that piece.
            let away = ((i as f64 + 0.5) * size - (distance - at as f64 * size)).max(0.5 * size);
            most = most.max((speed * speed - usual * usual) / (2.0 * away));
        }
        most
    }

    /// After each tick.
    pub fn see(&mut self, contest: &Contest) {
        let field = contest.field();
        let time = time_of(contest);
        if time == 0 {
            return;
        }
        for touch in field.together().touches().iter().filter(|touch| touch.speed >= stewards::CONTACT) {
            let [a, b] = touch.cars;
            let (Some(one), Some(other)) = (self.places[a], self.places[b]) else { continue };
            let away = (other.0 - one.0) - ((other.0 - one.0) / self.length).round() * self.length;
            let (behind, ahead) = if away >= 0.0 { (a, b) } else { (b, a) };
            let is_back = away.abs() > BEHIND * 0.5 * (self.cars[a].0 + self.cars[b].0) && (other.1 - one.1).abs() < ACROSS;
            // What is close together gives points once.
            let is_new = !self.found.iter().rev().any(|known| {
                time - known.time < stewards::TOGETHER && [[a, b], [b, a]].contains(&[known.behind, known.ahead])
            });
            if is_back && is_new {
                let mut idle = [0; SHARES.len()];
                for flags in &self.idle[ahead] {
                    for (i, count) in idle.iter_mut().enumerate() {
                        *count += (flags >> i & 1) as u32;
                    }
                }
                self.found.push(Back { time, behind, ahead, idle });
            }
        }
        for (car, runner) in field.runners().iter().enumerate() {
            let place = runner.place().filter(|_| runner.is_on_road());
            let snapshot = runner.snapshot();
            let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
            let own = snapshot.body.orientation.inverse().rotate(snapshot.body.velocity);
            let is_well = runner.fate() == Fate::Racing
                && snapshot.wheels.iter().any(|wheel| is_on(wheel.surface))
                && own.x > CREEPS
                && own.y.abs() < SLIDES * own.x;
            self.places[car] = place.filter(|_| is_well).map(|place| (place.distance, place.offset));
            let mut flags = 0;
            let control = snapshot.control;
            if let Some(place) = place.filter(|_| control.brake > 0.1 || control.throttle < 0.5) {
                let need = self.need(car, place.distance, snapshot.body.velocity.length()) / self.cars[car].1;
                for (i, share) in SHARES.iter().enumerate() {
                    flags |= ((need < *share) as u8) << i;
                }
            }
            self.idle[car][time as usize % BEFORE] = flags;
        }
    }
}
