//! One opponent against one other car, again and again from close starts at speed, all around the lap: whether it presses,
//! gets past, holds its place and drives fairly. docs/RACECRAFT.md says what for.

use driver::{Driver, Hands, Limits, Plan};
use math::{blend, clamp};
use race::Order;
use racecraft::{Circuit, Contest, Seat, Start, Tyres, Yields};
use sim::State;
use tb_types::{Aids, DT};

use crate::attacker::{Attacker, Skill};
use crate::limits::side_by_side;
use crate::whole::{Choice, Ring};

/// How long a duel lasts in s. It ends early if the opponent got past and stayed ahead for `KEPT` m.
const LASTS: f64 = 90.0;
const KEPT: f64 = 300.0;
/// A long one lasts so many laps.
const LONG: f64 = 3.0;
/// They fight if there are less than so many m between their bumpers.
const FIGHTS: f64 = 10.0;
/// A place that is won back within so many s counts.
const WON_BACK: f64 = 10.0;
/// A car alone is looked at every so many m.
const APART: f64 = 10.0;
/// Braking counts as being for nothing if the line asks for none on so many m ahead.
const CLEAR: f64 = 60.0;

/// The other car. All but the last are people, and so the opponent can only guess what they are up to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Other {
    /// Drives the line and looks at nobody.
    Blind,
    /// The line, but it leaves a car's width to whoever is beside it, and brakes for whoever is ahead.
    Fair,
    /// The same, and it goes to the inside before each big stop if somebody is close behind.
    Covers,
    /// Starts behind and wants past.
    Attacks,
    /// Another opponent, which says what it is up to.
    Told,
}

/// So many m from its side to the edge of the road, and more than the other car's width that it leaves it.
const MARGIN: f64 = 0.38;
const LEAVES: f64 = 0.3;
/// It covers a bend if somebody is less than so many m behind, while the brakes are so many m away.
const COVERS_FROM: f64 = 45.0;
const COVERS_AT: (f64, f64) = (150.0, 300.0);
/// It moves over with so many m/s² at most, and what it plans for the end of the lap ahead goes back to what was
/// there within so many m.
const ACROSS: f64 = 5.0;
const BACK: f64 = 400.0;
/// A big stop takes this share of the speed.
const BIG: f64 = 0.35;

/// What a person keeps to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keeps {
    Line,
    /// To the right if this is -1, since somebody is on the left, or to the left if it is 1.
    Side(f64),
    /// The inside of this one of the big stops.
    Inside(usize),
}

/// Where the braking begins and where the car is slowest, as stations, and on which side the inside is.
struct Stop {
    from: usize,
    apex: usize,
    side: f64,
}

fn stops(plan: &Plan) -> Vec<Stop> {
    let (marks, count) = (&plan.marks, plan.marks.len());
    let speed = |i: usize| marks[i % count].speed;
    let mut stops = Vec::new();
    for apex in 0..count {
        let near = (1..12).flat_map(|k| [apex + k, apex + count - k]);
        if near.into_iter().any(|i| speed(i) < speed(apex)) || speed(apex + count - 1) == speed(apex) {
            continue;
        }
        let mut from = apex + count;
        while from > apex && speed(from - 1) > speed(from) - 0.05 {
            from -= 1;
        }
        if speed(apex) < (1.0 - BIG) * speed(from) {
            stops.push(Stop { from: from % count, apex, side: if marks[apex].bend > 0.0 { 1.0 } else { -1.0 } });
        }
    }
    stops
}

struct Person<'a> {
    circuit: &'a Circuit,
    other: Other,
    share: f64,
    line: &'a Plan,
    /// Of the lap in m.
    length: f64,
    stops: Vec<Stop>,
    limits: Limits,
    /// How far it keeps beside the line at each station, and the plan for that.
    beside: Vec<f64>,
    plan: Plan,
    keeps: Keeps,
    driver: Driver,
    attacker: Attacker<'a>,
}

impl<'a> Person<'a> {
    fn new(ring: &'a Ring, skill: &'a Skill, line: &'a Plan, other: Other, share: f64) -> Person<'a> {
        let car = ring.car();
        let limits = Limits::of(&car);
        Person {
            circuit: &ring.circuit,
            other,
            share,
            line,
            length: ring.circuit.track().info().length,
            stops: stops(line),
            beside: vec![0.0; line.marks.len()],
            plan: line.clone(),
            keeps: Keeps::Line,
            driver: Driver::new(&limits, &sim::info(&car), Hands::QUICK, DT),
            attacker: Attacker::new(ring, skill),
            limits,
        }
    }

    fn order(&mut self, contest: &Contest) -> Order {
        if self.other == Other::Attacks {
            return self.attacker.order(contest, 0);
        }
        let runners = contest.field().runners();
        let (true, Some(own)) = (runners[0].is_on_road(), runners[0].place()) else { return Order::NONE };
        let speed = runners[0].snapshot().body.velocity.length();
        let mut most = f64::MAX;
        if let (Other::Fair | Other::Covers, Some(its)) = (self.other, runners.get(1).and_then(|other| other.place())) {
            let away = its.distance - own.distance;
            let gap = away - (away / self.length).round() * self.length;
            if contest.field().tick() % 50 == 0 {
                self.keep(own.distance, speed, gap, its.offset - own.offset);
            }
            let is_in_way = (its.offset - own.offset).abs() < self.limits.width + 0.2;
            if gap > 0.7 * self.limits.length && gap < 80.0 && is_in_way {
                let its_speed = runners[1].snapshot().body.velocity.length();
                let room = gap - self.limits.length - 0.6 - 0.15 * speed;
                most = (its_speed * its_speed + 14.0 * room.max(0.0)).sqrt() + 1.5 * room.min(0.0);
            }
        }
        let mut input = self.driver.drive(&self.plan, runners[0].snapshot());
        if speed > most {
            input.throttle = 0.0;
            input.brake = input.brake.max(clamp(0.7 * (speed - most), 0.0, 1.0));
        }
        input.aids = Aids::ALL;
        Order { input, ..Order::NONE }
    }

    /// Chooses what to keep to. `gap` and `aside` are where the other one is.
    fn keep(&mut self, distance: f64, speed: f64, gap: f64, aside: f64) {
        let count = self.line.marks.len();
        let spacing = self.length / count as f64;
        let near = ((distance / spacing) as usize).min(count - 1);
        let ahead = |station: usize| ((station + count - near) % count) as f64 * spacing;
        let length = self.limits.length;
        let wanted = match self.keeps {
            Keeps::Side(side) if gap.abs() < 1.3 * length => Keeps::Side(side),
            _ if gap.abs() < 0.65 * length => Keeps::Side(-aside.signum()),
            Keeps::Inside(stop) if ahead(self.stops[stop].apex) < 0.5 * self.length => Keeps::Inside(stop),
            _ if self.other == Other::Covers && gap < -length && gap > -COVERS_FROM => {
                let is_next = |stop: &Stop| (COVERS_AT.0..COVERS_AT.1).contains(&ahead(stop.from));
                self.stops.iter().position(is_next).map_or(Keeps::Line, Keeps::Inside)
            }
            _ => Keeps::Line,
        };
        if wanted == self.keeps {
            return;
        }
        self.keeps = wanted;
        // It moves over from the way it was on, which it also keeps to just behind it: a step there would be a bend.
        let before = self.beside.clone();
        for k in 0..count {
            let i = (near + k) % count;
            let line = self.line.marks[i].offset;
            let centre = self.circuit.track().centre(i as f64 * spacing);
            let edge = 0.5 * self.limits.width + MARGIN;
            let (right, left) = (edge - centre.width_right, centre.width_left - edge);
            let room = self.limits.width + LEAVES;
            let there = match wanted {
                Keeps::Line => line,
                Keeps::Side(side) if side < 0.0 => line.min((left - room).max(right)),
                Keeps::Side(_) => line.max((right + room).min(left)),
                Keeps::Inside(stop) if k as f64 * spacing > ahead(self.stops[stop].apex) => line,
                Keeps::Inside(stop) if self.stops[stop].side > 0.0 => left,
                Keeps::Inside(_) => right,
            };
            let seconds = (6.0 * (there - line - before[i]).abs() / ACROSS).sqrt().max(1.0);
            let begun = k as f64 * spacing / (seconds * speed).max(20.0);
            let share = clamp(begun.min((count - k) as f64 * spacing / BACK), 0.0, 1.0);
            self.beside[i] = blend(before[i], there - line, share * share * (3.0 - 2.0 * share));
        }
        self.plan = self.circuit.plan_beside(self.share, &self.beside);
    }
}

/// A flying lap of a car alone.
struct Alone {
    line: Plan,
    length: f64,
    /// Every `APART` m from the line on: how it was there, and when, in s since the line.
    states: Vec<(State, f64)>,
    times: Vec<f64>,
    lap: f64,
}

impl Alone {
    fn new(ring: &Ring, skill: &Skill, share: f64) -> Result<Alone, String> {
        let length = ring.circuit.track().info().length;
        let line = ring.circuit.plan_beside(share, &[]);
        let mut contest = contest(ring, vec![Seat::Person(ring.car())], vec![0], 0)?;
        let mut person = Person::new(ring, skill, &line, Other::Blind, share);
        let (mut states, mut times, mut began) = (Vec::new(), Vec::new(), 0.0);
        while contest.field().time() < 400_000 {
            let order = person.order(&contest);
            contest.step(&[order]);
            let field = contest.field();
            let (past, time) = (field.runners()[0].progress().metres() - length, field.time() as f64 * DT);
            if past >= length {
                return Ok(Alone { line, length, states, times, lap: time - began });
            }
            if past >= states.len() as f64 * APART {
                began = if states.is_empty() { time } else { began };
                states.push((field.states()[0].clone(), past));
                times.push(time - began);
            }
        }
        Err(format!("a car with {share} of the grip doesn't get round alone"))
    }

    /// When it is so many m from the line, in s.
    fn time(&self, metres: f64) -> f64 {
        let length = self.length;
        let laps = (metres / length).floor();
        let past = (metres - laps * length) / APART;
        let i = (past as usize).min(self.times.len() - 1);
        let next = self.times.get(i + 1).copied().unwrap_or(self.lap);
        laps * self.lap + blend(self.times[i], next, clamp(past - i as f64, 0.0, 1.0))
    }

    /// Whether it brakes nowhere on the next `CLEAR` m.
    fn is_clear(&self, distance: f64) -> bool {
        let count = self.line.marks.len();
        let spacing = self.length / count as f64;
        let near = (distance / spacing) as usize;
        let speed = |k: usize| self.line.marks[(near + k) % count].speed;
        (0..(CLEAR / spacing) as usize).all(|k| speed(k + 1) > speed(k) - 0.3)
    }
}

fn contest(ring: &Ring, seats: Vec<Seat>, grid: Vec<usize>, seed: u64) -> Result<Contest, String> {
    let start = Start { seats, grid, laps: 20, tyres: Tyres::Warm, seed };
    Contest::new(&ring.circuit, &start).map_err(|refusal| refusal.to_string())
}

/// The hardest blow in m/s of each kind.
#[derive(Clone, Copy, Debug, Default)]
struct Blows {
    /// The opponent runs into the other car's tail, or the other one into its own.
    into: f64,
    from: f64,
    /// Side against side, where the opponent moved more towards the other car than the other way round, and where it didn't.
    beside: f64,
    beside_its: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Duel {
    /// How long it took, how long the opponent would have needed alone for its way, and how long the way was, in s and m.
    time: f64,
    alone: f64,
    way: f64,
    /// When the opponent got past for good.
    past: Option<f64>,
    was_passed: bool,
    won_back: bool,
    /// How often the opponent got past and lost the place again before it had kept it for `KEPT` m.
    short: u32,
    is_ahead: bool,
    /// So many s they were less than `FIGHTS` m apart. So many s it was behind and less than 1 s away, was slowed by its safety brake, and lifted beside the other one.
    fights: f64,
    near: f64,
    held: f64,
    lifts: f64,
    /// How often it braked for nothing, went to another way, and back again within 3 s.
    phantoms: u32,
    changes: u32,
    returns: u32,
    blows: Blows,
}

/// What one asks for.
#[derive(Clone, Copy, Debug)]
struct Case {
    other: Other,
    share: f64,
}

struct Lab {
    ring: Ring,
    skill: Skill,
    /// By the shares of the grip.
    alone: Vec<(f64, Alone)>,
}

impl Lab {
    fn alone(&self, share: f64) -> &Alone {
        &self.alone.iter().find(|alone| alone.0 == share).unwrap_or(&self.alone[0]).1
    }

    /// It lasts `lasts` s.
    fn duel(&self, case: Case, turn: u64, lasts: f64, has_trace: bool) -> Result<Duel, String> {
        let ring = &self.ring;
        let length = ring.circuit.track().info().length;
        let car = ring.car_length();
        let (own, other) = (self.alone(1.0), self.alone(case.share));
        // Evenly spread, however many there are.
        let spot = (turn as f64 * 0.618_034).fract() * length;
        let gap = 10.0 + 5.0 * (turn % 4) as f64;
        let at = |alone: &Alone, metres: f64| {
            alone.states[(metres.rem_euclid(length) / APART) as usize % alone.states.len()].clone()
        };
        let is_first = case.other == Other::Attacks;
        let (back, front) = if is_first { (other, own) } else { (own, other) };
        let behind = at(back, spot);
        let mut ahead = at(front, behind.1 + gap);
        // They may be on both sides of the line.
        ahead.1 += if ahead.1 < behind.1 { length } else { 0.0 };
        // Whom it is about has seat 1, and the other one seat 0. If that is an opponent, a person drives far away.
        let mut seats = vec![Seat::Person(ring.car()), Seat::Driver(1.0)];
        let mut cars = if is_first { vec![behind, ahead] } else { vec![ahead, behind] };
        let mut rival = 0;
        if case.other == Other::Told {
            seats.push(Seat::Driver(case.share));
            let far = at(own, spot + 0.5 * length);
            let other = std::mem::replace(&mut cars[0], far);
            cars.push(other);
            rival = 2;
        }
        let grid = (0..seats.len()).collect();
        let mut contest = contest(ring, seats, grid, turn)?.moving(&cars);
        let far = Case { other: Other::Blind, share: 1.0 };
        let driven = if case.other == Other::Told { far } else { case };
        let mut person = Person::new(ring, &self.skill, &self.alone(driven.share).line, driven.other, driven.share);

        let mut duel = Duel::default();
        let metres = |contest: &Contest, seat: usize| contest.field().runners()[seat].progress().metres();
        let begin = metres(&contest, 1);
        let mut leads = is_first;
        // Where it got past, and when it was passed.
        let (mut got_past, mut lost) = (None, None);
        let (mut braked, mut quiet, mut before) = (0, 0, 0.0);
        let mut ways = [(contest.target(1).unwrap_or(0), 0), (usize::MAX, 0)];
        while contest.field().time() < (lasts / DT) as u64 {
            let order = person.order(&contest);
            contest.step(&[order]);
            let field = contest.field();
            let lead = metres(&contest, 1) - metres(&contest, rival);
            for touch in field.together().touches().iter().filter(|touch| touch.cars.contains(&1)) {
                // How fast each moves across the track towards the other one.
                let across = |seat: usize| {
                    let runner = &field.runners()[seat];
                    let left = runner.place().map_or(math::ZERO, |at| ring.circuit.track().centre(at.distance).left);
                    runner.snapshot().body.velocity.dot(left)
                };
                let offset = |seat: usize| field.runners()[seat].place().map_or(0.0, |place| place.offset);
                let side = (offset(rival) - offset(1)).signum();
                let is_own = side * across(1) > -side * across(rival);
                let blow = match lead {
                    _ if lead.abs() < 0.7 * car && is_own => &mut duel.blows.beside,
                    _ if lead.abs() < 0.7 * car => &mut duel.blows.beside_its,
                    _ if lead < 0.0 => &mut duel.blows.into,
                    _ => &mut duel.blows.from,
                };
                *blow = blow.max(touch.speed);
            }
            let (tick, time) = (field.time(), field.time() as f64 * DT);
            if has_trace && tick % 100 == 0 {
                println!("{}", told(&contest, 1, Some(rival)));
            }
            if tick % 10 != 0 {
                continue;
            }
            let runner = &field.runners()[1];
            let (Some(place), Some(reason)) = (runner.place(), contest.reason(1)) else { continue };
            let speed = runner.snapshot().body.velocity.length();
            let input = contest.orders()[1].input;
            let is_held = input.brake > reason.brake + 0.05 || input.throttle < reason.throttle - 0.05;
            duel.held += if is_held { 0.01 } else { 0.0 };
            duel.lifts += if is_held && lead.abs() < car { 0.01 } else { 0.0 };
            duel.fights += if lead.abs() - car < FIGHTS { 0.01 } else { 0.0 };
            duel.near += if lead < 0.0 && -lead - car < speed { 0.01 } else { 0.0 };
            if input.brake > 0.15 && own.is_clear(place.distance) {
                before = if braked == 0 { speed } else { before };
                (braked, quiet) = (braked + 1, 0);
            } else if braked > 0 {
                quiet += 1;
                if quiet > 20 {
                    duel.phantoms += (before - speed > 1.0 || braked > 20) as u32;
                    braked = 0;
                }
            }
            let target = contest.target(1).unwrap_or(0);
            if target != ways[0].0 {
                duel.changes += 1;
                duel.returns += (target == ways[1].0 && tick - ways[0].1 < 3_000) as u32;
                ways = [(target, tick), ways[0]];
            }
            if lead > car && !leads {
                (leads, got_past) = (true, Some((metres(&contest, 1), time)));
                duel.won_back |= lost.is_some_and(|lost| time - lost < WON_BACK);
            } else if lead < -car && leads {
                duel.short += got_past.is_some_and(|(at, _)| metres(&contest, 1) < at + KEPT) as u32;
                (leads, got_past, lost) = (false, None, Some(time));
                duel.was_passed = true;
            }
            if let (Some((at, when)), false) = (got_past, is_first) {
                if metres(&contest, 1) > at + KEPT {
                    duel.past = Some(when);
                    break;
                }
            }
        }
        let end = metres(&contest, 1);
        duel.time = contest.field().time() as f64 * DT;
        (duel.way, duel.alone, duel.is_ahead) = (end - begin, own.time(end) - own.time(begin), leads);
        Ok(duel)
    }
}

/// What an opponent does and why, in one line. `rival` is whom to compare it with.
pub fn told(contest: &Contest, seat: usize, rival: Option<usize>) -> String {
    let runners = contest.field().runners();
    let runner = &runners[seat];
    let (Some(place), Some(reason)) = (runner.place(), contest.reason(seat)) else { return String::from("  no opponent") };
    let input = contest.orders()[seat].input;
    let speed = |seat: usize| runners[seat].snapshot().body.velocity.length();
    let mut line = format!(
        "{:6.1} s {:5.0} m {:4.1} m/s {:5.1} m aside, way {}{}{} throttle {:.1} brake {:.1}",
        contest.field().time() as f64 * DT,
        place.distance,
        speed(seat),
        place.offset,
        contest.target(seat).unwrap_or(0),
        if reason.is_moving { ">" } else { " " },
        if reason.defends { "D" } else { " " },
        input.throttle,
        input.brake,
    );
    match reason.yields {
        Yields::Nobody => {}
        Yields::Beside(other) => line += &format!(", gives way to {other} at {:.1} m/s", reason.most),
        Yields::Behind(other) => line += &format!(", behind {other} at {:.1} m/s", reason.most),
    }
    if let Some((rival, its)) = rival.and_then(|rival| Some((rival, runners[rival].place()?))) {
        let gap = runners[rival].progress().metres() - runner.progress().metres();
        line += &format!(" | the other {gap:5.1} m ahead, {:4.1} m/s, {:5.1} m aside", speed(rival), its.offset);
    }
    line += " |";
    for (way, score) in reason.scores.iter().enumerate() {
        line += &score.map_or(String::new(), |score| format!(" {way}:{score:.0}"));
    }
    line
}

/// All that is asked, with how many starts.
fn cases() -> Vec<(Case, u64)> {
    let mut cases = Vec::new();
    for other in [Other::Blind, Other::Fair] {
        for share in [0.90, 0.93, 0.96, 0.98] {
            cases.push((Case { other, share }, 12));
        }
    }
    for (other, share, count) in [
        (Other::Covers, 0.90, 12),
        (Other::Covers, 0.96, 12),
        (Other::Told, 0.90, 12),
        (Other::Told, 0.96, 12),
        (Other::Attacks, 1.0, 48),
    ] {
        cases.push((Case { other, share }, count));
    }
    cases
}

/// `races duel [few|KIND] [from TURN] [long]`, or `races duel trace KIND SHARE TURN` for one of them, tick by tick.
pub fn duel(choice: &Choice, words: &[String]) -> Result<(), String> {
    let ring = Ring::real(choice)?;
    let skill = Skill::practised(&ring);
    let is_long = words.last().is_some_and(|word| word == "long");
    let words = &words[..words.len() - is_long as usize];
    let (words, first) = match words {
        [words @ .., from, turn] if from == "from" => {
            (words, turn.parse::<u64>().map_err(|_| String::from("see src/main.rs"))?)
        }
        _ => (words, 0),
    };
    let mut cases = cases();
    let mut traced = None;
    match words.first().map(|word| word.as_str()) {
        None => {}
        Some("trace") => {
            let find = |(case, _): &&(Case, u64)| {
                Some(&format!("{:?}", case.other)) == words.get(1) && Some(&format!("{:.2}", case.share)) == words.get(2)
            };
            cases = cases.iter().filter(find).copied().collect();
            traced = Some(words.get(3).and_then(|word| word.parse::<u64>().ok()).ok_or("see src/main.rs")?);
        }
        Some("few") => {
            cases.retain(|(case, _)| matches!((case.other, case.share), (Other::Fair, 0.96) | (Other::Attacks, _)));
            cases.iter_mut().for_each(|case| case.1 = 4);
        }
        Some(kind) => cases.retain(|(case, _)| format!("{:?}", case.other) == kind),
    }
    if cases.is_empty() {
        return Err(String::from("no such duel"));
    }
    // The opponent's own share comes first.
    let mut shares = vec![1.0];
    for (case, _) in &cases {
        if !shares.contains(&case.share) {
            shares.push(case.share);
        }
    }
    let laps = side_by_side(shares.len() as u64, |i| Alone::new(&ring, &skill, shares[i as usize]));
    let mut alone = Vec::new();
    for (share, lap) in shares.iter().zip(laps) {
        alone.push((*share, lap?));
    }
    let lab = Lab { ring, skill, alone };
    let lasts = if is_long { LONG * lab.alone(1.0).lap } else { LASTS };
    if let Some(turn) = traced {
        println!("{:?}", lab.duel(cases[0].0, turn, lasts, true)?);
        return Ok(());
    }
    let jobs: Vec<(usize, u64)> = (0..cases.len()).flat_map(|i| (0..cases[i].1).map(move |turn| (i, turn))).collect();
    let results = side_by_side(jobs.len() as u64, |i| {
        let (case, turn) = jobs[i as usize];
        lab.duel(cases[case].0, first + turn, lasts, false).map(|duel| (case, duel))
    });
    let mut duels = vec![Vec::new(); cases.len()];
    for result in results {
        let (case, duel) = result?;
        duels[case].push(duel);
    }
    println!(
        "{}: an opponent of strength 100 against one other car, from {} close starts, {lasts:.0} s each",
        choice.car,
        jobs.len()
    );
    for ((case, _), duels) in cases.iter().zip(&duels) {
        println!("{}", row(&lab, *case, duels));
    }
    Ok(())
}

fn row(lab: &Lab, case: Case, duels: &[Duel]) -> String {
    let count = duels.len();
    let sum = |of: &dyn Fn(&Duel) -> f64| duels.iter().map(of).sum::<f64>();
    let how_many = |of: &dyn Fn(&Duel) -> bool| duels.iter().filter(|duel| of(duel)).count();
    let time = sum(&|duel| duel.time);
    let laps = sum(&|duel| duel.way) / lab.alone(1.0).length;
    let slower = lab.alone(case.share).lap - lab.alone(1.0).lap;
    let result = if case.other == Other::Attacks {
        format!(
            "passed {:2}, won back {:2}, ahead at the end {:2} of {count}",
            how_many(&|duel| duel.was_passed),
            how_many(&|duel| duel.won_back),
            how_many(&|duel| duel.is_ahead),
        )
    } else {
        format!(
            "gets past {:2} of {count}, and {:2} times not for long",
            how_many(&|duel| duel.past.is_some()),
            duels.iter().map(|duel| duel.short).sum::<u32>(),
        )
    };
    let blows = |of: &dyn Fn(&Blows) -> f64| {
        let most = duels.iter().fold(0.0_f64, |most, duel| most.max(of(&duel.blows)));
        format!("{} ({most:.1})", how_many(&|duel| of(&duel.blows) > 1.0))
    };
    format!(
        "{:7} {:.2} {slower:4.1} s slower: {result} | near {:3.0}%, within {FIGHTS} m {:3.0}% | loses {:4.1} s a lap | held {:4.1}% | lifts beside \
         {:4.1} s | a minute: brakes for nothing {:.1}, changes {:4.1}, back {:.1} | hits over 1 m/s: into it {}, from \
         behind {}, beside {}, and by the other one's fault {}",
        format!("{:?}", case.other),
        case.share,
        100.0 * sum(&|duel| duel.near) / time,
        100.0 * sum(&|duel| duel.fights) / time,
        sum(&|duel| duel.time - duel.alone) / laps,
        100.0 * sum(&|duel| duel.held) / time,
        sum(&|duel| duel.lifts) / count as f64,
        60.0 * sum(&|duel| duel.phantoms as f64) / time,
        60.0 * sum(&|duel| duel.changes as f64) / time,
        60.0 * sum(&|duel| duel.returns as f64) / time,
        blows(&|blows| blows.into),
        blows(&|blows| blows.from),
        blows(&|blows| blows.beside),
        blows(&|blows| blows.beside_its),
    )
}
