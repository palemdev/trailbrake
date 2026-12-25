//! One opponent and one other car: whether it gets past, and whether it keeps out of trouble that others make.

use driver::{Course, Driver, Hands, Limits, Plan, Station};
use race::{Fate, Order};
use racecraft::{Contest, Seat, Start, Tyres};
use tb_types::{Aids, DT};

use crate::limits::{follow, side_by_side, Contact};
use crate::whole::{course_of, Ring};

const LENGTH: f64 = 3.96;

/// `races chase RACES`: a car whose own lap is 3% quicker starts right behind another one, and has three laps to get past.
pub fn chase(words: &[String]) -> Result<(), String> {
    let count = words.first().and_then(|word| word.parse::<u64>().ok()).ok_or("see src/main.rs")?;
    let ring = Ring::real()?;
    let results = side_by_side(count, |i| -> Result<_, String> {
        let slow = 0.60 + 0.30 * i as f64 / count as f64;
        // Behind an empty person, who leaves at once.
        let seats = vec![Seat::Person(ring.car()), Seat::Driver(slow), Seat::Driver(slow + 0.1)];
        let start = Start { seats, grid: vec![1, 2, 0], laps: 3, tyres: Tyres::Warm, seed: i };
        let contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
        let (mut past, mut is_ahead) = (None, false);
        let metres = |contest: &Contest, car: usize| contest.field().runners()[car].progress().metres();
        let found = follow(
            &ring,
            contest,
            |_| Order::NONE,
            |contest| {
                let lead = metres(contest, 2) - metres(contest, 1);
                match past {
                    None if lead > LENGTH => past = Some(metres(contest, 2)),
                    Some(at) if metres(contest, 2) > at + 300.0 => {
                        is_ahead = lead > LENGTH;
                        if is_ahead {
                            return true;
                        }
                        past = None;
                    }
                    _ => {}
                }
                matches!(contest.field().runners()[1].fate(), Fate::Finished(_))
            },
        )?;
        let hardest = found.contacts.iter().fold(0.0_f64, |most, contact| most.max(contact.speed));
        Ok((slow, past.filter(|_| is_ahead), hardest))
    });
    let (mut done, mut hardest) = (0, 0.0_f64);
    let mut places = Vec::new();
    for result in results {
        let (slow, past, speed) = result?;
        hardest = hardest.max(speed);
        done += past.is_some() as u32;
        match past {
            Some(at) => places.push(at as i32),
            None => println!("  a car with {:.3} didn't get past one with {slow:.3}", slow + 0.1),
        }
    }
    places.sort();
    let half = places.get(places.len() / 2).copied().unwrap_or(0);
    println!("{done} of {count} got past and stayed ahead, hitting at up to {hardest:.1} m/s; half of them by {half} m");
    if (done as f64) < 0.9 * count as f64 { Err(String::from("too few get past")) } else { Ok(()) }
}

/// What the other car does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// It brakes as hard as it can, 10 to 25 m ahead, at 54 m/s or less.
    Brakes,
    /// It stands on the line, in sight for 300 m.
    Stands,
    /// It comes the wrong way at 30 m/s, with 4 m free beside it.
    WrongWay,
    /// It weaves by 2 m to both sides every 4 s.
    Weaves,
}

/// Follows a line that is `offset` beside the centreline at each station, at no more than `speed` in m/s.
fn plan(course: &Course, limits: &Limits, grip: f64, speed: f64, offset: impl Fn(f64) -> f64) -> Plan {
    let offsets: Vec<f64> = course.stations.iter().map(|station| offset(station.distance)).collect();
    let mut plan = Plan::along(course, limits, &offsets, grip);
    for mark in &mut plan.marks {
        if mark.speed > speed {
            (mark.speed, mark.acceleration) = (speed, 0.0);
        }
    }
    plan
}

/// The same track the other way round.
fn backwards(course: &Course) -> Course {
    let count = course.stations.len();
    let mut stations = Vec::with_capacity(count);
    for i in 0..count {
        let Station { distance, position, forward, left, width_left, width_right } = course.stations[(count - i) % count];
        stations.push(Station {
            distance: (course.length - distance).rem_euclid(course.length),
            position,
            forward: -forward,
            left: -left,
            width_left: width_right,
            width_right: width_left,
        });
    }
    Course { length: course.length, stations }
}

/// The hardest hit in m/s of one trial, whether the trial came to what it is about, and how fast the car was that braked.
fn trial(ring: &Ring, kind: Kind, turn: u64) -> Result<(f64, bool, f64), String> {
    let car = ring.car();
    let limits = Limits::of(&car);
    let course = course_of(ring.circuit.track());
    let share = if kind == Kind::Brakes { 0.95 } else { 0.78 + 0.02 * turn as f64 };
    // Whoever turns round does so behind the opponent, and they meet on the other side of the track.
    let grid = if kind == Kind::WrongWay { vec![1, 0] } else { vec![0, 1] };
    let start = Start {
        seats: vec![Seat::Person(car.clone()), Seat::Driver(share)],
        grid,
        laps: 2,
        tyres: Tyres::Warm,
        seed: turn,
    };
    let contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let line = |at: f64| ring.circuit.offset(at);
    let side = if turn % 2 == 0 { 1.0 } else { -1.0 };
    let place = 800.0 + 330.0 * turn as f64;
    let own = match kind {
        Kind::WrongWay => plan(&backwards(&course), &limits, 0.7, 30.0, |_| side * 3.0),
        Kind::Weaves => {
            let turn = std::f64::consts::TAU / (38.0 * 4.0);
            plan(&course, &limits, 0.8, 38.0, |at| 2.0 * elementary::sin(at * turn))
        }
        _ => plan(&course, &limits, 0.92, 99.0, line),
    };
    let mut driver = Driver::new(&limits, &sim::info(&car), Hands::QUICK, DT);
    let mut has_begun = false;
    let mut is_met = false;
    let mut since = 0;
    let mut braked_at = 0.0;
    let state = std::cell::Cell::new(false);
    let found = follow(
        ring,
        contest,
        |contest| {
            let runners = contest.field().runners();
            let (person, other) = (&runners[0], &runners[1]);
            if person.fate() == Fate::Held || !person.is_on_road() {
                return Order::NONE;
            }
            let mut input = driver.drive(&own, person.snapshot());
            input.aids = Aids::ALL;
            let speed = person.snapshot().body.velocity.length();
            let (Some(at), Some(its)) = (person.place(), other.place()) else { return Order::NONE };
            let gap = (at.distance - its.distance).rem_euclid(course.length);
            let brake = |input| tb_types::ControlInput { throttle: 0.0, brake: 1.0, ..input };
            match kind {
                Kind::Brakes => {
                    // It keeps the other one close behind, and waits for one that got past.
                    if speed > 20.0 && gap < 0.5 * course.length {
                        input.throttle *= math::clamp((40.0 - gap) / 10.0, 0.3, 1.0);
                    }
                    let speeds = [54.0, 52.0, 50.0, 47.0, 45.0, 40.0, 35.0, 30.0];
                    // If the two never are as close at that speed, a lower one will do: 5% for each km.
                    let driven = person.progress().metres() - 900.0;
                    let wanted = speeds[turn as usize % 8] * (1.0 - 0.00005 * driven);
                    if !has_begun && driven > 0.0 && speed >= wanted && gap > 10.0 && gap < 25.0 {
                        (has_begun, braked_at) = (true, speed);
                    }
                    if has_begun {
                        input = brake(input);
                    }
                }
                Kind::Stands => {
                    has_begun |= person.progress().metres() > place;
                    if has_begun {
                        input = brake(input);
                    }
                }
                Kind::WrongWay => has_begun = gap.min(course.length - gap) < 30.0 && speed > 20.0,
                Kind::Weaves => has_begun |= gap < 30.0,
            }
            is_met |= has_begun;
            since += is_met as u64;
            state.set(is_met && since > if kind == Kind::Weaves { 60_000 } else { 15_000 });
            Order { input, ..Order::NONE }
        },
        |contest| state.get() || contest.field().time() > 300_000,
    )?;
    // Some of these cars look at nobody, so what they run into from behind is their own fault.
    let is_its_own = |contact: &&Contact| contact.behind == 0 && kind != Kind::WrongWay;
    let hits = found.contacts.iter().filter(|contact| !is_its_own(contact));
    Ok((hits.fold(0.0_f64, |most, contact| most.max(contact.speed)), state.get(), braked_at))
}

/// `races rude`: nobody may be hit, only the one that weaves at up to 2 m/s.
pub fn rude() -> Result<(), String> {
    let ring = Ring::real()?;
    let kinds = [Kind::Brakes, Kind::Stands, Kind::WrongWay, Kind::Weaves];
    let results = side_by_side(32, |i| trial(&ring, kinds[i as usize / 8], i % 8));
    let mut is_good = true;
    for (kind, results) in kinds.iter().zip(results.chunks(8)) {
        let mut row = String::new();
        let most = if *kind == Kind::Weaves { 2.0 } else { 0.0 };
        let mut met = 0;
        let mut speeds = Vec::new();
        for result in results {
            let (speed, is_met, braked_at) = result.clone()?;
            if is_met && *kind == Kind::Brakes {
                speeds.push(braked_at as i32);
            }
            is_good &= speed <= most;
            met += is_met as u32;
            row.push_str(&if is_met { format!(" {speed:.1}") } else { format!(" ({speed:.1})") });
        }
        is_good &= met > 5;
        println!("{kind:?}: hit at{row} m/s");
        if !speeds.is_empty() {
            println!("  they braked at {speeds:?} m/s");
        }
    }
    if is_good { Ok(()) } else { Err(String::from("a hit that could be avoided, or too few of these came about")) }
}
