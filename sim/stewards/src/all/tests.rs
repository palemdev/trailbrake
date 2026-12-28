//! Made-up cars on a round track of 3 km, which drive at 50 m/s unless a test says otherwise.

use super::*;

mod contact;
mod detour;
mod flags;
mod points;
mod reference;
mod shield;

const LENGTH: f64 = 3_000.0;
const BUILD: Build = Build { length: 4.5, width: 2.0, brakes: 12.0 };
const SPEED: f64 = 50.0;

struct World {
    stewards: Stewards,
    cars: Vec<Seen>,
    time: u64,
}

impl World {
    /// The first car is at 0 m, and each further one 100 m behind.
    fn new(count: usize) -> World {
        World::with(count, None)
    }

    fn with(count: usize, reference: Option<&Reference>) -> World {
        let car = |i: usize| Seen {
            is_there: true,
            is_racing: true,
            is_driven: true,
            along: SPEED,
            metres: -100.0 * i as f64,
            ..Seen::NOWHERE
        };
        let mut world = World {
            stewards: Stewards::new(LENGTH, &vec![BUILD; count], reference).with_hits(),
            cars: (0..count).map(car).collect(),
            time: 0,
        };
        world.stewards.see(0, &world.cars, &[]);
        world
    }

    /// With all cars after so many m, in which each has driven cleanly.
    fn after(count: usize, metres: f64) -> World {
        let mut world = World::new(count);
        while world.cars[0].metres < metres {
            world.step(&[]);
        }
        world
    }

    fn step(&mut self, blows: &[Blow]) {
        self.time += 1;
        for car in &mut self.cars {
            car.metres += car.along * tb_types::DT;
            car.distance = car.metres.rem_euclid(LENGTH);
        }
        self.stewards.see(self.time, &self.cars, blows);
    }

    fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step(&[]);
        }
    }

    fn put(&mut self, car: usize, metres: f64) {
        self.cars[car].metres = metres;
        self.cars[car].distance = metres.rem_euclid(LENGTH);
    }

    /// As the race does it, in one tick.
    fn put_back(&mut self, car: usize, metres: f64) {
        self.put(car, metres);
        self.cars[car].epoch += 1;
        self.cars[car].along = 0.0;
    }
}

#[test]
fn takes_any_numbers() {
    for wrong in [f64::NAN, f64::INFINITY, -1e300, 1e300] {
        let mut stewards = Stewards::new(wrong, &[Build { length: wrong, width: wrong, brakes: wrong }; 20], None);
        let car = Seen {
            is_there: true,
            is_racing: true,
            is_driven: true,
            metres: wrong,
            distance: wrong,
            offset: wrong,
            along: wrong,
            slide: wrong,
            ..Seen::NOWHERE
        };
        for time in 1..100 {
            let near = Seen { metres: 1e18, distance: -4.0, ..car };
            let blows = [Blow { cars: [0, 1], speed: wrong }, Blow { cars: [3, 3], speed: 9.0 }, Blow { cars: [2, 99], speed: 9.0 }];
            stewards.see(time * 900, &[car, near, car], &blows);
        }
        assert!(stewards.rulings().iter().all(|ruling| matches!(ruling.kind, Kind::Gain { .. })));
    }
}

#[test]
fn keeps_the_last_rulings() {
    let mut world = World::new(2);
    for car in 0..MOST_RULINGS + 3 {
        world.stewards.rule(car % 2, Kind::Gain { seconds: 1.0 });
    }
    let rulings = world.stewards.rulings();
    assert_eq!((rulings.len(), rulings[0].number, rulings[MOST_RULINGS - 1].number), (MOST_RULINGS, 4, 35));
}

/// It tells of a difference in anything that a car is seen doing, also later on, once only what it remembers differs.
#[test]
fn the_hash_tells_judges_apart() {
    let watch = |change: &dyn Fn(&mut Seen), blows: &[Blow]| {
        let mut world = World::after(3, 4_000.0);
        let was = world.cars[1];
        change(&mut world.cars[1]);
        world.step(blows);
        let at_once = world.stewards.hash();
        (world.cars[1].is_there, world.cars[1].is_driven, world.cars[1].is_racing) = (true, true, true);
        (world.cars[1].is_off, world.cars[1].is_at_wall, world.cars[1].along) = (was.is_off, was.is_at_wall, was.along);
        world.step(&[]);
        [at_once, world.stewards.hash()]
    };
    let same = watch(&|_| {}, &[]);
    assert!(same == watch(&|_| {}, &[]));
    let changes: [&dyn Fn(&mut Seen); 10] = [
        &|car| car.is_there = false,
        &|car| car.is_racing = false,
        &|car| car.is_driven = false,
        &|car| car.epoch += 1,
        &|car| car.metres += 1.0,
        &|car| car.offset += 1.0,
        &|car| car.along += 1.0,
        &|car| car.slide += 0.1,
        &|car| car.is_off = true,
        &|car| car.is_at_wall = true,
    ];
    for (i, change) in changes.iter().enumerate() {
        assert!(watch(change, &[])[0] != same[0], "{i}");
    }
    // What lasts: where it was, that it was put back, off the road, at a wall, and hit.
    for i in [3, 4, 8, 9] {
        assert!(watch(changes[i], &[])[1] != same[1], "{i}");
    }
    assert!(watch(&|_| {}, &[Blow { cars: [0, 1], speed: 9.0 }])[1] != same[1]);
}
