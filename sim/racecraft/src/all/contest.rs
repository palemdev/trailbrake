//! A race of people against drivers of the computer.

use driver::Limits;
use race::{Dice, Digest, Entry, Fate, Field, Level, Order, Race, Refusal};
use sim::{Car, State};
use tb_types::ControlInput;

use super::circuit::Circuit;
use super::future::Future;
use super::pilot::{Pilot, Reason, View, THINKS};
use super::sights::{Sight, Sights};
use super::ways::Desk;

/// How all tyres begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tyres {
    /// As the car's file says.
    Warm,
    /// As cold as the air.
    Cold,
}

/// Who has a place among the cars.
#[derive(Clone, Debug)]
pub enum Seat {
    Empty,
    /// Somebody who gives orders, in their own car.
    Person(Car),
    /// A driver of the computer in the circuit's car, with this share of the grip that practice has found.
    Driver(f64),
}

/// All that a race begins with.
#[derive(Clone, Debug)]
pub struct Start {
    pub seats: Vec<Seat>,
    /// The seats from the first car on the grid to the last.
    pub grid: Vec<usize>,
    pub laps: u32,
    pub tyres: Tyres,
    pub seed: u64,
}

pub struct Contest {
    pub(super) circuit: Circuit,
    pub(super) race: Race,
    pub(super) field: Field,
    /// One for each seat, also for a person's, whose car one drives home. An empty seat has none.
    pub(super) pilots: Vec<Option<Pilot>>,
    /// The seats of the people, in their order.
    people: Vec<usize>,
    /// Which cars a person has handed over.
    pub(super) is_handed_over: Vec<bool>,
    /// Which drivers of the computer have to leave.
    is_sent_home: Vec<bool>,
    /// No driver takes the cars of people home.
    pub(super) keeps_people: bool,
    pub(super) sights: Sights,
    orders: Vec<Order>,
    /// What each car is up to, as far as the others know.
    pub(super) futures: Vec<Future>,
    /// The greatest speeds of the best driver on the line, for guesses, and their planned lap speeds/accelerations
    /// for estimating another driver's true cornering pace.
    caps: Vec<f64>,
    lap_pace: Vec<(f64, f64)>,
    /// Observed cornering pace of each car compared with the full-pace lap (1.0 = full pace), used for guesses.
    pub(super) paces: Vec<f64>,
    // Made anew in each tick.
    pub(super) seen: Vec<Option<Sight>>,
    /// Whose futures are their own, and no guesses.
    says_it: Vec<bool>,
    desk: Desk,
}

impl Contest {
    /// It works out the plans of all drivers, which takes a while, and gets all the memory that the race will need.
    pub fn new(circuit: &Circuit, start: &Start) -> Result<Contest, Refusal> {
        let Start { seats, grid, laps, tyres, seed } = start;
        let entry = |seat: &Seat| {
            let (car, is_awaited) = match seat {
                Seat::Empty => return None,
                Seat::Person(car) => (car, true),
                Seat::Driver(_) => (&circuit.car, false),
            };
            let treads = match tyres {
                Tyres::Warm => car.new_tyres(),
                Tyres::Cold => car.cold_tyres(),
            };
            Some(Entry { car: car.clone(), treads, is_awaited })
        };
        let entries: Vec<Option<Entry>> = seats.iter().map(entry).collect();
        let race = Race::new(circuit.track.clone(), &entries, *laps, grid, *seed)?;
        let field = race.begin();
        let mut dice = Dice::new(!*seed);
        let pilot = |seat: &Seat| match seat {
            Seat::Empty => None,
            Seat::Person(car) => Some(Pilot::new(circuit, car, &Limits::of(car), 1.0, 0)),
            Seat::Driver(share) => Some(Pilot::new(circuit, &circuit.car, &circuit.limits, *share, dice.number())),
        };
        let standing = |runner: &race::Runner| Future::standing(0, runner.place().map_or(0.0, |at| at.offset));
        let people = (0..seats.len()).filter(|&seat| matches!(seats[seat], Seat::Person(_))).collect();
        let full_lap = circuit.plan(&circuit.limits, 1.0);
        let lap_pace = full_lap.marks.iter().map(|mark| (mark.speed, mark.acceleration)).collect();
        Ok(Contest {
            pilots: seats.iter().map(pilot).collect(),
            people,
            is_handed_over: vec![false; seats.len()],
            is_sent_home: vec![false; seats.len()],
            keeps_people: false,
            sights: Sights::new(&field, circuit.track(), circuit.form.hardest),
            orders: vec![Order::NONE; seats.len()],
            futures: field.runners().iter().map(standing).collect(),
            caps: circuit.caps(1.0).swap_remove(0),
            lap_pace,
            paces: vec![1.0; seats.len()],
            seen: vec![None; seats.len()],
            says_it: vec![false; seats.len()],
            desk: Desk::new(circuit),
            circuit: circuit.clone(),
            race,
            field,
        })
    }

    /// The same race, in which cars drive through each other and give no tow. Its drivers still keep clear of others.
    pub fn without_contact(self) -> Contest {
        Contest { race: self.race.without_contact(), ..self }
    }

    /// The same race, in which people have their cars to the end, also once the results are open. For a server.
    pub fn keeping_people(self) -> Contest {
        Contest { keeps_people: true, ..self }
    }

    /// The same race with a judge, as `race::Race::with_reference` says. Only before the first tick.
    pub fn with_rules(self) -> Result<Contest, Refusal> {
        self.with_level(Level::Warnings)
    }

    /// The same for any of the levels.
    pub fn with_level(self, level: Level) -> Result<Contest, Refusal> {
        if level == Level::Off {
            return Ok(self);
        }
        let reference = self.reference();
        let race = if level == Level::Penalties { self.race.with_penalties() } else { self.race.with_rules() };
        let race = race.with_reference(reference)?;
        Ok(Contest { field: race.begin(), race, ..self })
    }

    /// The same race with all cars under way, as `race::Race::begin_moving` says. For trials, and only before the first
    /// tick.
    pub fn moving(self, cars: &[(State, f64)]) -> Contest {
        let field = self.race.begin_moving(cars);
        let sights = Sights::new(&field, self.circuit.track(), self.circuit.form.hardest);
        // Nobody has decided anything yet, and a car that is taken to stand would make the others brake.
        let guess = |seat: usize| match sights.of(seat) {
            Some(sight) => Future::guess(field.tick(), &self.circuit, &self.caps, 1.0, &sight),
            None => Future::standing(field.tick(), 0.0),
        };
        let futures = (0..self.futures.len()).map(guess).collect();
        // Nor is anybody at the start, where they would give full throttle until they are quick.
        let mut pilots = self.pilots;
        pilots.iter_mut().flatten().for_each(Pilot::get_under_way);
        Contest { field, sights, futures, pilots, ..self }
    }

    /// A driver of the computer leaves the race for good in the next tick. It means nothing for a person, who leaves by
    /// an order.
    pub fn send_home(&mut self, seat: usize) {
        if seat < self.is_sent_home.len() && !self.people.contains(&seat) {
            self.is_sent_home[seat] = true;
        }
    }

    pub fn race(&self) -> &Race {
        &self.race
    }

    pub fn field(&self) -> &Field {
        &self.field
    }

    /// The seats of the people, in the order in which `step` takes their orders.
    pub fn people(&self) -> &[usize] {
        &self.people
    }

    /// What each car got in the last tick.
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// One tick, with an order from each person. Without one, their hands are off. Once the results are open, a driver
    /// takes the cars of those who have finished, unless `keeping_people` says otherwise.
    pub fn step(&mut self, people: &[Order]) {
        self.see();
        for seat in 0..self.pilots.len() {
            self.orders[seat] = match self.people.iter().position(|&person| person == seat) {
                Some(person) if !self.hands_over(seat) => people.get(person).copied().unwrap_or(Order::NONE),
                Some(person) => {
                    let wish = people.get(person).map_or(Order::NONE.wish, |order| order.wish);
                    let own = self.order_of(seat);
                    // They may still leave. The driver may not do so for them, since the race would end with that while
                    // others are on their way.
                    let wish = if wish == race::Wish::Leave { wish } else { race::Wish::None };
                    Order { wish, ..own }
                }
                None if self.is_sent_home[seat] => Order { wish: race::Wish::Leave, ..Order::NONE },
                None => self.order_of(seat),
            };
        }
        self.race.step(&mut self.field, &self.orders);
        self.sights.keep(&self.field, self.circuit.track());
    }

    /// What all know of each other in this tick.
    pub(super) fn see(&mut self) {
        let tick = self.field.tick();
        for seat in 0..self.field.runners().len() {
            // With the rules on, all drive through a car that has a reason. Once its reason is over, it may be solid
            // again at any time, so they look out for it; what it is up to is still updated below.
            self.seen[seat] = if self.field.has_reason(seat) { None } else { self.sights.of(seat) };
        }
        for (seat, runner) in self.field.runners().iter().enumerate() {
            let sight = self.sights.of(seat);
            // A person says nothing, only the driver who takes their car home. Nor does it count who slides.
            let is_driver = self.is_handed_over[seat] || !self.people.contains(&seat);
            let slides = sight.is_some_and(|sight| sight.slides);
            self.says_it[seat] = is_driver && runner.is_on_road() && !slides;
            if let (false, Some(sight)) = (self.says_it[seat], sight) {
                let age = tick.saturating_sub(self.futures[seat].tick) as f64 * tb_types::DT;
                let sudden_brake = sight.slows > 5.0
                    && self.futures[seat].at(age).2 - self.futures[seat].at(age + 0.6).2 < 2.0;
                if tick % THINKS == 0 || sudden_brake {
                    // Estimate a person's true cornering pace against the full-pace lap's steady mid-corner speeds
                    // (never against braking-only `caps`, which are far above actual exit speeds).
                    let (lap_speed, lap_acc) = self.lap_pace[self.circuit.station(sight.distance)];
                    let blocked = self.seen.iter().enumerate().any(|(other, its)| {
                        other != seat
                            && its.is_some_and(|its| {
                                let gap = self.circuit.between(sight.distance, its.distance);
                                gap > 0.0 && gap < 22.0
                            })
                    });
                    if tick % THINKS == 0
                        && self.circuit.bend_at(sight.distance) > 0.008
                        && sight.speed > 8.0
                        && !sight.slides
                        && sight.slows < 1.5
                        && lap_speed > 8.0
                        && lap_speed < 55.0
                        && lap_acc.abs() < 2.0
                        && !blocked
                    {
                        let ratio = math::clamp(sight.speed / lap_speed, 0.85, 1.02);
                        self.paces[seat] = math::blend(self.paces[seat], ratio, 0.15);
                    }
                    self.futures[seat] = Future::guess(tick, &self.circuit, &self.caps, self.paces[seat], &sight);
                }
            }
        }
    }

    fn hands_over(&mut self, seat: usize) -> bool {
        let is_home = matches!(self.field.runners()[seat].fate(), Fate::Finished(_));
        if is_home && !self.keeps_people && self.field.are_results_open() && !self.is_handed_over[seat] {
            self.is_handed_over[seat] = true;
            if let Some(pilot) = &mut self.pilots[seat] {
                pilot.take_over(&self.orders[seat].input);
            }
        }
        self.is_handed_over[seat]
    }

    /// Of a driver of the computer. Off the road and at the lights it keeps still.
    pub(super) fn order_of(&mut self, seat: usize) -> Order {
        let runner = &self.field.runners()[seat];
        let input = ControlInput { throttle: 0.0, brake: 1.0, ..self.orders[seat].input };
        let still = Order { input, ..Order::NONE };
        let Some(pilot) = &mut self.pilots[seat] else { return Order::NONE };
        if !runner.is_on_road() || runner.fate() == Fate::Held {
            return still;
        }
        let (order, future) = pilot.order(
            &View {
                circuit: &self.circuit,
                tick: self.field.tick(),
                time: self.field.time(),
                seat,
                runner,
                has_rolled_over: sim::has_rolled_over(&self.field.states()[seat]),
                // Nobody feels any before the first tick, which only matters in a race that begins at speed.
                air: self.field.together().airs().get(seat).copied().unwrap_or(1.0),
                sights: &self.seen,
                futures: &self.futures,
                lapping: if self.race.has_rules() { Some(self.field.runners()) } else { None },
            },
            &mut self.desk,
        );
        if let (true, Some(future)) = (self.says_it[seat], future) {
            self.futures[seat] = future;
        }
        order
    }

    /// The way that an opponent is on, for tools: 0 is the line, and the others are lanes from right to left.
    pub fn target(&self, seat: usize) -> Option<usize> {
        if self.people.contains(&seat) { None } else { Some(self.pilots.get(seat)?.as_ref()?.target()) }
    }

    /// Why an opponent did what it did in the last tick, for tools.
    pub fn reason(&self, seat: usize) -> Option<&Reason> {
        if self.people.contains(&seat) { None } else { Some(self.pilots.get(seat)?.as_ref()?.reason()) }
    }

    /// Over all that the next tick goes by: the field, and what the drivers know and are up to.
    pub fn hash(&self) -> u64 {
        let mut digest = Digest::new();
        digest.add(self.field.hash());
        for (seat, pilot) in self.pilots.iter().enumerate() {
            digest.add(self.is_handed_over[seat] as u64 + 2 * self.is_sent_home[seat] as u64);
            if let Some(pilot) = pilot {
                pilot.add_to(&mut digest);
            }
        }
        self.futures.iter().for_each(|future| future.add_to(&mut digest));
        self.paces.iter().for_each(|pace| digest.add_float(*pace));
        self.sights.add_to(&mut digest);
        digest.value()
    }
}
