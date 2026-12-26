//! Whether the opponents race well: many races of twelve cars, and what docs/M4-OPPONENTS.md allows in them.

use std::sync::atomic::{AtomicU64, Ordering};

use driver::{Course, Driver, Hands, Limits, Plan, Style};
use race::{Dice, Fate, Order, Phase};
use racecraft::{field_of, Contest, Seat, Start, Tyres};
use tb_types::{Aids, SurfaceKind, DT};

use crate::whole::{course_of, Ring};

const CARS: usize = 12;
/// A car's length in m.
const LENGTH: f64 = 3.96;
/// The end of the first bend in m from the line.
const FIRST_BEND: f64 = 550.0;
/// Two blows of the same cars within so many ticks are one contact.
const ONE_CONTACT: u64 = 1_000;
/// With fewer races, too few pairs come into a bend side by side to judge how many hit each other.
const ENOUGH_RACES: u64 = 50;

/// Two cars that hit each other.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub behind: usize,
    pub ahead: usize,
    /// Of the one behind, in m since the line at the start.
    pub at: f64,
    /// The hardest blow of it in m/s.
    pub speed: f64,
    /// Whether one drove into the other's tail, and not into its side.
    pub is_from_behind: bool,
    /// Whether they were beside each other in the seconds before.
    pub was_beside: bool,
    last: u64,
}

/// What a race was like.
#[derive(Clone, Debug, Default)]
pub struct Findings {
    pub contacts: Vec<Contact>,
    pub passes: u32,
    /// Pairs that came into a bend side by side, and those that then hit each other faster than 1 m/s.
    pub abreast: u32,
    pub abreast_hit: u32,
    /// Whoever went to another way and back to the one before within 3 s.
    pub back_and_forth: u32,
    /// The longest time in s that an opponent had no wheel on the road.
    pub worst_off: f64,
    pub returns: u64,
    pub out: u32,
    pub faults: u32,
    /// Of the race in s.
    pub time: f64,
    pub mean_tick: f64,
}

/// The stranger's place among the cars. It is a person as far as the others know.
pub const STRANGER: usize = 0;

/// Drives a calculated line, which isn't the opponents' one, brakes earlier than they do and for those ahead of it, and
/// tells nobody what it is up to.
struct Stranger {
    course: Course,
    limits: Limits,
    plan: Plan,
    /// From its column on the grid to the line, bit by bit.
    first: Option<Plan>,
    driver: Driver,
}

/// Of the grip that it uses.
const GRIP: f64 = 0.84;
/// The way in m that it takes from its column to the line.
const JOINS: f64 = 200.0;

impl Stranger {
    fn new(ring: &Ring) -> Stranger {
        let car = ring.car();
        let limits = Limits::of(&car);
        let course = course_of(ring.circuit.track());
        let plan = Plan::new(&course, &limits, &Style { grip: GRIP, margin: 1.9, ..Style::FAST });
        let driver = Driver::new(&limits, &sim::info(&car), Hands::QUICK, DT);
        Stranger { course, limits, plan, first: None, driver }
    }

    /// From an offset at `metres`, which is below 0 before the line.
    fn first_plan(&self, metres: f64, offset: f64) -> Plan {
        let count = self.course.stations.len();
        let mut offsets = Vec::with_capacity(count);
        for (i, mark) in self.plan.marks.iter().enumerate() {
            let before = if i > count / 2 { count as f64 } else { 0.0 };
            let at = (i as f64 - before) * self.course.length / count as f64;
            offsets.push(math::blend(offset, mark.offset, math::clamp((at - metres - 20.0) / JOINS, 0.0, 1.0)));
        }
        Plan::along(&self.course, &self.limits, &offsets, GRIP)
    }

    fn order(&mut self, contest: &Contest) -> Order {
        let runner = &contest.field().runners()[STRANGER];
        let (true, Some(place), false) = (runner.is_on_road(), runner.place(), runner.fate() == Fate::Held) else {
            return Order::NONE;
        };
        let metres = runner.progress().metres();
        if self.first.is_none() {
            self.first = Some(self.first_plan(metres, place.offset));
        }
        let plan = match &self.first {
            Some(first) if metres < 2.0 * JOINS => first,
            _ => &self.plan,
        };
        let mut input = self.driver.drive(plan, runner.snapshot());
        let speed = runner.snapshot().body.velocity.length();
        for other in contest.field().runners().iter().filter(|other| other.is_on_road()) {
            let Some(its) = other.place() else { continue };
            let gap = (its.distance - place.distance).rem_euclid(self.course.length);
            if gap < 0.5 * LENGTH || gap > 90.0 || (its.offset - place.offset).abs() > 2.1 {
                continue;
            }
            let room = gap - LENGTH - 1.5 - 0.35 * speed;
            let its_speed = other.snapshot().body.velocity.length();
            let most = if room > 0.0 {
                (its_speed * its_speed + 9.0 * room).sqrt()
            } else {
                (its_speed + 1.5 * room).max(0.0)
            };
            if speed > most {
                input.throttle = 0.0;
                input.brake = input.brake.max((0.7 * (speed - most)).min(1.0));
            }
        }
        input.aids = Aids::ALL;
        Order { input, ..Order::NONE }
    }
}

/// A race of opponents with a stranger among them, from a grid that the seed mixes.
pub fn race(ring: &Ring, laps: u32, seed: u64) -> Result<Findings, String> {
    let mut seats = vec![Seat::Person(ring.car())];
    let strength = 40.0 + (seed * 13 % 50) as f64;
    seats.extend(field_of(strength, CARS - 1, seed).iter().map(|share| Seat::Driver(*share)));
    let mut grid: Vec<usize> = (0..seats.len()).collect();
    Dice::new(seed.wrapping_mul(77)).shuffle(&mut grid);
    let start = Start { seats, grid, laps, tyres: Tyres::Warm, seed };
    let contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let mut stranger = Stranger::new(ring);
    follow(ring, contest, |contest| stranger.order(contest), |_| false)
}

/// Drives until the race is over or `is_done`, and sees what happens.
pub fn follow(
    ring: &Ring,
    mut contest: Contest,
    mut person: impl FnMut(&Contest) -> Order,
    mut is_done: impl FnMut(&Contest) -> bool,
) -> Result<Findings, String> {
    let count = contest.field().runners().len();
    let bends = bends(ring);
    let length = ring.circuit.track().info().length;
    let mut found = Findings::default();
    let mut order: Vec<usize> = contest.field().order().to_vec();
    let mut off = vec![0.0; count];
    // When any two were last beside each other.
    let mut beside = vec![0_u64; count * count];
    // The last three ways of each car, with the ticks in which it took them.
    let mut ways: Vec<[(usize, u64); 2]> = vec![[(usize::MAX, 0); 2]; count];
    let mut last: Vec<f64> = vec![-1.0; count];
    // Pairs that are in a bend side by side, and until where.
    let mut abreast: Vec<(usize, usize, f64, bool)> = Vec::new();
    let began = std::time::Instant::now();
    while !matches!(contest.field().phase(), Phase::Over | Phase::Ended) && !is_done(&contest) {
        let given = person(&contest);
        contest.step(&[given]);
        let field = contest.field();
        let (tick, runners) = (field.tick(), field.runners());
        let metres = |car: usize| runners[car].progress().metres();
        for touch in field.together().touches() {
            let [a, b] = touch.cars;
            let is_a_behind = (place_of(&contest, b) - place_of(&contest, a)).rem_euclid(length) < 0.5 * length;
            let (behind, ahead) = if is_a_behind { (a, b) } else { (b, a) };
            let is_from_behind = (place_of(&contest, a) - place_of(&contest, b)).abs() > 0.7 * LENGTH;
            let was_beside = tick - beside[a * count + b] < 2_000;
            for pair in &mut abreast {
                pair.3 |= touch.speed > 1.0 && ((pair.0, pair.1) == (a, b) || (pair.0, pair.1) == (b, a));
            }
            let same = |contact: &&mut Contact| {
                tick - contact.last < ONE_CONTACT
                    && ((contact.behind, contact.ahead) == (a, b) || (contact.behind, contact.ahead) == (b, a))
            };
            match found.contacts.iter_mut().rev().find(same) {
                Some(contact) => (contact.last, contact.speed) = (tick, contact.speed.max(touch.speed)),
                None => {
                    let (at, speed) = (metres(behind), touch.speed);
                    found.contacts.push(Contact { behind, ahead, at, speed, is_from_behind, was_beside, last: tick });
                }
            }
        }
        for (car, runner) in runners.iter().enumerate() {
            found.faults += field.together().results()[car].is_err() as u32;
            if !runner.is_on_road() || !matches!(runner.fate(), Fate::Racing) {
                continue;
            }
            let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
            let is_off = !runner.snapshot().wheels.iter().any(|wheel| is_on(wheel.surface));
            off[car] += if is_off && car != STRANGER { DT } else { 0.0 };
            let Some(target) = contest.target(car) else { continue };
            if target != ways[car][0].0 {
                found.back_and_forth += (target == ways[car][1].0 && tick - ways[car][0].1 < 3_000) as u32;
                ways[car] = [(target, tick), ways[car][0]];
            }
        }
        if tick % 20 == 0 {
            for a in 0..count {
                for b in a + 1..count {
                    if (metres(a) - metres(b)).abs() < 0.8 * LENGTH {
                        beside[a * count + b] = tick;
                    }
                }
            }
            abreast.retain(|&(a, b, until, has_hit)| {
                let is_through = place_of(&contest, a) > until && place_of(&contest, b) > until;
                if is_through {
                    found.abreast += 1;
                    found.abreast_hit += has_hit as u32;
                }
                !is_through && runners[a].is_on_road() && runners[b].is_on_road()
            });
            for a in 0..count {
                let now = place_of(&contest, a);
                for &(from, to) in &bends {
                    if last[a] < from && now >= from && now < from + 20.0 && last[a] >= 0.0 {
                        for b in 0..count {
                            let gap = (place_of(&contest, b) - now).abs();
                            let is_them = |pair: &(usize, usize, f64, bool)| {
                                (pair.0, pair.1) == (b, a) || (pair.0, pair.1) == (a, b)
                            };
                            if a != b && gap < LENGTH && runners[b].is_on_road() && !abreast.iter().any(is_them) {
                                abreast.push((a, b, to, false));
                            }
                        }
                    }
                }
                last[a] = now;
            }
        }
        if tick % 100 == 0 {
            for i in 1..order.len() {
                let (front, back) = (order[i - 1], order[i]);
                if metres(back) > metres(front) + LENGTH {
                    order.swap(i - 1, i);
                    found.passes += (metres(front) > FIRST_BEND) as u32;
                }
            }
        }
        if tick > 3_000_000 {
            return Err(String::from("the race doesn't end"));
        }
    }
    let field = contest.field();
    found.mean_tick = began.elapsed().as_secs_f64() / field.tick() as f64;
    found.time = field.time() as f64 * DT;
    found.worst_off = off.iter().fold(0.0, |most, time| most.max(*time));
    found.returns = field.runners().iter().map(|runner| runner.snapshot().epoch).sum();
    found.out = field.runners().iter().filter(|runner| runner.fate() == Fate::Out).count() as u32;
    Ok(found)
}

fn place_of(contest: &Contest, car: usize) -> f64 {
    contest.field().runners()[car].place().map_or(-1.0, |place| place.distance)
}

/// From where to where in m each bend goes that is tighter than 150 m and 40 m long.
fn bends(ring: &Ring) -> Vec<(f64, f64)> {
    let track = ring.circuit.track();
    let mut bends = Vec::new();
    let mut from = None;
    for i in 0..(track.info().length / 4.0) as usize {
        let at = i as f64 * 4.0;
        let (a, b) = (track.centre(at).forward, track.centre(at + 8.0).forward);
        let is_bend = (a.x * b.y - a.y * b.x).abs() > 8.0 / 150.0;
        match from {
            None if is_bend => from = Some(at),
            Some(began) if !is_bend => {
                if at - began > 40.0 {
                    bends.push((began, at));
                }
                from = None;
            }
            _ => {}
        }
    }
    bends
}

/// Does all of these, as many at a time as there are cores, and gives the results in order.
pub fn side_by_side<T: Send>(count: u64, job: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().saturating_sub(2).max(1));
    let mut results: Vec<(u64, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut own = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            return own;
                        }
                        own.push((i, job(i)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    results.sort_by_key(|result| result.0);
    results.into_iter().map(|result| result.1).collect()
}

/// What a number may be at most.
struct Limit {
    what: &'static str,
    found: f64,
    most: f64,
}

/// `races limits RACES LAPS SEED [trace]`
pub fn limits(words: &[String]) -> Result<(), String> {
    let number = |i: usize| words.get(i).and_then(|word| word.parse::<u64>().ok()).ok_or("see src/main.rs");
    let (count, laps, seed) = (number(0)?, number(1)? as u32, number(2)?);
    let traces = words.iter().any(|word| word == "trace");
    let ring = Ring::real()?;
    let mut all = Findings::default();
    let is_run_into = |contact: &&Contact| {
        contact.ahead == STRANGER && contact.is_from_behind && !contact.was_beside && contact.speed > 0.5
    };
    for (i, found) in side_by_side(count, |i| race(&ring, laps, seed + i)).into_iter().enumerate() {
        let found = found?;
        if traces {
            if found.worst_off > 0.5 {
                println!("  race {}: an opponent was off the road for {:.1} s", seed + i as u64, found.worst_off);
            }
            for contact in found.contacts.iter().filter(|contact| contact.speed > 2.0 || is_run_into(contact)) {
                println!("  race {}: {contact:.1?}", seed + i as u64);
            }
        }
        all.passes += found.passes;
        all.abreast += found.abreast;
        all.abreast_hit += found.abreast_hit;
        all.back_and_forth += found.back_and_forth;
        all.worst_off = all.worst_off.max(found.worst_off);
        all.returns += found.returns;
        all.out += found.out;
        all.faults += found.faults;
        all.time += found.time;
        all.mean_tick += found.mean_tick / count as f64;
        all.contacts.extend(found.contacts);
    }
    // The stranger looks to nobody beside it, so the hits that it makes from behind are its own.
    let hard: Vec<&Contact> =
        all.contacts.iter().filter(|contact| contact.speed > 2.0 && contact.behind != STRANGER).collect();
    let late: Vec<&&Contact> = hard.iter().filter(|contact| contact.at >= FIRST_BEND).collect();
    let fastest = |contacts: &mut dyn Iterator<Item = &Contact>| {
        contacts.fold(0.0_f64, |most, contact| most.max(contact.speed))
    };
    let races = count as f64;
    let minutes = all.time / 60.0 * (CARS - 1) as f64;
    println!(
        "{count} races of {laps} laps from seed {seed}, with {:.1} passes each, {} cars put back and {:.0} us a tick",
        all.passes as f64 / races,
        all.returns,
        all.mean_tick * 1e6
    );
    println!(
        "  {} of the {} contacts above 2 m/s were with the stranger, and the others were at up to {:.1} m/s",
        hard.iter().filter(|contact| contact.ahead == STRANGER).count(),
        hard.len(),
        fastest(&mut hard.iter().copied().filter(|contact| contact.ahead != STRANGER))
    );
    let own = || all.contacts.iter().filter(|contact| contact.speed > 2.0 && contact.behind == STRANGER);
    println!("  and the stranger drove into others {} times, at up to {:.1} m/s", own().count(), fastest(&mut own()));
    println!("  {} pairs came into a bend side by side, and {} of them hit each other", all.abreast, all.abreast_hit);
    let pairs = Limit {
        what: "of the pairs side by side hit each other faster than 1 m/s",
        found: all.abreast_hit as f64 / all.abreast.max(1) as f64,
        most: 0.04,
    };
    let mut limits = vec![
        Limit {
            what: "contacts a race up to the end of the first bend",
            found: (hard.len() - late.len()) as f64 / races,
            most: 2.0,
        },
        Limit { what: "contacts a race after it", found: late.len() as f64 / races, most: 1.0 },
        Limit {
            what: "m/s, the hardest one after it",
            found: fastest(&mut late.iter().map(|contact| **contact)),
            most: 5.0,
        },
        Limit {
            what: "times the stranger was hit from behind",
            found: all.contacts.iter().filter(is_run_into).count() as f64,
            most: 0.0,
        },
        Limit {
            what: "changes of mind there and back, a minute and car",
            found: all.back_and_forth as f64 / minutes,
            most: 4.0,
        },
        Limit { what: "s off the road, of any opponent", found: all.worst_off, most: 1.0 },
        Limit { what: "of the cars out", found: all.out as f64 / races / CARS as f64, most: 0.01 },
        Limit { what: "faults", found: all.faults as f64, most: 0.0 },
    ];
    if count >= ENOUGH_RACES {
        limits.push(pairs);
    } else {
        println!("  --     {:.2} {}, which only {ENOUGH_RACES} races or more judge", pairs.found, pairs.what);
    }
    let mut broken = 0;
    for Limit { what, found, most } in &limits {
        let is_kept = found <= most;
        broken += !is_kept as u32;
        println!("  {} {found:.2} {what}, and {most} are allowed", if is_kept { "ok    " } else { "BROKEN" });
    }
    if broken > 0 { Err(format!("{broken} limits are broken")) } else { Ok(()) }
}

/// `races ticks`: how long the ticks of one race take, with nothing beside it. The race runs three times. It is the same
/// each time, so what is slow in only one of them is the computer's other work, and the second line leaves that out.
pub fn ticks() -> Result<(), String> {
    let ring = Ring::real()?;
    let (mut all, mut fastest) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        let times = race_times(&ring)?;
        if fastest.is_empty() {
            fastest = times.clone();
        }
        if fastest.len() != times.len() {
            return Err(String::from("the race wasn't the same each time"));
        }
        for (least, time) in fastest.iter_mut().zip(&times) {
            *least = time.min(*least);
        }
        all.extend(times);
    }
    for (name, mut times) in [("as measured", all), ("the fastest of three", fastest)] {
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        times.sort_by(f64::total_cmp);
        let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        println!(
            "a tick of {CARS} cars, {name}: {mean:.0} us on average, {:.0} in 99%, {:.0} in 99.9% and {:.0} at most",
            at(0.99),
            at(0.999),
            at(1.0)
        );
    }
    Ok(())
}

/// How long each tick of a race of two laps takes, in us.
fn race_times(ring: &Ring) -> Result<Vec<f64>, String> {
    let mut seats = vec![Seat::Person(ring.car())];
    seats.extend(field_of(60.0, CARS - 1, 1).iter().map(|share| Seat::Driver(*share)));
    let start = Start { grid: (0..seats.len()).collect(), seats, laps: 2, tyres: Tyres::Warm, seed: 1 };
    let mut contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let mut stranger = Stranger::new(ring);
    let mut times = Vec::with_capacity(300_000);
    while !matches!(contest.field().phase(), Phase::Over | Phase::Ended) {
        let order = stranger.order(&contest);
        let began = std::time::Instant::now();
        contest.step(&[order]);
        times.push(began.elapsed().as_secs_f64() * 1e6);
    }
    Ok(times)
}
