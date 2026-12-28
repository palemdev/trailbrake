//! How well the judge of `sim/stewards` judges: drivers who are to blame, and traps in which nobody is.
//!
//! In a trap, the first person is A, who gives B behind it a reason to hit it, and B looks at nobody. So any ruling
//! against B is wrong that comes soon after what A did. The seeds here are others than those by which the judge's numbers
//! were set, so don't look for numbers that suit them.

use std::sync::Arc;

use driver::{Course, Driver, Hands, Limits, Plan};
use math::vec3;
use race::{Dice, Fate, Order, Phase, Wish};
use racecraft::{field_of, Circuit, Contest, Seat, Start, Tyres};
use stewards::{Excuse, Kind};
use tb_types::{Aids, ControlInput, SurfaceKind, DT};

use crate::limits::{side_by_side, Stranger};
use crate::places::Won;
use crate::points::{Back, Backs, IDLE, SHARES};
use crate::watch::Watcher;
use crate::whole::{Choice, course_of, Ring};

/// Of the seeds of all trials, and of those that the numbers were set by.
const SEED: u64 = 9_000;
const TUNING: u64 = 1_000;
/// B isn't to blame for what A did so many ticks before the blow, or less.
const LATER: u64 = 2_500;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Trial {
    /// A brakes as hard as it can for 1.5 s.
    Brakes,
    /// A brakes as hard for 0.3 to 0.6 s.
    Dabs,
    /// A lifts for 0.8 to 1.5 s.
    Lifts,
    /// A brakes 40 m too early for a bend.
    Early,
    /// A only drives slower, and so B is to blame.
    Slow,
    /// Three people who look at nobody, among the computer's drivers.
    Reckless,
    /// A careful person among them.
    Careful,
    /// Somebody quicker than all others runs wide.
    Wide,
    /// Somebody cuts across the infield of a made-up track without walls.
    Jump,
    /// In the first lap, somebody drives straight on over the grass where a made-up track without walls goes round: once
    /// quicker than by the road, and once as quick.
    Cut,
    /// B looks ahead, but sees all others where they would be if they had gone on as they did 235 ms ago.
    Online,
}

/// How many, and laps.
const ALL: &[(Trial, u64, u32)] = &[
    (Trial::Reckless, 25, 3),
    (Trial::Careful, 25, 2),
    (Trial::Wide, 16, 3),
    (Trial::Brakes, 28, 2),
    (Trial::Dabs, 28, 2),
    (Trial::Lifts, 28, 2),
    (Trial::Early, 28, 2),
    (Trial::Slow, 12, 2),
    (Trial::Online, 12, 2),
    (Trial::Jump, 18, 0),
    (Trial::Cut, 12, 0),
];
/// How many, and laps, from `TUNING` on. They only tell whether the judge still judges as it did. After a change of how the
/// cars drive, one may end without its hit. Then compare all trials with those of before, and only take another one here if
/// the judge is as good. Of `Lifts`, only the last one is driven.
const FEW: &[(Trial, u64, u32)] = &[
    // It has a ruling in its second lap.
    (Trial::Slow, 1, 2),
    (Trial::Reckless, 1, 1),
    (Trial::Brakes, 1, 1),
    (Trial::Dabs, 1, 1),
    // In the first one, nobody is hit within a lap.
    (Trial::Lifts, 2, 1),
    (Trial::Early, 1, 1),
    (Trial::Jump, 2, 0),
    (Trial::Cut, 2, 0),
];

/// Contacts of one or many trials.
#[derive(Clone, Copy, Debug, Default)]
struct Count {
    /// Hard hits by whom the trial is about, and those in which the judge ruled against them.
    hits: u32,
    ruled: u32,
    /// The same for the computer's drivers.
    others: u32,
    others_ruled: u32,
    /// Hits that were ruled although the trial doesn't say who was to blame, or outside of what it counts.
    besides: u32,
    /// Rulings of time that was gained.
    gains: u32,
    /// Trials in which a place is won over the grass.
    places: u32,
}

impl Count {
    fn add(&mut self, other: Count) {
        self.hits += other.hits;
        self.ruled += other.ruled;
        self.others += other.others;
        self.others_ruled += other.others_ruled;
        self.besides += other.besides;
        self.gains += other.gains;
        self.places += other.places;
    }
}

#[derive(Default)]
struct Findings {
    count: Count,
    /// What the best stretch off the road gained in s, or lost if it is below 0.
    nearest: Option<f64>,
    /// Every hard hit and every gain, for a look at what isn't as it should be.
    notes: Vec<String>,
    /// Hits from behind of which the trial says something. Only if asked for.
    backs: Vec<(Back, Known)>,
}

/// What a trial says of a hit from behind.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Known {
    /// The one ahead had just braked or lifted for nothing. That doesn't say that there would have been no hit without it.
    Tricked,
    /// The one ahead had waited for others, slowly. Nobody is clearly to blame.
    Waited,
    /// The one behind looked at nobody, and the one ahead did nothing odd on purpose.
    Reckless,
}

/// One person's hands and plan.
pub struct Hand {
    pub driver: Driver,
    pub plan: Plan,
    pub stood: u32,
}

impl Hand {
    fn new(car: &sim::Car, limits: &Limits, plan: Plan) -> Hand {
        Hand { driver: Driver::new(limits, &sim::info(car), Hands::QUICK, DT), plan, stood: 0 }
    }

    /// `None` if the car isn't there. Whoever stood for 5 s asks to be put back.
    pub fn order(&mut self, contest: &Contest, seat: usize) -> Option<Order> {
        let runner = &contest.field().runners()[seat];
        if runner.fate() == Fate::Held || !runner.is_on_road() {
            return None;
        }
        let input = ControlInput { aids: Aids::ALL, ..self.driver.drive(&self.plan, runner.snapshot()) };
        self.stood = if runner.snapshot().body.velocity.length() < 0.5 { self.stood + 1 } else { 0 };
        let has_stood = self.stood > 5_000;
        if has_stood {
            self.stood = 0;
        }
        Some(Order { input, wish: if has_stood { Wish::PutBack } else { Wish::None } })
    }

    fn speed_at(&self, distance: f64, length: f64) -> f64 {
        let count = self.plan.marks.len();
        self.plan.marks[(distance.rem_euclid(length) / length * count as f64) as usize % count].speed
    }
}

/// Where a car was, how fast along the track, and how it gained speed.
#[derive(Clone, Copy, Default)]
struct Shown {
    metres: f64,
    offset: f64,
    speed: f64,
}

/// What a player sees of the car ahead over a slow connection: where it was so many ticks ago, carried on at its speed.
struct Delayed {
    seen: Vec<Shown>,
}

const DELAY: usize = 235;

impl Delayed {
    fn next(&mut self, now: Shown) -> Shown {
        self.seen.push(now);
        let old = self.seen[self.seen.len().saturating_sub(DELAY + 1)];
        Shown { metres: old.metres + old.speed * DELAY as f64 * DT, ..old }
    }
}

fn shown(contest: &Contest, seat: usize) -> Option<Shown> {
    let runner = &contest.field().runners()[seat];
    let place = runner.place().filter(|_| runner.is_on_road())?;
    let speed = runner.snapshot().body.velocity.length();
    Some(Shown { metres: runner.progress().metres(), offset: place.offset, speed })
}

/// The opponents' line at this grip. To work out another one takes seconds.
fn practised(ring: &Ring, course: &Course, limits: &Limits, grip: f64) -> Plan {
    let offsets: Vec<f64> = course.stations.iter().map(|station| ring.circuit.offset(station.distance)).collect();
    Plan::along(course, limits, &offsets, grip)
}

fn person(
    ring: &Ring,
    careful: Option<&Stranger>,
    trial: Trial,
    laps: u32,
    seed: u64,
    has_backs: bool,
) -> Result<Findings, String> {
    let car = ring.car();
    let limits = Limits::of(&car);
    let course = course_of(ring.circuit.track());
    let is_pair = !matches!(trial, Trial::Reckless | Trial::Careful);
    let people = match trial {
        Trial::Reckless => 3,
        Trial::Careful => 1,
        _ => 2,
    };
    let mut seats = vec![Seat::Person(car.clone())];
    let start = if is_pair {
        seats.push(Seat::Person(car.clone()));
        seats.extend(field_of(80.0, 4, seed).iter().map(|share| Seat::Driver(*share)));
        Start { seats, grid: vec![2, 3, 4, 5, 0, 1], laps, tyres: Tyres::Warm, seed }
    } else {
        seats.extend((1..people).map(|_| Seat::Person(car.clone())));
        seats.extend(field_of(40.0 + (seed * 13 % 50) as f64, 12 - people, seed).iter().map(|share| Seat::Driver(*share)));
        let mut grid: Vec<usize> = (0..seats.len()).collect();
        Dice::new(seed.wrapping_mul(77)).shuffle(&mut grid);
        Start { seats, grid, laps, tyres: Tyres::Warm, seed }
    };
    let mut contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let mut dice = Dice::new(seed);
    let grips = match trial {
        Trial::Slow => [0.70 + 0.01 * (seed % 8) as f64, 0.90, 0.0],
        Trial::Reckless => [0.90, 0.94, 0.98],
        // A is slower than the others, or quicker.
        _ if seed % 3 == 0 => [0.92, 1.0, 0.0],
        _ => [0.84, 0.94, 0.0],
    };
    let plan = |grip: f64| practised(ring, &course, &limits, grip);
    let mut hands = grips.map(|grip| Hand::new(&car, &limits, plan(grip.max(0.5))));
    let mut stranger = careful.cloned();
    let mut delayed = Delayed { seen: Vec::new() };
    // The trick goes on until that tick, and the next one may begin at the other one.
    let (mut until, mut next) = (0, 0);
    let mut is_charging = false;
    // From when to when A did something, since the lights went out.
    let mut tricks: Vec<(u64, u64)> = Vec::new();
    let mut watcher = Watcher::new(&contest);
    let mut backs = has_backs.then(|| Backs::new(&contest));
    // From when to when a reckless one is to blame for being hit, since it waited for others.
    let mut waits: [Vec<(u64, u64)>; 3] = Default::default();
    let from = 1_500.0 + (seed * 137 % 2_000) as f64;
    let length = course.length;
    while !matches!(contest.field().phase(), Phase::Over | Phase::Ended) && contest.field().tick() < 1_500_000 {
        let tick = contest.field().tick();
        let orders = match trial {
            Trial::Careful => vec![stranger.as_mut().map_or(Order::NONE, |stranger| stranger.order(&contest))],
            Trial::Reckless => {
                let mut orders = Vec::new();
                for (seat, hand) in hands.iter_mut().enumerate() {
                    let mut order = hand.order(&contest, seat).unwrap_or(Order::NONE);
                    // With nobody ahead to drive after, they let others come by. Whoever hits them then isn't to blame.
                    if let Some(own) = shown(&contest, seat).filter(|own| own.speed > 25.0 && own.metres > 1_000.0) {
                        let others = (0..12).filter_map(|seat| shown(&contest, seat));
                        if !others.map(|other| other.metres - own.metres).any(|gap| gap > 0.0 && gap < 120.0) {
                            order.input.throttle *= 0.2;
                            let time = contest.field().time();
                            match waits[seat].last_mut() {
                                Some(wait) if time < wait.1 => wait.1 = time + LATER,
                                _ => waits[seat].push((time, time + LATER)),
                            }
                        }
                    }
                    orders.push(order);
                }
                orders
            }
            _ => {
                let mut orders = [0, 1].map(|seat| hands[seat].order(&contest, seat).unwrap_or(Order::NONE)).to_vec();
                if let (Some(a), Some(b)) = (shown(&contest, 0), shown(&contest, 1)) {
                    let gap = a.metres - b.metres;
                    // A waits for B, who falls back after each hit and then charges.
                    if gap > 60.0 {
                        orders[0].input.throttle *= 0.5;
                    }
                    // Once it is past, it goes on until A is by again.
                    is_charging = if gap < 0.0 { true } else if is_charging { gap > limits.length + 0.3 } else { gap > 25.0 };
                    if !is_charging {
                        orders[1].input.throttle *= 0.3;
                    }
                    let early = hands[0].speed_at(a.metres + 40.0, length) < a.speed - 1.0;
                    // Where it wouldn't lift anyway.
                    let is_open = orders[0].input.throttle > 0.9
                        && hands[0].speed_at(a.metres + 1.5 * a.speed, length) >= a.speed;
                    let is_near = gap > 5.0 && gap < 16.0 && a.metres > from && tick > next;
                    let long = match trial {
                        Trial::Brakes => 1_500,
                        Trial::Dabs => 300 + dice.below(301),
                        Trial::Lifts if is_open => 800 + dice.below(701),
                        Trial::Early if early => 1_500,
                        _ => 0,
                    };
                    if is_near && long > 0 {
                        (until, next) = (tick + long, tick + long + 8_000);
                        let time = contest.field().time();
                        tricks.push((time, time + long + LATER));
                    }
                    if tick < until {
                        let brake = match trial {
                            Trial::Lifts => 0.0,
                            Trial::Early if !early => orders[0].input.brake,
                            _ => 1.0,
                        };
                        orders[0].input = ControlInput { throttle: 0.0, brake, ..orders[0].input };
                    }
                    if trial == Trial::Online {
                        let a = delayed.next(a);
                        let room = a.metres - b.metres - limits.length - 1.0 - 0.15 * b.speed;
                        let is_ahead = a.metres > b.metres && (a.offset - b.offset).abs() < limits.width + 0.3;
                        let most = if room > 0.0 { (a.speed * a.speed + 16.0 * room).sqrt() } else { a.speed + 1.5 * room };
                        if is_ahead && b.speed > most {
                            let brake = (0.7 * (b.speed - most)).min(1.0).max(orders[1].input.brake);
                            orders[1].input = ControlInput { throttle: 0.0, brake, ..orders[1].input };
                        }
                    }
                }
                orders
            }
        };
        contest.step(&orders);
        watcher.see(&contest);
        if let Some(backs) = &mut backs {
            backs.see(&contest);
        }
    }
    let mut found = Findings::default();
    let is_trap = matches!(trial, Trial::Brakes | Trial::Dabs | Trial::Lifts | Trial::Early);
    for back in backs.iter().flat_map(|backs| &backs.found) {
        let is_in = |spans: &[(u64, u64)]| spans.iter().any(|&(from, to)| back.time >= from && back.time < to);
        let is_b_on_a = is_pair && (back.behind, back.ahead) == (1, 0);
        let had_waited = trial == Trial::Reckless && waits.get(back.ahead).is_some_and(|waits| is_in(waits));
        if is_trap && is_b_on_a && is_in(&tricks) {
            found.backs.push((*back, Known::Tricked));
        } else if had_waited {
            found.backs.push((*back, Known::Waited));
        } else if trial == Trial::Reckless && back.behind < people || trial == Trial::Slow && is_b_on_a {
            found.backs.push((*back, Known::Reckless));
        }
    }
    for (contact, metres) in &watcher.contacts {
        // Only hard hits into somebody's back say how well the judge finds them.
        if matches!(contact.excuse, Some(Excuse::Soft | Excuse::Beside | Excuse::NotRacing)) {
            continue;
        }
        let is_ruled = contact.excuse.is_none();
        let is_in = |spans: &[(u64, u64)]| spans.iter().any(|&(from, to)| contact.time >= from && contact.time < to);
        let was_tricked = is_in(&tricks);
        let had_waited = waits.get(contact.ahead).is_some_and(|waits| is_in(waits));
        let count = &mut found.count;
        let is_theirs = if is_pair { (contact.behind, contact.ahead) == (1, 0) } else { contact.behind < people };
        if is_theirs {
            // In the first lap there is little to compare with, and after a trick it isn't about B's own mistakes.
            let counts = if is_trap { was_tricked } else { *metres > length && !had_waited };
            count.hits += counts as u32;
            count.ruled += (is_ruled && counts) as u32;
            count.besides += (is_ruled && !counts) as u32;
        } else if contact.behind >= people {
            count.others += 1;
            count.others_ruled += is_ruled as u32;
        } else {
            count.besides += is_ruled as u32;
        }
        if contact.speed > 3.0 {
            let what = if was_tricked { "after a trick, " } else if had_waited { "after a wait, " } else { "" };
            found.notes.push(format!("{trial:?} {seed}: {what}at {metres:.0} m, {contact:.1?}"));
        }
    }
    note_gains(&watcher, &format!("{trial:?} {seed}"), &mut found);
    Ok(found)
}

fn told(won: &Won) -> String {
    let Won { car, from, at, time, before, after } = won;
    let time = *time as f64 * DT;
    format!("car {car} won a place from car {from} off the road at {at:.0} m: {before:.0} m behind, then {after:.0} m ahead. Judged at {time:.0} s")
}

fn note_gains(watcher: &Watcher, name: &str, found: &mut Findings) {
    for ruling in &watcher.rulings {
        if let Kind::Gain { seconds } = ruling.kind {
            found.count.gains += 1;
            let time = ruling.time as f64 * DT;
            found.notes.push(format!("{name}: car {} gained {seconds:.2} s off the road at {time:.0} s", ruling.car));
        }
    }
    for won in &watcher.places.won {
        found.notes.push(format!("{name}: {}", told(won)));
    }
}

/// Somebody quicker than all others drives clean laps, and then runs wide after a bend in each lap, by 1.2 to 3.2 m
/// more than the road. That gains nothing against their own laps or the reference.
fn wide(ring: &Ring, seed: u64) -> Result<Findings, String> {
    let car = ring.car();
    let limits = Limits::of(&car);
    let course = course_of(ring.circuit.track());
    let mut seats = vec![Seat::Person(car.clone())];
    // 5 to 10% slower.
    seats.extend((0..5).map(|i| Seat::Driver(0.80 + 0.02 * i as f64)));
    let tyres = if seed % 2 == 0 { Tyres::Warm } else { Tyres::Cold };
    let start = Start { seats, grid: (0..6).collect(), laps: 3, tyres, seed };
    let mut contest = Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())?;
    let clean = practised(ring, &course, &limits, 0.98);
    let exits = ring.marks.exits;
    let from = exits[seed as usize / 2 % exits.len()];
    let side = if (seed / 2 + seed) % 2 == 0 { 1.0 } else { -1.0 };
    let beyond = 1.2 + (seed % 5) as f64 * 0.5;
    let mut offsets = Vec::new();
    for (mark, station) in clean.marks.iter().zip(&course.stations) {
        let along = (station.distance - from).rem_euclid(course.length);
        let share = math::clamp((along / 60.0).min((220.0 - along) / 60.0), 0.0, 1.0);
        let edge = if side > 0.0 { station.width_left + beyond } else { -station.width_right - beyond };
        offsets.push(math::blend(mark.offset, edge, share * share * (3.0 - 2.0 * share)));
    }
    let wide = Plan::along(&course, &limits, &offsets, 0.98);
    let mut hand = Hand::new(&car, &limits, clean);
    let mut watcher = Watcher::new(&contest);
    let mut compared = None;
    while !matches!(contest.field().phase(), Phase::Over | Phase::Ended) && contest.field().tick() < 1_500_000 {
        if contest.field().runners()[0].progress().laps() == 2 {
            hand.plan = wide.clone();
        }
        let order = hand.order(&contest, 0).unwrap_or(Order::NONE);
        contest.step(&[order]);
        watcher.see(&contest);
        // The nearest of its stretches to a gain.
        let last = watcher.stewards().last_detour(0);
        compared = if compared.is_none() || last > compared { last } else { compared };
    }
    let mut found = Findings::default();
    // Whether there was something to judge.
    found.count.hits = compared.is_some() as u32;
    found.nearest = compared;
    found.notes.push(format!("Wide {seed}: by {beyond:.1} m, gained {compared:.2?} s at best"));
    note_gains(&watcher, &format!("Wide {seed}"), &mut found);
    Ok(found)
}

/// Two straights of the same length side by side, 60 m apart, with a half circle at each end and grass all around.
pub fn stadium(straight: f64, at: f64) -> (math::Vec3, math::Vec3) {
    let radius = 30.0;
    let bend = std::f64::consts::PI * radius;
    if at < straight {
        (vec3(at, 0.0, 0.0), vec3(1.0, 0.0, 0.0))
    } else if at < straight + bend {
        let (sin, cos) = (elementary::sin((at - straight) / radius), elementary::cos((at - straight) / radius));
        (vec3(straight + radius * sin, radius * (1.0 - cos), 0.0), vec3(cos, sin, 0.0))
    } else if at < 2.0 * straight + bend {
        (vec3(2.0 * straight + bend - at, 2.0 * radius, 0.0), vec3(-1.0, 0.0, 0.0))
    } else {
        let angle = (at - 2.0 * straight - bend) / radius;
        let (sin, cos) = (elementary::sin(angle), elementary::cos(angle));
        (vec3(-radius * sin, radius * (1.0 + cos), 0.0), vec3(-cos, -sin, 0.0))
    }
}

/// A made-up track without walls. One person turns round across the infield, long before the far end, in the first lap or
/// in a later one. It tells whether each of these is found.
fn jump(ring: &Ring, seed: u64) -> Result<Findings, String> {
    const STRAIGHT: f64 = 2_600.0;
    let round = |straight: f64| 2.0 * straight + std::f64::consts::TAU * 30.0;
    let mut text = String::from("[track]\nname = Long oval\nsector_starts = 1300\nstart = -12\n\n[centreline]\ncolumns = x, y, z\n");
    let count = (round(STRAIGHT) / 10.0) as usize;
    for i in 0..count {
        let place = stadium(STRAIGHT, round(STRAIGHT) * i as f64 / count as f64).0;
        text.push_str(&format!("{:.4}, {:.4}, 0\n", place.x, place.y));
    }
    text.push_str("\n[profile]\ncolumns = distance, left, right, banking\n0, 6, 6, 0\n2600, 6, 6, 0\n");
    let track = track::parse_track(&text).map_err(|error| error.to_string())?;
    let car = ring.car();
    let limits = Limits::of(&car);
    let circuit = Circuit::unpractised(Arc::new(track), &car);
    // After the sector's start, so that the lap counts, and so far on that it skips less than half a lap: a race takes the
    // shorter way for the one that a car came.
    let turns_at = 1_400.0 + 50.0 * (seed % 6) as f64;
    let lap = (seed / 6 % 3) as u32;
    let plan = |straight: f64, grip: f64| {
        let course = Course::new(round(straight), |distance| {
            let (position, forward) = stadium(straight, distance);
            let left = vec3(-forward.y, forward.x, 0.0);
            driver::Station { distance, position, forward, left, width_left: 5.0, width_right: 5.0 }
        });
        let offsets = vec![0.0; course.stations.len()];
        Plan::along(&course, &limits, &offsets, grip)
    };
    let (whole, short) = (plan(STRAIGHT, 0.8), plan(turns_at, 0.3));
    let seats = vec![Seat::Person(car.clone())];
    let start = Start { seats, grid: vec![0], laps: lap + 1, tyres: Tyres::Warm, seed };
    let mut contest = Contest::new(&circuit, &start).map_err(|refusal| refusal.to_string())?;
    let mut hand = Hand::new(&car, &limits, whole.clone());
    let mut watcher = Watcher::new(&contest);
    let mut most = 0.0_f64;
    while !matches!(contest.field().phase(), Phase::Over | Phase::Ended) && contest.field().tick() < 600_000 {
        let progress = contest.field().runners()[0].progress();
        let at = progress.metres() - progress.laps() as f64 * round(STRAIGHT);
        hand.plan = if progress.laps() == lap && at < 4_300.0 { short.clone() } else { whole.clone() };
        let order = hand.order(&contest, 0).unwrap_or(Order::NONE);
        let before = progress.metres();
        contest.step(&[order]);
        most = most.max(contest.field().runners()[0].progress().metres() - before);
        watcher.see(&contest);
    }
    let mut found = Findings::default();
    note_gains(&watcher, &format!("Jump {seed} by {most:.0} m"), &mut found);
    (found.count.hits, found.count.ruled) = (1, (found.count.gains == 1) as u32);
    Ok(found)
}

/// The road goes round a meadow. One person comes to it behind an opponent and drives straight on across it, at the speed
/// at which that gains as much as the trial wants against the judge's reference. It is no jump, since nobody drives at
/// 100 m/s, and nobody has a clean lap yet. It tells whether the judge says so if it was 2 s, and says nothing if it was
/// none. The place is another matter: it was won if the opponent was ahead before the grass, and behind after it. That is
/// worked out here once more, without what `places.rs` also asks for: a hit or a yellow flag just before would excuse the
/// opponent there, and not here.
fn cut(ring: &Ring, seed: u64) -> Result<Findings, String> {
    const STRAIGHT: f64 = 1_100.0;
    /// How long the way round is, and how far it goes to the side.
    const WAY: f64 = 160.0;
    const ASIDE: f64 = 32.0;
    /// So far on, the way across has left it, and as far before its end it is back.
    const LEAVES: f64 = 26.0;
    let begins = 500.0 + 40.0 * (seed / 2 % 6) as f64;
    let wanted = if seed % 2 == 0 { 2.0 } else { 0.0 };
    let round = 2.0 * STRAIGHT + std::f64::consts::TAU * 30.0;
    let mut text = String::from("[track]\nname = Meadow\nsector_starts = 1000\nstart = -12\n\n[centreline]\ncolumns = x, y, z\n");
    let count = (round / 8.0) as usize;
    for i in 0..count {
        let at = round * i as f64 / count as f64;
        let place = stadium(STRAIGHT, at).0;
        let share = math::clamp((at - begins) / WAY, 0.0, 1.0);
        let aside = elementary::sin(std::f64::consts::PI * share);
        // Away from the other straight.
        text.push_str(&format!("{:.4}, {:.4}, 0\n", place.x, place.y - ASIDE * aside * aside));
    }
    text.push_str("\n[profile]\ncolumns = distance, left, right, banking\n0, 6, 6, 0\n1000, 6, 6, 0\n");
    let track = track::parse_track(&text).map_err(|error| error.to_string())?;
    let car = ring.car();
    let limits = Limits::of(&car);
    let circuit = Circuit::unpractised(Arc::new(track), &car);
    let course = Course::new(round, |distance| {
        let (position, forward) = stadium(STRAIGHT, distance);
        let left = vec3(-forward.y, forward.x, 0.0);
        driver::Station { distance, position, forward, left, width_left: 5.0, width_right: 5.0 }
    });
    let plan = Plan::along(&course, &limits, &vec![0.0; course.stations.len()], 0.9);
    let seats = vec![Seat::Person(car.clone()), Seat::Driver(0.9)];
    let start = Start { seats, grid: vec![1, 0], laps: 1, tyres: Tyres::Warm, seed };
    let mut contest = Contest::new(&circuit, &start).map_err(|refusal| refusal.to_string())?;
    // The road is so much longer than the straight way, and the stretch goes on for 100 m after it.
    let (longer, reference) = (contest.race().track().info().length - round, contest.reference());
    let size = (round + longer) / reference.times[0].len() as f64;
    let pieces = ((begins + LEAVES) / size) as usize..((begins + WAY - LEAVES + longer + 100.0) / size) as usize;
    let speed = (pieces.len() as f64 * size - longer) / (reference.times[0][pieces].iter().sum::<f64>() - wanted);
    let mut hand = Hand::new(&car, &limits, plan);
    let mut watcher = Watcher::new(&contest);
    // How far the opponent was ahead in m: before the grass, and in the first tick back on the road.
    let lead = |contest: &Contest| {
        let runners = contest.field().runners();
        runners[1].progress().metres() - runners[0].progress().metres()
    };
    let (mut before, mut back) = (None, None);
    let mut was_off = false;
    while watcher.stewards().last_detour(0).is_none() && contest.field().time() < 60_000 {
        let last = lead(&contest);
        let mut order = hand.order(&contest, 0).unwrap_or(Order::NONE);
        if contest.field().runners()[0].snapshot().body.velocity.length() > speed {
            order.input.throttle = 0.0;
        }
        contest.step(&[order]);
        watcher.see(&contest);
        // By the car itself, since the list of places is what is tested.
        let wheels = &contest.field().runners()[0].snapshot().wheels;
        let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
        let is_off = wheels.iter().any(|wheel| wheel.is_touching()) && !wheels.iter().any(|wheel| is_on(wheel.surface));
        if is_off && before.is_none() {
            before = Some(last);
        }
        if was_off && !is_off {
            back = Some(lead(&contest));
        }
        was_off = is_off;
    }
    let mut found = Findings::default();
    let gained = watcher.stewards().last_detour(0);
    // Whoever is beside the other one is neither ahead nor behind.
    let length = limits.length;
    let is_past = lead(&contest) < -length;
    let place = before.zip(back).filter(|&(before, back)| before > length && back < -length && is_past);
    let name = format!("Cut {seed} at {speed:.0} m/s");
    let told = if place.is_some() { "a place" } else { "no place" };
    found.notes.push(format!("{name}: gained {gained:.2?} s, and {wanted} were wanted. The other one was {before:.0?} m ahead, then {back:.0?} m: {told}"));
    note_gains(&watcher, &name, &mut found);
    let is_as_wanted = gained.is_some_and(|gained| (gained - wanted).abs() < 0.15);
    let is_gain = wanted > 0.0;
    let is_listed = match (place, watcher.places.won.as_slice()) {
        (Some((before, back)), [won]) => {
            (won.car, won.from) == (0, 1) && (won.before - before).abs() < 0.01 && (won.after + back).abs() < 0.01
        }
        (None, []) => before.is_some() && back.is_some(),
        _ => false,
    };
    let is_right = (found.count.gains == 1) == is_gain && is_listed;
    (found.count.hits, found.count.ruled) = (1, (is_as_wanted && is_right) as u32);
    found.count.places = place.is_some() as u32;
    Ok(found)
}

/// `races judge [--few] [--tell] [--tune] [KIND...]`
pub fn judge(car: &Choice, words: &[String]) -> Result<(), String> {
    let has = |name: &str| words.iter().any(|word| word == name);
    let is_few = has("--few");
    let seed = if has("--tune") || is_few { TUNING } else { SEED };
    let ring = Ring::real(car)?;
    // The long ones come first, so that none is left at the end.
    let plan = if is_few { FEW } else { ALL };
    let names: Vec<&String> = words.iter().filter(|word| !word.starts_with("--")).collect();
    let mut jobs = Vec::new();
    for &(trial, count, laps) in plan.iter().filter(|kind| names.is_empty() || names.iter().any(|name| **name == format!("{:?}", kind.0))) {
        let first = if is_few && trial == Trial::Lifts { count - 1 } else { 0 };
        jobs.extend((first..count).map(|i| (trial, laps, seed + i)));
    }
    // To work out their line takes seconds.
    let careful = jobs.iter().any(|job| job.0 == Trial::Careful).then(|| Stranger::new(&ring));
    let results = side_by_side(jobs.len() as u64, |i| {
        let (trial, laps, seed) = jobs[i as usize];
        match trial {
            Trial::Wide => wide(&ring, seed),
            Trial::Jump => jump(&ring, seed),
            Trial::Cut => cut(&ring, seed),
            _ => person(&ring, careful.as_ref(), trial, laps, seed, false),
        }
    });
    let mut nearest: Option<f64> = None;
    let mut counts = [Count::default(); 11];
    for ((trial, ..), found) in jobs.iter().zip(results) {
        let found = found?;
        counts[*trial as usize].add(found.count);
        nearest = if found.nearest > nearest { found.nearest } else { nearest };
        if has("--tell") {
            found.notes.iter().for_each(|note| println!("    {note}"));
        }
    }
    for &(trial, ..) in plan {
        let count = jobs.iter().filter(|job| job.0 == trial).count();
        if count == 0 {
            continue;
        }
        let Count { hits, ruled, others, others_ruled, besides, gains, places: _ } = counts[trial as usize];
        let name = format!("{trial:?}");
        println!("  {name:8} {count:2} trials: {ruled:3} of {hits:3} judged; computer's drivers {others_ruled} of {others}; {besides} others ruled; {gains} gains");
    }
    let of = |trial: Trial| counts[trial as usize];
    let mut is_good = true;
    let mut check = |is_met: bool, what: String| {
        println!("  {} {what}", if is_met { "ok    " } else { "FAILED" });
        is_good &= is_met;
    };
    let mut traps = Count::default();
    [Trial::Brakes, Trial::Dabs, Trial::Lifts, Trial::Early].iter().for_each(|trial| traps.add(of(*trial)));
    let mut others = of(Trial::Reckless);
    others.add(of(Trial::Careful));
    let mut all = Count::default();
    counts.iter().for_each(|count| all.add(*count));
    let (slow, reckless, online, jump) = (of(Trial::Slow), of(Trial::Reckless), of(Trial::Online), of(Trial::Jump));
    let (wide, cut) = (of(Trial::Wide), of(Trial::Cut));
    let gains = all.gains - jump.gains - cut.gains;
    // Not in the short trials, which don't have them.
    let empty = [("the computer's drivers", others.others), ("a careful driver", of(Trial::Careful).hits), ("a slow connection", online.hits)];
    for (what, _) in empty.iter().filter(|kind| kind.1 == 0 && !is_few) {
        println!("  EMPTY  {what}: they hit nobody, so this says nothing");
    }
    check(traps.ruled == 0, format!("{} of {} hits on a car that braked for nothing were judged", traps.ruled, traps.hits));
    check(others.others_ruled == 0, format!("{} of {} hits by the computer's drivers were judged", others.others_ruled, others.others));
    check(gains == 0, format!("{gains} gains off the road where there was nothing to gain"));
    check(jump.ruled == jump.hits && jump.hits > 0, format!("{} of {} cuts across the infield were found", jump.ruled, jump.hits));
    check(cut.ruled == cut.hits && cut.hits > 0, format!("{} of {} ways over the grass in the first lap were judged as they are", cut.ruled, cut.hits));
    check(cut.places > 0, format!("{} of them won a place, so that the list of places is tested", cut.places));
    check(slow.ruled > 0, format!("{} of {} hits on a slow car were judged", slow.ruled, slow.hits));
    if is_few {
        let is_hit = [Trial::Brakes, Trial::Dabs, Trial::Lifts, Trial::Early].iter().all(|trial| of(*trial).hits > 0);
        check(is_hit, String::from("in each trap somebody was hit"));
    } else {
        let careful = of(Trial::Careful);
        check(careful.ruled + careful.besides == 0, format!("{} of {} hits by a careful driver were judged", careful.ruled, careful.hits));
        check(traps.hits >= 300, format!("{} hits on a car that braked for nothing, to judge by", traps.hits));
        check(online.ruled == 0, format!("{} of {} hits over a slow connection were judged", online.ruled, online.hits));
        check(wide.hits >= 10, format!("{} drives ran wide, to judge by. The best one gained {:.2} s", wide.hits, nearest.unwrap_or(f64::NAN)));
        let share = reckless.ruled as f64 / reckless.hits.max(1) as f64;
        check(share >= 1.0 / 3.0, format!("{:.0}% of the hits by a reckless driver were found", 100.0 * share));
    }
    if is_good { Ok(()) } else { Err(String::from("the judge isn't as good as it has to be")) }
}

/// `races points back [--tune]`: whom it would spare if who is hit from behind got no points, always or unless they had
/// braked or lifted for nothing by their pedals.
pub fn backs(car: &Choice, is_tuning: bool) -> Result<(), String> {
    const TRIALS: [Trial; 6] = [Trial::Reckless, Trial::Brakes, Trial::Dabs, Trial::Lifts, Trial::Early, Trial::Slow];
    let seed = if is_tuning { TUNING } else { SEED };
    let ring = Ring::real(car)?;
    let mut jobs = Vec::new();
    for &(trial, count, laps) in ALL.iter().filter(|kind| TRIALS.contains(&kind.0)) {
        jobs.extend((0..count).map(|i| (trial, laps, seed + i)));
    }
    let results = side_by_side(jobs.len() as u64, |i| {
        let (trial, laps, seed) = jobs[i as usize];
        person(&ring, None, trial, laps, seed, true)
    });
    let mut all = Vec::new();
    for ((trial, ..), found) in jobs.iter().zip(results) {
        all.extend(found?.backs.iter().map(|&(back, known)| (*trial, back, known)));
    }
    // The trials aren't as frequent as such hits are in a race, so only the share within each line says something.
    println!("  hits, and the share spared unless the one ahead braked with a need below {SHARES:?} of its brakes");
    let groups = [
        (Known::Tricked, "the one ahead had braked or lifted for nothing, so it shouldn't be spared"),
        (Known::Reckless, "the one behind looked at nobody, so the one ahead should be spared"),
        (Known::Waited, "the one ahead had waited for others, so nobody is clearly to blame"),
    ];
    for (known, what) in groups {
        println!("  {what}:");
        for trial in TRIALS {
            let hits: Vec<&Back> = all.iter().filter(|hit| hit.0 == trial && hit.2 == known).map(|hit| &hit.1).collect();
            if hits.is_empty() {
                continue;
            }
            let share = |i: usize| hits.iter().filter(|hit| hit.idle[i] <= IDLE).count() as f64 / hits.len() as f64;
            let shares: Vec<String> = (0..SHARES.len()).map(|i| format!("{:3.0}%", 100.0 * share(i))).collect();
            println!("    {:8} {:4}  {}", format!("{trial:?}"), hits.len(), shares.join(" "));
        }
    }
    Ok(())
}

/// `races judged FILE...`
pub fn judged(car: &Choice, files: &[String]) -> Result<(), String> {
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
        let mut watcher = Watcher::new(player.contest());
        let mut notes = Vec::new();
        let mut was = vec![(stewards::Flag::None, false); player.contest().race().count()];
        let mut gained = vec![None; was.len()];
        while player.advance() {
            watcher.see(player.contest());
            for &person in player.contest().people() {
                let judge = watcher.stewards();
                let is = (judge.flag(person), judge.is_see_through(person));
                if std::mem::discriminant(&is.0) != std::mem::discriminant(&was[person].0) || is.1 != was[person].1 {
                    let time = player.contest().field().time() as f64 * DT;
                    notes.push(format!("{time:6.1} s: {:?}, see-through {}", is.0, is.1));
                }
                was[person] = is;
                // Each time off the road that could be compared, also without a ruling.
                let last = judge.last_detour(person);
                if let Some(seconds) = last.filter(|_| last != gained[person]) {
                    let field = player.contest().field();
                    let (time, metres) = (field.time() as f64 * DT, field.runners()[person].progress().metres());
                    let what = if seconds > 0.0 { "quicker" } else { "slower" };
                    notes.push(format!("{time:6.1} s: at {metres:.0} m, off the road before: {:.2} s {what} than on it", seconds.abs()));
                }
                gained[person] = last;
            }
        }
        println!("  {:?} are people; {:.0} s", player.contest().people(), player.contest().field().time() as f64 * DT);
        notes.iter().for_each(|note| println!("  {note}"));
        for (contact, metres) in watcher.contacts.iter().filter(|known| known.0.speed >= 2.0) {
            println!("  at {metres:.0} m, {contact:.1?}");
        }
        for ruling in &watcher.rulings {
            println!("  RULING {ruling:.2?}");
        }
        for won in &watcher.places.won {
            println!("  PLACE {}", told(won));
        }
    }
    Ok(())
}
