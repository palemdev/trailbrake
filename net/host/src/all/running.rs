//! The race that is on: of people alone, or with drivers of the computer among them.

use race::{Entry, Field, Order, Race, Refusal};
use racecraft::{Circuit, Contest, Seat, Start, Tyres};
use sim::Car;

/// A race that is on, or has just been.
pub(super) struct Running {
    rules: Rules,
    /// The tick before its first one.
    pub(super) began: u64,
    /// Of all who took part, by place, for the results. Somebody new may have the place by then.
    pub(super) names: Vec<String>,
}

enum Rules {
    /// It needs no circuit, so a server without the computer's drivers can use any track.
    People { race: Race, field: Field },
    Mixed(Box<Contest>),
}

/// What a race begins with, besides its cars.
pub(super) struct Plan<'a> {
    /// The places from the first car on the grid to the last.
    pub(super) grid: &'a [usize],
    pub(super) laps: u32,
    pub(super) seed: u64,
    pub(super) has_contact: bool,
}

impl Running {
    /// `cars` are those of the people, by place.
    pub(super) fn of_people(track: std::sync::Arc<track::Track>, cars: &[Option<Car>], plan: &Plan<'_>) -> Result<Running, Refusal> {
        let entry = |car: &Option<Car>| {
            let car = car.as_ref()?;
            Some(Entry { treads: car.new_tyres(), car: car.clone(), is_awaited: true })
        };
        let entries: Vec<Option<Entry>> = cars.iter().map(entry).collect();
        let race = Race::new(track, &entries, plan.laps, plan.grid, plan.seed)?;
        let race = if plan.has_contact { race } else { race.without_contact() };
        let field = race.begin();
        Ok(Running { rules: Rules::People { race, field }, began: 0, names: Vec::new() })
    }

    /// `shares` are those of the computer's drivers, by place, as `racecraft::field_of` gives them.
    pub(super) fn mixed(circuit: &Circuit, cars: &[Option<Car>], shares: &[Option<f64>], plan: &Plan<'_>) -> Result<Running, Refusal> {
        let seat = |(car, share): (&Option<Car>, &Option<f64>)| match (car, share) {
            (Some(car), _) => Seat::Person(car.clone()),
            (None, Some(share)) => Seat::Driver(*share),
            (None, None) => Seat::Empty,
        };
        let seats = cars.iter().zip(shares).map(seat).collect();
        let start = Start { seats, grid: plan.grid.to_vec(), laps: plan.laps, tyres: Tyres::Warm, seed: plan.seed };
        let contest = Contest::new(circuit, &start)?;
        let contest = if plan.has_contact { contest } else { contest.without_contact() };
        Ok(Running { rules: Rules::Mixed(Box::new(contest)), began: 0, names: Vec::new() })
    }

    pub(super) fn race(&self) -> &Race {
        match &self.rules {
            Rules::People { race, .. } => race,
            Rules::Mixed(contest) => contest.race(),
        }
    }

    pub(super) fn field(&self) -> &Field {
        match &self.rules {
            Rules::People { field, .. } => field,
            Rules::Mixed(contest) => contest.field(),
        }
    }

    /// `orders` has one for each place. The computer's drivers put theirs in, in place of what is there.
    ///
    /// Such a race would take the cars of people home once its results are open. The server ends it before that.
    pub(super) fn step(&mut self, orders: &mut [Order]) {
        match &mut self.rules {
            Rules::People { race, field } => race.step(field, orders),
            Rules::Mixed(contest) => {
                let of = |place: &usize| orders.get(*place).copied().unwrap_or(Order::NONE);
                let people: Vec<Order> = contest.people().iter().map(of).collect();
                contest.step(&people);
                for (order, given) in orders.iter_mut().zip(contest.orders()) {
                    *order = *given;
                }
            }
        }
    }

    /// A driver of the computer is out, since a player needs its place.
    pub(super) fn send_home(&mut self, place: usize) {
        if let Rules::Mixed(contest) = &mut self.rules {
            contest.send_home(place);
        }
    }
}
