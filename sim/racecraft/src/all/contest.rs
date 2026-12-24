//! A race of people against drivers of the computer.

use driver::Limits;
use race::{Digest, Entry, Fate, Field, Order, Race, Refusal};
use sim::Car;
use tb_types::ControlInput;

use super::circuit::Circuit;
use super::pilot::{Pilot, View};
use super::sights::{Sight, Sights};

/// Of the grip that a driver uses after the finish.
const SLOW: f64 = 0.7;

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
    race: Race,
    pub(super) field: Field,
    /// One for each seat, also for a person's, whose car one drives home. An empty seat has none.
    pub(super) pilots: Vec<Option<Pilot>>,
    /// The seats of the people, in their order.
    people: Vec<usize>,
    /// Which cars a person has handed over.
    pub(super) is_handed_over: Vec<bool>,
    pub(super) sights: Sights,
    orders: Vec<Order>,
    // Made anew for each car.
    others: Vec<Sight>,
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
        let pilot = |seat: &Seat| match seat {
            Seat::Empty => None,
            Seat::Person(car) => Some(Pilot::new(circuit, car, &Limits::of(car), SLOW, SLOW)),
            Seat::Driver(share) => Some(Pilot::new(circuit, &circuit.car, &circuit.limits, *share, SLOW * share.min(1.0))),
        };
        let people = (0..seats.len()).filter(|&seat| matches!(seats[seat], Seat::Person(_))).collect();
        Ok(Contest {
            pilots: seats.iter().map(pilot).collect(),
            people,
            is_handed_over: vec![false; seats.len()],
            sights: Sights::new(&field, circuit.track()),
            orders: vec![Order::NONE; seats.len()],
            others: Vec::with_capacity(seats.len()),
            circuit: circuit.clone(),
            race,
            field,
        })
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
    /// takes the cars of those who have finished.
    pub fn step(&mut self, people: &[Order]) {
        for seat in 0..self.pilots.len() {
            self.orders[seat] = match self.people.iter().position(|&person| person == seat) {
                Some(person) if !self.hands_over(seat) => people.get(person).copied().unwrap_or(Order::NONE),
                Some(person) => {
                    let wish = people.get(person).map_or(Order::NONE.wish, |order| order.wish);
                    let own = self.order_of(seat);
                    // They may still leave.
                    if wish == race::Wish::Leave { Order { wish, ..own } } else { own }
                }
                None => self.order_of(seat),
            };
        }
        self.race.step(&mut self.field, &self.orders);
        self.sights.keep(&self.field, self.circuit.track());
    }

    fn hands_over(&mut self, seat: usize) -> bool {
        let is_home = matches!(self.field.runners()[seat].fate(), Fate::Finished(_));
        if is_home && self.field.are_results_open() && !self.is_handed_over[seat] {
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
        let still = Order { input: ControlInput { throttle: 0.0, brake: 1.0, ..self.orders[seat].input }, ..Order::NONE };
        let Some(pilot) = &mut self.pilots[seat] else { return Order::NONE };
        if !runner.is_on_road() || runner.fate() == Fate::Held {
            return still;
        }
        self.others.clear();
        for other in 0..self.field.runners().len() {
            if let (true, Some(sight)) = (other != seat, self.sights.of(other)) {
                self.others.push(sight);
            }
        }
        pilot.order(&View {
            circuit: &self.circuit,
            runner,
            has_rolled_over: sim::has_rolled_over(&self.field.states()[seat]),
            others: &self.others,
        })
    }

    /// Over all that the next tick goes by: the field, and what the drivers know and are up to.
    pub fn hash(&self) -> u64 {
        let mut digest = Digest::new();
        digest.add(self.field.hash());
        for (seat, pilot) in self.pilots.iter().enumerate() {
            digest.add(self.is_handed_over[seat] as u64);
            if let Some(pilot) = pilot {
                pilot.add_to(&mut digest);
            }
        }
        self.sights.add_to(&mut digest);
        digest.value()
    }
}
