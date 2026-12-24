//! Several cars on the track at once. They hit each other, and that is counted.

use driver::{Driver, Hands, Mode, Plan};
use math::{clamp, vec3, Vec3};
use sim::{Car, Observer, State, Together};
use tb_types::{Aids, ControlInput, Snapshot, SurfaceKind, DT};

use crate::road::{Circuit, TARGETS};
use crate::ways::{follow, Desk, Future, Seen, Situation, Way, LENGTH, WIDTH};

/// Ticks from one decision of a car to its next one, and by how many ticks it sees the others late.
const THINKS: u64 = 100;
const LATE: usize = 200;

/// How a car drives in a trial.
#[derive(Clone, Copy)]
pub struct Entry {
    pub progress: f64,
    /// The target that it begins on.
    pub target: usize,
    pub share: f64,
    /// Where it may go to other targets. Before that it stays, and only brakes for others.
    pub free_from: f64,
    pub allowed: [bool; TARGETS],
    pub move_time: Option<f64>,
}

pub struct Racer {
    pub entry: Entry,
    observer: Observer,
    pub snapshot: Snapshot,
    driver: Driver,
    base: Plan,
    caps: Vec<Vec<f64>>,
    plan: Plan,
    way: Way,
    future: Future,
    desk: Desk,
    /// Since the start line, in m, and the last place along the track.
    pub progress: f64,
    distance: f64,
    /// Of the last `LATE` ticks: progress, offset and speed.
    past: Vec<(f64, f64, f64)>,
    pub air: f64,
    pub off_ticks: u64,
    pub lost_ticks: u64,
    pub changes: u32,
    pub worst_error: f64,
    /// Every 0.1 s: progress, offset, speed, target and whether it moves across.
    pub log: Vec<(f64, f64, f64, usize, bool)>,
    pub first_off: Option<(f64, f64, f64, usize)>,
}

pub struct Rules {
    pub looks_up: bool,
}

pub struct Field<'a> {
    pub road: &'a Circuit,
    pub rules: Rules,
    pub racers: Vec<Racer>,
    pub tick: u64,
    /// Ticks that each pair spent inside each other, and the least room between cars that were beside each other, in m.
    pub inside: Vec<(usize, usize, f64, u64)>,
    pub least_room: f64,
    /// The fastest that any two hit each other in m/s.
    pub hardest: f64,
    /// Tells of each contact what led to it.
    pub tells: bool,
    cars: Vec<Car>,
    states: Vec<State>,
    inputs: Vec<ControlInput>,
    together: Together,
}

impl Racer {
    fn new(road: &Circuit, car: &Car, entry: Entry) -> (Racer, State) {
        let distance = entry.progress.rem_euclid(road.course.length);
        let place = road.track.centre(distance);
        let offset = road.offsets[entry.target][road.station(distance)];
        let state = sim::standing(car, &road.track, place.position + place.left * offset, place.forward);
        let mut observer = Observer::new(car);
        let snapshot = observer.begin(car, &road.track, &state);
        let base = road.plan(0, entry.share);
        let racer = Racer {
            entry,
            observer,
            snapshot,
            driver: Driver::new(&road.limits, &sim::info(car), Hands::QUICK, DT),
            plan: road.plan(entry.target, entry.share),
            base,
            caps: road.caps(entry.share),
            way: Way { target: entry.target, offsets: road.offsets[entry.target].clone(), settled: f64::MIN },
            future: Future::steady(0, entry.progress, offset, 0.0),
            desk: Desk::default(),
            progress: entry.progress,
            distance,
            past: vec![(entry.progress, offset, 0.0); LATE],
            air: 1.0,
            off_ticks: 0,
            lost_ticks: 0,
            changes: 0,
            worst_error: 0.0,
            log: Vec::new(),
            first_off: None,
        };
        (racer, state)
    }

    pub fn offset(&self) -> f64 {
        self.snapshot.place.map_or(0.0, |place| place.offset)
    }

    pub fn speed(&self) -> f64 {
        self.snapshot.body.velocity.length()
    }

    /// As the others see it: where it was a while ago, and moved on by its speed then.
    fn seen(&self, tick: u64) -> Seen {
        let (progress, offset, speed) = self.past[tick as usize % LATE];
        Seen { progress: progress + speed * LATE as f64 * DT, offset, speed, future: self.future }
    }
}

impl<'a> Field<'a> {
    pub fn new(road: &'a Circuit, car: &Car, rules: Rules, entries: &[Entry]) -> Field<'a> {
        let count = entries.len();
        let (racers, states) = entries.iter().map(|entry| Racer::new(road, car, *entry)).unzip();
        Field {
            road,
            rules,
            racers,
            tick: 0,
            inside: Vec::new(),
            least_room: 99.0,
            hardest: 0.0,
            tells: false,
            cars: vec![car.clone(); count],
            states,
            inputs: vec![ControlInput::NONE; count],
            together: Together::new(count),
        }
    }

    pub fn step(&mut self) {
        let seen: Vec<Seen> = self.racers.iter().map(|racer| racer.seen(self.tick)).collect();
        for own in 0..self.racers.len() {
            self.drive(own, &seen);
        }
        self.together.step(&self.cars, &self.road.track, &mut self.states, &self.inputs);
        for touch in self.together.touches() {
            self.hardest = self.hardest.max(touch.speed);
        }
        for own in 0..self.racers.len() {
            self.after(own);
        }
        self.tick += 1;
        if self.tick % 5 == 0 {
            self.judge();
        }
    }

    fn drive(&mut self, own: usize, seen: &[Seen]) {
        let (tick, count) = (self.tick, self.racers.len() as u64);
        let me = &mut self.racers[own];
        let others = |far: f64| {
            let progress = me.progress;
            seen.iter().enumerate().filter(move |(i, other)| {
                *i != own && other.progress - progress < far && progress - other.progress < 25.0
            })
        };
        let mut is_alone = others(120.0).next().is_none();
        let is_free = me.progress >= me.entry.free_from;
        is_alone &= me.way.target == 0 && me.progress > me.way.settled;
        if tick % THINKS == own as u64 * THINKS / count {
            let near: Vec<Seen> = others(120.0).map(|(_, other)| *other).collect();
            let mut allowed = me.entry.allowed;
            if !is_free {
                allowed = [false; TARGETS];
                allowed[me.way.target] = true;
            }
            let situation = Situation {
                tick,
                progress: me.progress,
                offset: me.offset(),
                speed: me.speed(),
                gear: me.snapshot.gear.max(1) as usize - 1,
                air: me.air,
                tow: sim::TOW,
                share: me.entry.share,
                others: &near,
                allowed,
                move_time: me.entry.move_time,
                looks_up: self.rules.looks_up,
            };
            let (future, has_changed) =
                me.desk.choose(self.road, &me.base, &me.caps, &situation, &mut me.way, &mut me.plan);
            me.future = future;
            me.changes += has_changed as u32;
        }
        let mut input = me.driver.drive(if is_alone { &me.base } else { &me.plan }, &me.snapshot);
        let over = me.speed() - me.held_by(self.road, others(90.0).map(|(_, other)| other), tick);
        if over > -0.3 {
            input.throttle = 0.0;
        }
        if over > 0.0 {
            input.brake = input.brake.max((0.35 * over).min(0.9));
        }
        input.aids = Aids::ALL;
        self.inputs[own] = input;
    }

    /// Sees what has become of a car in this tick.
    fn after(&mut self, own: usize) {
        let tick = self.tick;
        let me = &mut self.racers[own];
        me.air = self.together.airs()[own];
        let Ok(feedback) = &self.together.results()[own] else { return };
        me.snapshot = me.observer.after(&self.cars[own], &self.road.track, &self.states[own], &self.inputs[own], feedback);
        if let Some(place) = me.snapshot.place {
            let length = self.road.course.length;
            let moved = place.distance - me.distance;
            me.progress += moved - (moved / length).round() * length;
            me.distance = place.distance;
        }
        me.past[tick as usize % LATE] = (me.progress, me.offset(), me.speed());
        let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
        if tick % 100 == 0 {
            me.log.push((me.progress, me.offset(), me.speed(), me.way.target, me.progress < me.way.settled));
        }
        if me.first_off.is_none() && me.snapshot.wheels.iter().any(|wheel| !is_on(wheel.surface)) {
            me.first_off = Some((me.progress, me.offset(), me.speed(), me.way.target));
        }
        me.off_ticks += me.snapshot.wheels.iter().any(|wheel| !is_on(wheel.surface)) as u64;
        me.lost_ticks += (me.driver.mode() != Mode::Racing) as u64;
        me.worst_error = me.worst_error.max(me.driver.error().abs());
    }

    /// Counts who is inside whom.
    fn judge(&mut self) {
        for a in 1..self.racers.len() {
            for b in 0..a {
                let (one, other) = (&self.racers[a], &self.racers[b]);
                if (one.progress - other.progress).abs() > 5.0 {
                    continue;
                }
                let room = room(&one.snapshot, &other.snapshot);
                self.least_room = self.least_room.min(room);
                if room < 0.0 {
                    let at = one.progress;
                    match self.inside.iter_mut().find(|found| found.0 == a && found.1 == b && self.tick - found.3 < 1000) {
                        Some(found) => found.3 = self.tick,
                        None => {
                            self.inside.push((a, b, at, self.tick));
                            if self.tells {
                                println!("contact of {a} (share {:.2}) and {b} ({:.2}) at {at:.0} m", one.entry.share, other.entry.share);
                                let now = one.log.len();
                                for k in (now.saturating_sub(25)..now).step_by(2) {
                                    let (x, y) = (&one.log[k], &other.log[k]);
                                    println!("  {:7.1} {:5.2} {:4.1} {} {:5} | {:7.1} {:5.2} {:4.1} {} {:5}", x.0, x.1, x.2, x.3, x.4, y.0, y.1, y.2, y.3, y.4);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// The racers from the first to the last.
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.racers.len()).collect();
        order.sort_by(|a, b| self.racers[*b].progress.total_cmp(&self.racers[*a].progress));
        order
    }
}

impl Racer {
    /// The most speed that keeps it behind those whose way it would cross.
    fn held_by<'s>(&self, road: &Circuit, others: impl Iterator<Item = &'s Seen>, tick: u64) -> f64 {
        let mut most = f64::MAX;
        for other in others {
            let gap = other.progress - self.progress;
            let now = (other.offset - self.offset()).abs();
            if gap < 0.6 * LENGTH || (gap < LENGTH && now > 0.8 * WIDTH) {
                // Beside each other, the one that is behind gives way if they come too near.
                let age = (tick - other.future.tick) as f64 * DT;
                let its = other.offset + other.future.at(age + 0.5).1 - other.future.at(age).1;
                let own = self.offset() + self.future.at(age_of(&self.future, tick) + 0.5).1
                    - self.future.at(age_of(&self.future, tick)).1;
                if gap > 0.1 && gap < LENGTH + 0.3 && (its - own).abs().min(now) < WIDTH + 0.25 {
                    most = most.min((other.speed - 3.0).max(0.0));
                }
                continue;
            }
            // Where this car will be across the track when it gets there, and where the other one is then.
            let time = clamp(gap / self.speed().max(5.0), 0.0, 1.0);
            let there = self.way.offsets[road.station(other.progress)];
            let age = (tick - other.future.tick) as f64 * DT;
            let its = other.offset + other.future.at(age + time).1 - other.future.at(age).1;
            let aside = if gap < 10.0 { (its - there).abs().min(now) } else { (its - there).abs() };
            if aside < WIDTH + 0.2 {
                most = most.min(follow(gap, other.speed, self.speed()));
            }
        }
        most
    }
}

fn age_of(future: &Future, tick: u64) -> f64 {
    (tick - future.tick) as f64 * DT
}

fn corners(snapshot: &Snapshot) -> [Vec3; 4] {
    let body = &snapshot.body;
    let at = |x: f64, y: f64| body.position + body.orientation.rotate(vec3(x, y, 0.0));
    [at(2.115, 0.87), at(2.115, -0.87), at(-1.845, -0.87), at(-1.845, 0.87)]
}

/// Between two cars as seen from above, along the best of their axes in m. Below 0 they are inside each other.
fn room(one: &Snapshot, other: &Snapshot) -> f64 {
    let (a, b) = (corners(one), corners(other));
    let mut most = f64::MIN;
    for shape in [&a, &b] {
        for k in 0..2 {
            let edge = shape[k + 1] - shape[k];
            let axis = vec3(-edge.y, edge.x, 0.0).normalized_or(math::FORWARD);
            let (mut low, mut high, mut its_low, mut its_high) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for i in 0..4 {
                (low, high) = (low.min(a[i].dot(axis)), high.max(a[i].dot(axis)));
                (its_low, its_high) = (its_low.min(b[i].dot(axis)), its_high.max(b[i].dot(axis)));
            }
            most = most.max(its_low - high).max(low - its_high);
        }
    }
    most
}

impl Racer {
    pub fn target(&self) -> usize {
        self.way.target
    }
}
