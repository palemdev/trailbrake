//! Whether the opponents race well: many races of twelve cars, and what docs/M4-OPPONENTS.md allows in them.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use driver::{Course, Driver, Hands, Limits, Plan, Style};
use race::{Dice, Fate, Order, Phase};
use racecraft::{field_of, Contest, Seat, Start, Tyres};
use math::vec3;
use tb_types::{Aids, Body, Road, Segment, SurfaceKind, DT};

use crate::whole::{Choice, course_of, Ring};

pub const CARS: usize = 12;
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
    pub last: u64,
}

/// An opponent with no wheel on the road, or at a wall.
#[derive(Clone, Copy, Debug)]
pub struct Trip {
    pub car: usize,
    /// Where on the lap it began in m, and how fast the car went there in m/s, before any blow.
    pub at: f64,
    pub speed: f64,
    /// How long it had no wheel on the road, in s.
    pub time: f64,
    /// How fast it hit a wall at most in m/s, straight towards it.
    pub wall: f64,
    last: u64,
}

/// What a race was like.
#[derive(Clone, Debug, Default)]
pub struct Findings {
    pub contacts: Vec<Contact>,
    pub trips: Vec<Trip>,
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

/// Drives a calculated line, which isn't the opponents' one, brakes earlier than they do and for those ahead of it unless
/// it is see-through, and tells nobody what it is up to.
#[derive(Clone)]
pub struct Stranger {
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
    pub fn new(ring: &Ring) -> Stranger {
        let car = ring.car();
        let limits = Limits::of(&car);
        let course = course_of(ring.circuit.track());
        let plan = Plan::new(&course, &limits, &Style { grip: GRIP, margin: 1.03, ..Style::FAST });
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

    pub fn order(&mut self, contest: &Contest) -> Order {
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
        let is_solid = !contest.field().is_see_through(STRANGER);
        for other in contest.field().runners().iter().filter(|other| is_solid && other.is_on_road()) {
            let Some(its) = other.place() else { continue };
            let gap = (its.distance - place.distance).rem_euclid(self.course.length);
            if gap < 0.5 * self.limits.length || gap > 90.0 || (its.offset - place.offset).abs() > self.limits.width + 0.36 {
                continue;
            }
            let room = gap - self.limits.length - 1.5 - 0.35 * speed;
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
    let contest = ring.contest(&start)?;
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
    let car_length = ring.car_length();
    let mut found = Findings::default();
    let mut order: Vec<usize> = contest.field().order().to_vec();
    let mut off = vec![0.0; count];
    let shape = ring.car().body;
    let mut near = vec![[Segment::UNKNOWN; 4]; count];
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
            let is_from_behind = (place_of(&contest, a) - place_of(&contest, b)).abs() > 0.7 * car_length;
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
            let wall = if car == STRANGER { 0.0 } else { hits_wall(ring, &shape, &runner.snapshot().body, &mut near[car]) };
            if car != STRANGER && (is_off || wall > 0.0) {
                let same = |trip: &&mut Trip| trip.car == car && tick - trip.last < ONE_CONTACT;
                if found.trips.iter_mut().rev().find(same).is_none() {
                    let (at, speed) = (place_of(&contest, car), runner.snapshot().body.velocity.length());
                    found.trips.push(Trip { car, at, speed, time: 0.0, wall: 0.0, last: tick });
                }
                if let Some(trip) = found.trips.iter_mut().rev().find(same) {
                    trip.time += if is_off { DT } else { 0.0 };
                    trip.wall = trip.wall.max(wall);
                    trip.last = tick;
                }
            }
            let Some(target) = contest.target(car) else { continue };
            if target != ways[car][0].0 {
                found.back_and_forth += (target == ways[car][1].0 && tick - ways[car][0].1 < 3_000) as u32;
                ways[car] = [(target, tick), ways[car][0]];
            }
        }
        if tick % 20 == 0 {
            for a in 0..count {
                for b in a + 1..count {
                    if (metres(a) - metres(b)).abs() < 0.8 * car_length {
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
                            if a != b && gap < car_length && runners[b].is_on_road() && !abreast.iter().any(is_them) {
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
                if metres(back) > metres(front) + car_length {
                    order.swap(i - 1, i);
                    found.passes += (metres(front) > ring.marks.first_bend) as u32;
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

/// A car that leans over touches a wall with its lower or upper edge, up to so many m before the corners at half height do.
const LEANS: f64 = 0.05;

/// How fast in m/s a corner of the car goes straight towards a wall that it reaches in the next tick, or 0. A car that only
/// slides along one counts as 0 too.
fn hits_wall(ring: &Ring, shape: &sim::BodyParams, body: &Body, near: &mut [Segment; 4]) -> f64 {
    let mut hardest = 0.0_f64;
    for (i, near) in near.iter_mut().enumerate() {
        let x = if i < 2 { shape.nose } else { shape.tail };
        let y = if i % 2 == 0 { 0.5 * shape.width } else { -0.5 * shape.width };
        let arm = body.orientation.rotate(vec3(x, y, 0.0));
        let Some(barrier) = ring.circuit.track().barrier(body.position + arm, near) else { continue };
        let speed = -(body.velocity + body.angular_velocity.cross(arm)).dot(barrier.normal);
        if speed > 0.5 && barrier.depth + speed * DT > -LEANS {
            hardest = hardest.max(speed);
        }
    }
    hardest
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

static THREADS: AtomicU32 = AtomicU32::new(0);

/// Sets how many worker threads `side_by_side` uses. Zero restores the default (cores minus two).
pub fn set_threads(count: u32) {
    THREADS.store(count, Ordering::Relaxed);
}

fn worker_count() -> usize {
    let chosen = THREADS.load(Ordering::Relaxed) as usize;
    if chosen > 0 {
        chosen
    } else {
        std::thread::available_parallelism().map_or(4, |count| count.get().saturating_sub(2).max(1))
    }
}

/// Does all of these, as many at a time as there are cores, and gives the results in order.
pub fn side_by_side<T: Send>(count: u64, job: impl Fn(u64) -> T + Sync) -> Vec<T> {
    side_by_side_until(count, job, |_| false).into_iter().map(|(_, value)| value).collect()
}

/// Like `side_by_side`, but stops pulling new jobs as soon as `stop_on` returns true for any finished job.
pub fn side_by_side_until<T: Send>(
    count: u64,
    job: impl Fn(u64) -> T + Sync,
    stop_on: impl Fn(&T) -> bool + Sync,
) -> Vec<(u64, T)> {
    side_by_side_with(worker_count(), count, job, stop_on)
}

fn side_by_side_with<T: Send>(
    workers_wanted: usize,
    count: u64,
    job: impl Fn(u64) -> T + Sync,
    stop_on: impl Fn(&T) -> bool + Sync,
) -> Vec<(u64, T)> {
    let next = AtomicU64::new(0);
    let stopped = AtomicBool::new(false);
    let threads = workers_wanted.max(1).min(count.max(1) as usize);
    let mut results: Vec<(u64, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut own = Vec::new();
                    loop {
                        if stopped.load(Ordering::Relaxed) {
                            return own;
                        }
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            return own;
                        }
                        let value = job(i);
                        if stop_on(&value) {
                            stopped.store(true, Ordering::Relaxed);
                        }
                        own.push((i, value));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
    });
    results.sort_by_key(|result| result.0);
    results
}

impl Findings {
    /// Of one more race, or of several.
    fn add(&mut self, found: Findings) {
        self.passes += found.passes;
        self.abreast += found.abreast;
        self.abreast_hit += found.abreast_hit;
        self.back_and_forth += found.back_and_forth;
        self.worst_off = self.worst_off.max(found.worst_off);
        self.returns += found.returns;
        self.out += found.out;
        self.faults += found.faults;
        self.time += found.time;
        self.mean_tick += found.mean_tick;
        self.contacts.extend(found.contacts);
        self.trips.extend(found.trips);
    }
}

/// What a number may be at most.
#[derive(Clone)]
struct Limit {
    what: &'static str,
    found: f64,
    most: f64,
    /// The greatest of all races, which grows with their number. All others are for each race or minute, or may not happen
    /// at all.
    is_greatest: bool,
}

/// A group's greatest may be so many times what is allowed, if those of the other groups are within it.
const MOST_ALONE: f64 = 2.0;
const MOST_HARD: f64 = 5.0;
/// Of hits with the stranger, by the owner's word of 2026-12-30: the opponents don't give way to a person any more. How hard
/// one may be in m/s, in any race, and how many a race may come from behind.
const STRANGER_HARD: f64 = 10.0;
const STRANGER_RAMMED: f64 = 6.0;
const MOST_OFF: f64 = 1.0;

/// Whether an opponent drove into the stranger's tail.
pub fn is_run_into(contact: &Contact) -> bool {
    contact.ahead == STRANGER && contact.is_from_behind && !contact.was_beside && contact.speed > 0.5
}

/// Whether a single race guarantees that the sweep breaks a limit, whatever the other races do.
fn single_race_breaks(found: &Findings, first_bend: f64, groups: usize) -> Option<&'static str> {
    if found.faults > 0 {
        return Some("faults");
    }
    let scale = if groups > 1 { MOST_ALONE } else { 1.0 };
    if found.worst_off > scale * MOST_OFF {
        return Some("s off the road, of any opponent");
    }
    let (theirs, own) = hardest(&hard(found), first_bend);
    if own > scale * MOST_HARD {
        return Some("m/s, the hardest one between opponents after the first bend");
    }
    if theirs > STRANGER_HARD {
        return Some("m/s, the hardest one with the stranger after the first bend");
    }
    None
}

/// `races limits RACES LAPS SEED... [trace] [--fail-fast]`: so many races from each seed.
pub fn limits(car: &Choice, words: &[String]) -> Result<(), String> {
    let mut traces = false;
    let mut fail_fast = false;
    let mut end = words.len();
    while end > 0 {
        match words[end - 1].as_str() {
            "trace" if !traces => {
                traces = true;
                end -= 1;
            }
            "--fail-fast" if !fail_fast => {
                fail_fast = true;
                end -= 1;
            }
            _ => break,
        }
    }
    let words = &words[..end];
    let numbers: Result<Vec<u64>, String> =
        words.iter().map(|word| word.parse().map_err(|_| String::from("see src/main.rs"))).collect();
    let numbers = numbers?;
    let [count, laps, seeds @ ..] = &numbers[..] else { return Err(String::from("see src/main.rs")) };
    if *count == 0 || seeds.is_empty() {
        return Err(String::from("see src/main.rs"));
    }
    let ring = Ring::real(car)?;
    let mut whole = Findings::default();
    let mut groups = Vec::new();
    for &seed in seeds {
        let mut group = Findings::default();
        if fail_fast {
            let first_bend = ring.marks.first_bend;
            let group_count = seeds.len();
            let ran = side_by_side_until(
                *count,
                |i| race(&ring, *laps as u32, seed + i),
                |result| match result {
                    Err(_) => true,
                    Ok(found) => single_race_breaks(found, first_bend, group_count).is_some(),
                },
            );
            let ran_len = ran.len();
            let mut broke: Option<(u64, &'static str)> = None;
            for (i, found) in ran {
                let found = found?;
                if traces {
                    trace(&found, seed + i);
                }
                if broke.is_none() {
                    if let Some(reason) = single_race_breaks(&found, first_bend, group_count) {
                        broke = Some((seed + i, reason));
                    }
                }
                group.add(found);
            }
            if let Some((race_seed, reason)) = broke {
                println!(
                    "  FAIL-FAST: race {race_seed} broke {reason} (stopped after {ran_len} of {count} races from seed {seed})"
                );
                return Err(format!("fail-fast: race {race_seed} broke {reason}"));
            }
        } else {
            for (i, found) in side_by_side(*count, |i| race(&ring, *laps as u32, seed + i)).into_iter().enumerate() {
                let found = found?;
                if traces {
                    trace(&found, seed + i as u64);
                }
                group.add(found);
            }
        }
        println!("{count} races of {laps} laps from seed {seed}, {}", told(&group, *count));
        groups.push(judged(&group, *count, ring.marks.first_bend));
        whole.add(group);
        if fail_fast && seeds.len() > 1 && groups.len() < seeds.len() {
            let most_allowed_broken = (seeds.len() - 1) / 2;
            for at in 0..groups[0].len() {
                if !groups[0][at].is_greatest {
                    continue;
                }
                let broken_groups = groups.iter().filter(|g| g[at].found > g[at].most).count();
                if broken_groups > most_allowed_broken {
                    let what = groups[0][at].what;
                    println!(
                        "  FAIL-FAST: {broken_groups} of {} seed groups already broke {what} (stopped after {} of {} groups)",
                        seeds.len(),
                        groups.len(),
                        seeds.len()
                    );
                    return Err(format!("fail-fast: {broken_groups} groups broke {what}"));
                }
            }
        }
    }
    let mut limits = groups[0].clone();
    if groups.len() > 1 {
        let races = count * groups.len() as u64;
        println!("all {races} races together, {}", told(&whole, races));
        println!("  Of a greatest number, the middle one of the groups counts, and none may be over {MOST_ALONE} times the limit.");
        limits = judged(&whole, races, ring.marks.first_bend);
        for (at, limit) in limits.iter_mut().enumerate().filter(|(_, limit)| limit.is_greatest) {
            let each: Vec<f64> = groups.iter().map(|group| group[at].found).collect();
            println!("  --     {each:.2?} {}", limit.what);
            limit.found = middle(&each, limit.most);
        }
    }
    let mut broken = 0;
    for Limit { what, found, most, .. } in &limits {
        let is_kept = found <= most;
        broken += !is_kept as u32;
        println!("  {} {found:.2} {what}, and {most} are allowed", if is_kept { "ok    " } else { "BROKEN" });
    }
    if broken > 0 { Err(format!("{broken} limits are broken")) } else { Ok(()) }
}

/// What counts of the greatest numbers of several groups: the middle one, or the greatest if that is far too much.
fn middle(each: &[f64], most: f64) -> f64 {
    let mut each = each.to_vec();
    each.sort_by(f64::total_cmp);
    let greatest = each[each.len() - 1];
    if greatest > MOST_ALONE * most { greatest } else { each[each.len() / 2] }
}

fn trace(found: &Findings, seed: u64) {
    // The limit is for all trips of one car together.
    if found.worst_off > 0.5 {
        println!("  race {seed}: an opponent was off the road for {:.1} s in all", found.worst_off);
    }
    for trip in found.trips.iter().filter(|trip| found.worst_off > 0.5 || trip.time > 0.3 || trip.wall > 0.0) {
        println!("  race {seed}: {trip:.1?}");
    }
    for contact in found.contacts.iter().filter(|contact| contact.speed > 2.0 || is_run_into(contact)) {
        println!("  race {seed}: {contact:.1?}");
    }
}

/// The stranger looks to nobody beside it, so the hits that it makes from behind are its own.
fn hard(all: &Findings) -> Vec<&Contact> {
    all.contacts.iter().filter(|contact| contact.speed > 2.0 && contact.behind != STRANGER).collect()
}

fn fastest<'a>(contacts: impl Iterator<Item = &'a Contact>) -> f64 {
    contacts.fold(0.0_f64, |most, contact| most.max(contact.speed))
}

/// The hardest one after the first bend with the stranger, and between opponents.
fn hardest(hard: &[&Contact], first_bend: f64) -> (f64, f64) {
    let of = |is_theirs: bool| {
        let is_it = move |contact: &&Contact| contact.at >= first_bend && (contact.ahead == STRANGER) == is_theirs;
        fastest(hard.iter().copied().filter(is_it))
    };
    (of(true), of(false))
}

/// What so many races were like, besides the limits.
fn told(all: &Findings, count: u64) -> String {
    let races = count as f64;
    let hard = hard(all);
    let own = || all.contacts.iter().filter(|contact| contact.speed > 2.0 && contact.behind == STRANGER);
    let mut text = format!(
        "with {:.1} passes each, {} cars put back and {:.0} us a tick\n",
        all.passes as f64 / races,
        all.returns,
        all.mean_tick / races * 1e6
    );
    text.push_str(&format!(
        "  {} of the {} contacts above 2 m/s were with the stranger, and the others were at up to {:.1} m/s\n",
        hard.iter().filter(|contact| contact.ahead == STRANGER).count(),
        hard.len(),
        fastest(hard.iter().copied().filter(|contact| contact.ahead != STRANGER))
    ));
    text.push_str(&format!("  and the stranger drove into others {} times, at up to {:.1} m/s\n", own().count(), fastest(own())));
    text.push_str(&format!(
        "  {} pairs came into a bend side by side, and {} of them hit each other",
        all.abreast, all.abreast_hit
    ));
    if count < ENOUGH_RACES {
        text.push_str(&format!("\n  --     {:.2} {PAIRS}, which only {ENOUGH_RACES} races or more judge", pairs(all)));
    }
    text
}

const PAIRS: &str = "of the pairs side by side hit each other faster than 1 m/s";

fn pairs(all: &Findings) -> f64 {
    all.abreast_hit as f64 / all.abreast.max(1) as f64
}

/// The limits of docs/M4-OPPONENTS.md for so many races.
fn judged(all: &Findings, count: u64, first_bend: f64) -> Vec<Limit> {
    let hard = hard(all);
    let late: Vec<&Contact> = hard.iter().copied().filter(|contact| contact.at >= first_bend).collect();
    let races = count as f64;
    let minutes = all.time / 60.0 * (CARS - 1) as f64;
    let limit = |what: &'static str, found: f64, most: f64| Limit { what, found, most, is_greatest: false };
    let greatest = |what: &'static str, found: f64, most: f64| Limit { what, found, most, is_greatest: true };
    let run_into = all.contacts.iter().filter(|contact| is_run_into(contact)).count();
    let (theirs, own) = hardest(&hard, first_bend);
    let mut limits = vec![
        limit("contacts a race up to the end of the first bend", (hard.len() - late.len()) as f64 / races, 2.0),
        limit("contacts a race after it", late.len() as f64 / races, 1.0),
        greatest("m/s, the hardest one between opponents after it", own, MOST_HARD),
        limit("m/s, the hardest one with the stranger after it", theirs, STRANGER_HARD),
        limit("times a race the stranger was hit from behind", run_into as f64 / races, STRANGER_RAMMED),
        limit("changes of mind there and back, a minute and car", all.back_and_forth as f64 / minutes, 4.0),
        greatest("s off the road, of any opponent", all.worst_off, MOST_OFF),
        limit("of the cars out", all.out as f64 / races / CARS as f64, 0.01),
        limit("faults", all.faults as f64, 0.0),
    ];
    if count >= ENOUGH_RACES {
        limits.push(limit(PAIRS, pairs(all), 0.04));
    }
    limits
}

/// `races ticks`: how long the ticks of one race take, with nothing beside it, first with the rules off and then with them
/// on. Each race runs three times. It is the same each time, so what is slow in only one of them is the computer's other
/// work, and the second line leaves that out.
pub fn ticks(car: &Choice) -> Result<(), String> {
    let ring = Ring::real(car)?;
    let mut found = [(Vec::new(), Vec::new()), (Vec::new(), Vec::new())];
    // By turns, so that a computer that gets slower doesn't count for one of them only.
    for _ in 0..3 {
        for (has_rules, (all, fastest)) in [false, true].into_iter().zip(&mut found) {
            let times = race_times(&ring, has_rules)?;
            if fastest.is_empty() {
                *fastest = times.clone();
            }
            if fastest.len() != times.len() {
                return Err(String::from("the race wasn't the same each time"));
            }
            for (least, time) in fastest.iter_mut().zip(&times) {
                *least = time.min(*least);
            }
            all.extend(times);
        }
    }
    for ((all, fastest), rules) in found.into_iter().zip(["", " with the rules"]) {
        for (name, mut times) in [("as measured", all), ("the fastest of three", fastest)] {
            let mean = times.iter().sum::<f64>() / times.len() as f64;
            times.sort_by(f64::total_cmp);
            let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
            println!(
                "a tick of {CARS} cars{rules}, {name}: {mean:.1} us on average, {:.0} in 99%, {:.0} in 99.9% and {:.0} at most",
                at(0.99),
                at(0.999),
                at(1.0)
            );
        }
    }
    Ok(())
}

/// How long each tick of a race of two laps takes, in us.
fn race_times(ring: &Ring, has_rules: bool) -> Result<Vec<f64>, String> {
    let mut seats = vec![Seat::Person(ring.car())];
    seats.extend(field_of(60.0, CARS - 1, 1).iter().map(|share| Seat::Driver(*share)));
    let start = Start { grid: (0..seats.len()).collect(), seats, laps: 2, tyres: Tyres::Warm, seed: 1 };
    let mut contest = ring.contest(&start)?;
    if has_rules {
        contest = contest.with_rules().map_err(|refusal| refusal.to_string())?;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// One group by itself may be over the limit by chance, but neither two of three nor one by far. Of two, both count.
    #[test]
    fn of_the_greatest_numbers_the_middle_one_counts() {
        assert!(middle(&[6.0, 4.0, 3.0], 5.0) == 4.0 && middle(&[6.0, 5.5, 3.0], 5.0) == 5.5);
        assert!(middle(&[10.1, 4.0, 3.0], 5.0) == 10.1 && middle(&[4.0, 6.0], 5.0) == 6.0);
    }

    /// What may never happen counts in every group, and all else is a mean.
    #[test]
    fn only_the_two_greatest_numbers_are_judged_by_group() {
        let hit = Contact { behind: 3, ahead: STRANGER, at: 900.0, speed: 3.0, is_from_behind: true, was_beside: false, last: 0 };
        let found = Findings { contacts: vec![hit], worst_off: 0.5, time: 60.0, ..Findings::default() };
        let limits = judged(&found, 1, 550.0);
        let greatest: Vec<f64> = limits.iter().filter(|limit| limit.is_greatest).map(|limit| limit.found).collect();
        assert!(greatest == [0.0, 0.5]);
        assert!(limits.iter().any(|limit| limit.most == STRANGER_HARD && limit.found == 3.0 && !limit.is_greatest));
        assert!(limits.iter().any(|limit| limit.most == STRANGER_RAMMED && limit.found == 1.0 && !limit.is_greatest));
        let own = Findings { contacts: vec![Contact { ahead: 4, ..hit }], ..Findings::default() };
        assert!(judged(&own, 1, 550.0).iter().any(|limit| limit.most == MOST_HARD && limit.found == 3.0 && limit.is_greatest));
        let mut two = found.clone();
        two.add(Findings { faults: 2, ..found });
        let limits = judged(&two, 2, 550.0);
        assert!(limits.iter().any(|limit| limit.most == STRANGER_RAMMED && limit.found == 1.0));
        assert!(limits.iter().any(|limit| limit.most == 0.0 && limit.found == 2.0));
    }

    /// `--fail-fast` only stops on single-race outcomes that are guaranteed to break the group's limits.
    #[test]
    fn single_race_breaks_matches_guaranteed_failures() {
        let clean = Findings { worst_off: 0.9, ..Findings::default() };
        assert!(single_race_breaks(&clean, 550.0, 1).is_none());

        let faulted = Findings { faults: 1, ..Findings::default() };
        assert!(single_race_breaks(&faulted, 550.0, 3).is_some());

        // Pre-first-bend hard contact does not fail the post-first-bend 5 m/s limit.
        let early_hit = Contact { behind: 2, ahead: 3, at: 300.0, speed: 12.0, is_from_behind: true, was_beside: false, last: 0 };
        assert!(single_race_breaks(&Findings { contacts: vec![early_hit], ..Findings::default() }, 550.0, 1).is_none());

        // Post-first-bend 6 m/s fails a 1-group sweep, but in a 3-group sweep only >10 m/s (2x) is guaranteed alone.
        let mid_hit = Contact { at: 900.0, speed: 6.0, ..early_hit };
        assert!(single_race_breaks(&Findings { contacts: vec![mid_hit], ..Findings::default() }, 550.0, 1).is_some());
        assert!(single_race_breaks(&Findings { contacts: vec![mid_hit], ..Findings::default() }, 550.0, 3).is_none());
        let extreme_hit = Contact { at: 900.0, speed: 10.5, ..early_hit };
        assert!(single_race_breaks(&Findings { contacts: vec![extreme_hit], ..Findings::default() }, 550.0, 3).is_some());

        // The stranger may be hit harder, and from behind, but no more than so hard in any race.
        let rams = |speed: f64| Findings { contacts: vec![Contact { ahead: STRANGER, speed, ..mid_hit }], ..Findings::default() };
        assert!(single_race_breaks(&rams(9.5), 550.0, 1).is_none() && single_race_breaks(&rams(10.5), 550.0, 3).is_some());
        // How often from behind is a mean over the races.
        let many = Findings { contacts: rams(9.5).contacts.repeat(13), ..Findings::default() };
        let is_kept = |count: u64| judged(&many, count, 550.0).iter().all(|it| !it.what.contains("from behind") || it.found <= it.most);
        assert!(!is_kept(2) && is_kept(3));

        // Off-road: 1.5 s fails 1-group, >2.0 s fails multi-group.
        assert!(single_race_breaks(&Findings { worst_off: 1.5, ..Findings::default() }, 550.0, 1).is_some());
        assert!(single_race_breaks(&Findings { worst_off: 1.5, ..Findings::default() }, 550.0, 3).is_none());
        assert!(single_race_breaks(&Findings { worst_off: 2.1, ..Findings::default() }, 550.0, 3).is_some());
    }

    /// `side_by_side_with` skips remaining work once a job trips the predicate.
    #[test]
    fn side_by_side_until_stops_early() {
        let ran = side_by_side_with(1, 20, |i| i, |&i| i == 2);
        assert!(ran == [(0, 0), (1, 1), (2, 2)]);
    }
}
