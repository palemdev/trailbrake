//! Two players whose cars touch, over the made-up connection. Each drives by what its own game shows, so this is the
//! whole circle: a player sees the other where the game believes it to be, and steers by that.
//!
//! The server moves both cars in one step. Each game does the same with its own car and the other one as far as it knows
//! it, and begins again from what the server says with every news.

use codec::{Reader, Writer};
use driver::{Driver, Hands, Plan};
use math::{Vec3, ZERO};
use sim::{Car, Observer, State, Together};
use tb_types::{Aids, ControlInput, Snapshot, DT};

use crate::clock::Clock;
use crate::drive::World;
use crate::inbox::{write_inputs, Inbox};
use crate::line::{Line, Weather};
use crate::noise;
use crate::server::PERIOD;
use crate::wire::{read_car, rounded, write_car, BLOCK};
use crate::Limits;

const ROOM: usize = 4096;
/// Of the corrections, as in `guest`.
const FADE: f64 = 0.985;
const FAR: f64 = 3.0;

/// Of the lock.
const RESTLESS: f64 = 0.05;

/// How one of the two drives: along the practised line, so many metres to the left of it, and from where.
struct Role {
    from: f64,
    share: f64,
    /// Where it stands at the start.
    starts: f64,
    shift: f64,
    /// Every so many ticks it goes to this other shift, or back.
    other: Option<(u64, f64)>,
}

pub const KINDS: [&str; 3] = ["lean", "rear", "swipe"];

fn roles(kind: &str, from: f64) -> [Role; 2] {
    let role = |back: f64, share, starts, shift, other| Role { from: from - back, share, starts, shift, other };
    match kind {
        // Their lines are nearer to each other than the cars are wide.
        "lean" => [role(0.0, 0.9, 1.1, 0.3, None), role(0.0, 0.9, -1.1, -0.3, None)],
        "rear" => [role(0.0, 0.8, 0.0, 0.0, None), role(12.0, 0.95, 0.0, 0.0, None)],
        _ => [role(0.0, 0.9, 1.6, 1.6, None), role(0.0, 0.9, -1.6, -1.6, Some((3000, 0.6)))],
    }
}

struct News {
    tick: u64,
    margin: Option<(i64, u64)>,
    own: State,
    other: Vec<u8>,
}

struct Player<'a> {
    world: &'a World,
    cars: [Car; 2],
    together: Together,
    /// The own car first, and then the other one as far as it is known.
    states: [State; 2],
    held: ControlInput,
    inputs: Vec<ControlInput>,
    plans: [Plan; 2],
    swaps: Option<u64>,
    driver: Driver,
    wobble: noise::Hands,
    observer: Observer,
    snapshot: Snapshot,
    clock: Clock,
    tick: u64,
    last_news: u64,
    /// From where the cars are to where they are drawn.
    offsets: [Vec3; 2],
    /// After each tick, where both were drawn.
    drawn: Vec<[Vec3; 2]>,
    corrections: Vec<f64>,
}

impl<'a> Player<'a> {
    fn new(world: &'a World, role: &Role, states: [State; 2], seed: u64) -> Player<'a> {
        let car = &world.car;
        let mut observer = Observer::new(car);
        let snapshot = observer.begin(car, &world.track, &states[0]);
        let other_shift = role.other.map_or(role.shift, |(_, shift)| shift);
        Player {
            world,
            cars: [car.clone(), car.clone()],
            together: Together::new(2),
            states,
            held: ControlInput::NONE,
            inputs: vec![ControlInput::NONE; ROOM],
            plans: [world.plan(role.share, role.shift), world.plan(role.share, other_shift)],
            swaps: role.other.map(|(every, _)| every),
            driver: Driver::new(world.limits(), &sim::info(car), Hands::QUICK, DT),
            wobble: noise::Hands::new(seed, RESTLESS),
            observer,
            snapshot,
            clock: Clock::new(0.0),
            tick: 0,
            last_news: 0,
            offsets: [ZERO; 2],
            drawn: vec![states.map(|state| state.chassis.position)],
            corrections: Vec::new(),
        }
    }

    /// The input of each tick is made once, and used again whenever that tick is.
    fn advance(&mut self, tick: u64) {
        let inputs = [self.inputs[tick as usize % ROOM], self.held];
        self.together.step(&self.cars, &self.world.track, &mut self.states, &inputs);
    }

    fn step(&mut self) -> Option<Vec<u8>> {
        let plan = &self.plans[self.swaps.map_or(0, |every| (self.tick / every % 2) as usize)];
        let mut input = self.driver.drive(plan, &self.snapshot);
        input.steering = (input.steering + self.wobble.next()).clamp(-1.0, 1.0);
        input.aids = Aids::ALL;
        let input = rounded(&input);
        self.inputs[self.tick as usize % ROOM] = input;
        self.advance(self.tick);
        self.tick += 1;
        if let Ok(feedback) = &self.together.results()[0] {
            self.snapshot = self.observer.after(&self.world.car, &self.world.track, &self.states[0], &input, feedback);
        }
        self.offsets = self.offsets.map(|offset| offset * FADE);
        self.drawn.push(self.places());
        (self.tick % BLOCK as u64 == 0).then(|| {
            let first = self.tick - BLOCK as u64;
            self.clock.sent(first);
            write_inputs(first, false, |tick| self.inputs[tick as usize % ROOM])
        })
    }

    fn places(&self) -> [Vec3; 2] {
        [0, 1].map(|i| self.states[i].chassis.position + self.offsets[i])
    }

    fn hear(&mut self, news: &News) {
        if let Some((margin, first)) = news.margin {
            self.clock.heard(margin, first);
        }
        if news.tick <= self.last_news || news.tick > self.tick {
            return;
        }
        self.last_news = news.tick;
        let Some((other, held)) = read_car(&mut Reader::new(&news.other), &self.world.car, news.tick) else { return };
        let (before, drawn) = (self.states[0].chassis.position, self.places());
        self.states = [news.own, other];
        self.held = held;
        for tick in news.tick..self.tick {
            self.advance(tick);
        }
        self.corrections.push((self.states[0].chassis.position - before).length());
        for i in 0..2 {
            let offset = drawn[i] - self.states[i].chassis.position;
            self.offsets[i] = if offset.length() > FAR { ZERO } else { offset };
        }
    }
}

struct Found {
    /// By how long ago the last blow was, in steps of 100 ms: how far a player's own car was drawn from its true place.
    after_blow: [Vec<f64>; 8],
    /// The same while they lean on each other, and for the other car.
    leaning: [Vec<f64>; 2],
    blows: Vec<f64>,
    touching: u64,
    faults: u64,
    late: u64,
    corrections: Vec<f64>,
}

/// What closes faster than this is a blow and not leaning, in m/s.
const BLOW: f64 = 1.0;

fn drive(world: &World, kind: &str, from: f64, weather: Weather, ticks: u64, seed: u64) -> Found {
    let car = &world.car;
    let roles = roles(kind, from);
    let mut states = [0, 1].map(|i| world.standing(roles[i].from, roles[i].starts));
    let mut players = [Player::new(world, &roles[0], states, seed + 1), Player::new(world, &roles[1], [states[1], states[0]], seed + 2)];
    let mut ups = [3, 4].map(|line| Line::<Vec<u8>>::new(weather, seed + line));
    let mut downs = [5, 6].map(|line| Line::<News>::new(weather, seed + line));
    let mut inboxes = [0, 1].map(|_| Inbox::new(ControlInput { aids: Aids::ALL, ..ControlInput::NONE }));
    let cars = [car.clone(), car.clone()];
    let mut together = Together::new(2);
    let mut truth = vec![states.map(|state| state.chassis.position)];
    // For each tick, the closing speed if they touched.
    let mut touches: Vec<Option<f64>> = vec![None];
    let mut late = 0;
    // The players' clocks run ahead from the start, so that nothing is late then.
    let lead = (weather.delay + weather.jitter) as u64 + 2 * BLOCK as u64 + 2;
    for now in 0..ticks + lead {
        for (i, player) in players.iter_mut().enumerate() {
            while let Some(news) = downs[i].receive(now as f64) {
                player.hear(&news);
            }
            player.clock.pass();
            while player.clock.is_due() {
                if let Some(packet) = player.step() {
                    ups[i].send(now as f64, packet.len(), packet);
                }
            }
            while let Some(packet) = ups[i].receive(now as f64) {
                let _ = inboxes[i].read(&packet, now.saturating_sub(lead));
            }
        }
        if now < lead {
            continue;
        }
        let tick = now - lead;
        let inputs = [0, 1].map(|i| {
            let (input, is_late) = inboxes[i].take(tick);
            late += is_late as u64;
            input
        });
        together.step(&cars, &world.track, &mut states, &inputs);
        truth.push(states.map(|state| state.chassis.position));
        touches.push(together.touches().first().map(|touch| touch.speed));
        if (tick + 1) % PERIOD == 0 {
            for i in 0..2 {
                let mut to = Writer::new();
                write_car(&mut to, &states[1 - i], &inboxes[1 - i].last);
                let news = News { tick: tick + 1, margin: inboxes[i].margin.take(), own: states[i], other: to.finish() };
                downs[i].send(now as f64, 1000, news);
            }
        }
    }
    let faults = states.iter().filter(|state| state.fault.is_some()).count() as u64;
    let mut found = Found {
        after_blow: Default::default(),
        leaning: Default::default(),
        blows: Vec::new(),
        touching: 0,
        faults,
        late,
        corrections: players.iter().flat_map(|player| player.corrections.iter().map(|x| x * 100.0)).collect(),
    };
    let (mut last_blow, mut last_touch) = (None, None);
    for tick in 1..truth.len() {
        if let Some(speed) = touches[tick] {
            last_touch = Some(tick);
            if speed >= BLOW {
                // A blow lasts several ticks.
                if last_blow.is_none_or(|last| tick - last > 50) {
                    found.blows.push(speed);
                }
                last_blow = Some(tick);
            }
        }
        for (i, player) in players.iter().enumerate() {
            let Some(drawn) = player.drawn.get(tick) else { continue };
            let own = (drawn[0] - truth[tick][i]).length() * 100.0;
            let other = (drawn[1] - truth[tick][1 - i]).length() * 100.0;
            if let Some(since) = last_blow.map(|last| (tick - last) / 100).filter(|since| *since < 8) {
                found.after_blow[since].push(own);
            } else if last_touch.is_some_and(|last| tick - last < 100) {
                found.touching += (i == 0) as u64;
                found.leaning[0].push(own);
                found.leaning[1].push(other);
            }
        }
    }
    found
}

fn told(list: &mut [f64]) -> String {
    list.sort_by(f64::total_cmp);
    let at = |share: f64| if list.is_empty() { 0.0 } else { list[((list.len() - 1) as f64 * share) as usize] };
    format!("{:.1} / {:.1} / {:.1} / {:.1}", at(0.5), at(0.95), at(0.99), at(1.0))
}

pub fn touch(world: &World, kind: &str, weather: Weather, seconds: f64) -> bool {
    let mut all: Option<Found> = None;
    for (i, from) in [-150.0, 700.0, 1500.0, 2300.0].into_iter().enumerate() {
        let one = drive(world, kind, from, weather, (seconds * 1000.0) as u64, 1000 * (i as u64 + 1));
        match &mut all {
            None => all = Some(one),
            Some(all) => {
                all.after_blow.iter_mut().zip(one.after_blow).for_each(|(all, one)| all.extend(one));
                all.leaning.iter_mut().zip(one.leaning).for_each(|(all, one)| all.extend(one));
                all.blows.extend(one.blows);
                all.corrections.extend(one.corrections);
                (all.touching, all.faults, all.late) = (all.touching + one.touching, all.faults + one.faults, all.late + one.late);
            }
        }
    }
    let Some(mut found) = all else { return false };
    println!("  leaning for {:.1} s in all, {} blows of {} m/s (50 / 95 / 99 / 100%), {} late inputs, {} faults", found.touching as f64 * DT, found.blows.len(), told(&mut found.blows), found.late, found.faults);
    println!("  leaning, own car drawn off by {} cm, the other by {} cm", told(&mut found.leaning[0]), told(&mut found.leaning[1]));
    for (i, list) in found.after_blow.iter_mut().enumerate() {
        println!("  {:3} to {:3} ms after a blow, own car off by {} cm", i * 100, i * 100 + 100, told(list));
    }
    println!("  corrections: {} cm", told(&mut found.corrections));
    // The limits of step 6 in the plan. `told` has sorted the lists.
    let most = |lists: &[Vec<f64>]| lists.iter().filter_map(|list| list.last()).fold(0.0, |most: f64, x| most.max(*x));
    let mut limits = Limits { is_met: true };
    limits.check("cars with a fault", found.faults as f64, 0.0, "");
    limits.check("own car while leaning", most(&found.leaning[..1]), 10.0, "cm");
    limits.check("own car up to 200 ms after a blow", most(&found.after_blow[..2]), 30.0, "cm");
    limits.check("own car after that", most(&found.after_blow[2..]), 10.0, "cm");
    // Without contact, all of that would say nothing.
    limits.check("trials in which nobody touched", (found.touching == 0 && found.blows.is_empty()) as u8 as f64, 0.0, "");
    limits.is_met
}
