//! Several people stand across the road in a tight bend, opponents come up behind them, and then the people ask to be put
//! back. In a street nobody gets past until they do.

use driver::{Driver, Hands, Limits};
use race::{Dice, Fate, Order, Runner, Wish};
use racecraft::{Contest, Seat, Start, Tyres};
use tb_types::{Aids, ControlInput, DT};

use crate::limits::side_by_side;
use crate::strangers::lap;
use crate::whole::{Choice, Ring};

/// So many people stand there, and so many opponents come, with so many trials for each bend.
const PEOPLE: usize = 4;
const OPPONENTS: usize = 8;
const TRIALS: u64 = 6;
/// The first opponent begins so many m before them, and each one so many m behind the one before, and up to as much more.
const BEFORE: f64 = 260.0;
const APART: f64 = 12.0;
/// The first of them asks to be put back once each opponent has been slower than this in m/s, which has to be so many ticks
/// after the start at the latest. The next ones ask so long after each other.
const STOPS: f64 = 1.0;
const STOPPED: u64 = 30_000;
const NEXT: u64 = 1_500;
/// They all have to be so many m past the bend within so many ticks.
const PAST: f64 = 300.0;
const LASTS: u64 = 120_000;
/// How hard an opponent may hit a person in m/s. `races starts` allows as much for any touch, but here those between
/// opponents in the queue, and those that a person brought about, are only told.
const TOUCHES: f64 = 1.0;

#[derive(Default)]
struct Found {
    /// The hardest hit in m/s by an opponent, on a person who stands there or whom it came towards, and on another opponent.
    person: f64,
    opponent: f64,
    /// The hardest of all other touches with a person who drives again, which say nothing about the opponents.
    own: f64,
    /// How far back somebody was put at most, in m, and when all were past in s.
    back: f64,
    done: Option<f64>,
    /// Not each of the opponents has stopped.
    goes_on: bool,
    out: usize,
    /// What `trace` says about each touch that is too hard.
    touches: Vec<String>,
}

/// People who drive off again keep behind whoever is ahead of them, however far to the side: in a street there is no room.
fn keep_behind(contest: &Contest, seat: usize, length: f64, input: &mut ControlInput) {
    let me = &contest.field().runners()[seat];
    let Some(place) = me.place() else { return };
    let speed = me.snapshot().body.velocity.length();
    for other in contest.field().runners().iter().filter(|other| other.is_on_road()) {
        let Some(its) = other.place() else { continue };
        let gap = (its.distance - place.distance).rem_euclid(length);
        if gap == 0.0 || gap > 80.0 {
            continue;
        }
        // It could still stop 7 m behind it with 5 m/s² if that one kept its speed.
        let most = other.snapshot().body.velocity.length() + (2.0 * 5.0 * (gap - 7.0).max(0.0)).sqrt();
        if speed > most - 1.0 {
            input.throttle = 0.0;
        }
        if speed > most {
            input.brake = input.brake.max((0.5 * (speed - most)).min(1.0));
        }
    }
}

/// Where a car was on the track right before a touch, and how it moved there.
#[derive(Clone, Copy)]
struct Move {
    /// Along the track, and to its left, in m and in m/s.
    metres: f64,
    offset: f64,
    along: f64,
    aside: f64,
}

impl Move {
    fn of(ring: &Ring, runner: &Runner) -> Move {
        let velocity = runner.snapshot().body.velocity;
        let metres = runner.progress().metres();
        runner.place().map_or(Move { metres, offset: 0.0, along: 0.0, aside: 0.0 }, |place| {
            let centre = ring.circuit.track().centre(place.distance);
            Move { metres, offset: place.offset, along: velocity.dot(centre.forward), aside: velocity.dot(centre.left) }
        })
    }

    /// How fast it came towards another car in m/s: from behind, backwards, or across the track unless one is right ahead of
    /// the other. A car that spins may hit harder than this tells.
    fn towards(&self, other: &Move, width: f64) -> f64 {
        let lengthwise = if other.metres > self.metres { self.along - other.along } else { -self.along };
        let apart = other.offset - self.offset;
        let across = if apart.abs() > 0.5 * width { self.aside * apart.signum() } else { 0.0 };
        lengthwise.max(across).max(0.0)
    }
}

fn trial(ring: &Ring, quick: &[(sim::State, f64)], spot: f64, seed: u64) -> Result<Found, String> {
    let track = ring.circuit.track();
    let length = track.info().length;
    let mut dice = Dice::new(seed ^ 0xb10c);
    let mut share = |parts: u64| dice.below(parts) as f64 / parts as f64;
    let mut seats: Vec<Seat> = (0..PEOPLE).map(|_| Seat::Person(ring.car())).collect();
    seats.extend((0..OPPONENTS).map(|i| Seat::Driver(1.0 - 0.02 * i as f64)));
    let start = Start { grid: (0..seats.len()).collect(), seats, laps: 5, tyres: Tyres::Warm, seed };
    let centre = track.centre(spot);
    let mut cars = Vec::new();
    for i in 0..PEOPLE {
        let across = (i as f64 + 0.5) / PEOPLE as f64;
        let offset = centre.width_left - across * (centre.width_left + centre.width_right);
        // Turned to one side and the other.
        let angle = (0.4 + 0.8 * share(100)) * if i % 2 == 0 { 1.0 } else { -1.0 };
        let forward = centre.forward * elementary::cos(angle) + centre.left * elementary::sin(angle);
        cars.push((sim::standing(&ring.car(), track, centre.position + centre.left * offset, forward), spot + length));
    }
    let mut at = spot + length - BEFORE;
    for _ in 0..OPPONENTS {
        // One of the kept states is there, or up to 10 m further on.
        let place = at.rem_euclid(length);
        let (state, past) = quick.iter().find(|(_, past)| *past >= place).or(quick.first()).ok_or("a lap without places")?;
        cars.push((state.clone(), past + length * ((at - past) / length).round()));
        at -= APART * (1.0 + share(100));
    }
    let mut contest = ring.contest(&start)?.moving(&cars);
    let limits = Limits::of(&ring.car());
    let width = ring.car().body.width;
    let line = ring.circuit.plan_beside(1.0, &[]);
    let driver = |_| Driver::new(&limits, &sim::info(&ring.car()), Hands::QUICK, DT);
    let mut drivers: Vec<Driver> = (0..PEOPLE).map(driver).collect();
    let mut found = Found::default();
    let mut epochs: Vec<u64> = contest.field().runners().iter().map(|runner| runner.snapshot().epoch).collect();
    let mut before: Vec<f64> = contest.field().runners().iter().map(|runner| runner.progress().metres()).collect();
    let mut was_put_back = vec![false; epochs.len()];
    let mut has_stopped = [false; OPPONENTS];
    let mut asks = None;
    while contest.field().time() < LASTS {
        let time = contest.field().time();
        for (i, has_stopped) in has_stopped.iter_mut().enumerate() {
            *has_stopped |= contest.field().runners()[PEOPLE + i].snapshot().body.velocity.length() < STOPS;
        }
        if asks.is_none() && (!has_stopped.contains(&false) || time > STOPPED) {
            asks = Some(time);
            found.goes_on = has_stopped.contains(&false);
        }
        let orders: Vec<Order> = (0..PEOPLE)
            .map(|seat| {
                if was_put_back[seat] {
                    let mut input = drivers[seat].drive(&line, contest.field().runners()[seat].snapshot());
                    input.aids = Aids::ALL;
                    keep_behind(&contest, seat, length, &mut input);
                    return Order { input, ..Order::NONE };
                }
                let wish = if asks.is_some_and(|asks| time > asks + NEXT * seat as u64) { Wish::PutBack } else { Wish::None };
                Order { input: ControlInput { brake: 1.0, aids: Aids::ALL, ..ControlInput::NONE }, wish }
            })
            .collect();
        // The touch itself changes how they move.
        let moves: Vec<Move> = contest.field().runners().iter().map(|runner| Move::of(ring, runner)).collect();
        contest.step(&orders);
        let field = contest.field();
        for (seat, runner) in field.runners().iter().enumerate() {
            let metres = runner.progress().metres();
            if runner.snapshot().epoch != epochs[seat] {
                epochs[seat] = runner.snapshot().epoch;
                was_put_back[seat] = true;
                found.back = found.back.max(before[seat] - metres);
            }
            before[seat] = metres;
        }
        for touch in field.together().touches() {
            let [one, other] = touch.cars;
            let (person, opponent) = (one.min(other), one.max(other));
            // Whatever the person does, an opponent mustn't come towards them by more than it may hit them with.
            let comes = moves[opponent].towards(&moves[person], width);
            let (blamed, most) = if person >= PEOPLE {
                ("", &mut found.opponent)
            } else if opponent >= PEOPLE && (!was_put_back[person] || comes > TOUCHES) {
                (", an opponent's fault", &mut found.person)
            } else {
                ("", &mut found.own)
            };
            *most = most.max(touch.speed);
            if touch.speed > TOUCHES {
                let sides = touch.cars.map(|seat| {
                    let speed = field.runners()[seat].snapshot().body.velocity.length();
                    let who = if seat < PEOPLE { "person" } else { "opponent" };
                    format!("{who} {seat} at {:.0} m with {speed:.1} m/s", before[seat] - length)
                });
                let time = field.time() as f64 * DT;
                let [first, second] = [(one, other), (other, one)].map(|(a, b)| moves[a].towards(&moves[b], width));
                found.touches.push(format!(
                    "{time:.1} s: {:.1} m/s, {} and {}, towards each other with {first:.1} and {second:.1}{blamed}",
                    touch.speed, sides[0], sides[1]
                ));
            }
        }
        let is_past = |seat: usize| field.runners()[seat].fate() == Fate::Out || before[seat] > spot + length + PAST;
        if (0..before.len()).all(is_past) {
            found.done = Some(field.time() as f64 * DT);
            break;
        }
    }
    found.out = contest.field().runners().iter().filter(|runner| runner.fate() == Fate::Out).count();
    Ok(found)
}

/// `races pileup [trace]`: whether they stop, and get going again.
pub fn pileup(car: &Choice, words: &[String]) -> Result<(), String> {
    let traces = words.first().is_some_and(|word| word == "trace");
    let ring = Ring::real(car)?;
    let spots = ring.marks.tight;
    if spots.is_empty() {
        return Err(String::from("simlab/race/src/whole.rs names no tight bends of this track"));
    }
    let mut person = Driver::new(&Limits::of(&ring.car()), &sim::info(&ring.car()), Hands::QUICK, DT);
    let line = ring.circuit.plan_beside(1.0, &[]);
    let quick = lap(&ring, |contest| {
        let mut input = person.drive(&line, contest.field().runners()[0].snapshot());
        input.aids = Aids::ALL;
        Order { input, ..Order::NONE }
    })?;
    let mut is_good = true;
    let results = side_by_side(TRIALS * spots.len() as u64, |i| trial(&ring, &quick.states, spots[(i / TRIALS) as usize], i));
    for (i, chunk) in results.chunks(TRIALS as usize).enumerate() {
        let mut all = Vec::new();
        for found in chunk {
            all.push(found.as_ref().map_err(|error| error.clone())?);
        }
        let most = |of: fn(&Found) -> f64| all.iter().fold(0.0_f64, |most, found| most.max(of(found)));
        let goes_on = all.iter().filter(|found| found.goes_on).count();
        let stuck = all.iter().filter(|found| found.done.is_none()).count();
        let out: usize = all.iter().map(|found| found.out).sum();
        println!(
            "at {:.0} m, {TRIALS} times: an opponent hit a person with {:.1} m/s at most, and another opponent with {:.1}; the \
             people hit somebody with {:.1}; put back by up to {:.0} m; all past after {:.0} s at most, {stuck} times not at \
             all, {goes_on} times somebody didn't stop, and {out} cars out",
            spots[i],
            most(|found| found.person),
            most(|found| found.opponent),
            most(|found| found.own),
            most(|found| found.back),
            most(|found| found.done.unwrap_or(0.0)),
        );
        if traces {
            for (j, found) in all.iter().enumerate() {
                println!(
                    "  {j}: {:.1}, {:.1} and {:.1} m/s, {:.0} m, {:?} s, {} out",
                    found.person, found.opponent, found.own, found.back, found.done, found.out
                );
                for touch in &found.touches {
                    println!("     {touch}");
                }
            }
        }
        is_good &= stuck == 0 && goes_on == 0 && out == 0 && most(|found| found.person) <= TOUCHES;
    }
    if is_good { Ok(()) } else { Err(String::from("they hit somebody in a pile-up, or don't get out of it")) }
}
