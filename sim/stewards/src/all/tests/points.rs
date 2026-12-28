//! Each row of the table, just met and just missed, and what counts once.

use super::super::points::*;
use super::super::{Blow, MOST_CARS};

const FINE: Ride = Ride { counts: true, ..Ride::NOWHERE };

/// Three cars in a race of three laps, whose limit is 19.
struct World {
    points: Points,
    rides: [Ride; 3],
    time: u64,
}

impl World {
    fn new() -> World {
        World { points: Points::new(3, 3), rides: [FINE; 3], time: 0 }
    }

    fn step(&mut self, blows: &[Blow]) {
        self.time += 1;
        self.points.see(self.time, &self.rides, blows);
    }

    fn run(&mut self, ticks: u64) {
        (0..ticks).for_each(|_| self.step(&[]));
    }

    fn hit(&mut self, a: usize, b: usize, speed: f64) {
        self.step(&[Blow { cars: [a, b], speed }]);
    }

    fn wall(&mut self, speed: f64) {
        self.rides[0].wall = speed;
        self.step(&[]);
        self.rides[0].wall = 0.0;
    }

    fn lose(&mut self, ticks: u64) {
        self.rides[0].is_lost = true;
        self.run(ticks);
        self.rides[0].is_lost = false;
    }

    fn go(&mut self, ground: Ground, ticks: u64) {
        self.rides[0].ground = ground;
        self.run(ticks);
    }

    fn all(&self) -> [u32; 3] {
        [0, 1, 2].map(|car| self.points.of(car))
    }
}

fn after(change: impl FnOnce(&mut World)) -> [u32; 3] {
    let mut world = World::new();
    change(&mut world);
    world.all()
}

#[test]
fn both_cars_get_the_points_of_a_contact() {
    assert_eq!(after(|world| world.hit(0, 2, 1.49)), [0, 0, 0]);
    assert_eq!(after(|world| world.hit(0, 2, 1.5)), [2, 0, 2]);
    assert_eq!(after(|world| world.hit(2, 0, 2.99)), [2, 0, 2]);
    assert_eq!(after(|world| world.hit(2, 0, 3.0)), [4, 0, 4]);
}

#[test]
fn a_wall_counts_from_its_speed_on() {
    assert_eq!(after(|world| world.wall(1.99)), [0, 0, 0]);
    assert_eq!(after(|world| world.wall(2.0)), [2, 0, 0]);
}

#[test]
fn losing_the_car_counts_once_for_each_time() {
    assert_eq!(after(|world| world.lose(1)), [2, 0, 0]);
    assert_eq!(after(|world| world.lose(9_000)), [2, 0, 0]);
    let twice = |apart: u64| {
        after(|world| {
            world.lose(5_000);
            world.run(apart);
            world.lose(1);
        })
    };
    assert_eq!(twice(999), [2, 0, 0]);
    assert_eq!(twice(1_000), [4, 0, 0]);
}

#[test]
fn leaving_the_road_counts_once_for_each_time() {
    assert_eq!(after(|world| world.go(Ground::Beside, 299)), [0, 0, 0]);
    assert_eq!(after(|world| world.go(Ground::Beside, 300)), [1, 0, 0]);
    assert_eq!(after(|world| world.go(Ground::Beside, 60_000)), [1, 0, 0]);
    // On the road for a moment, it begins anew if it hasn't counted, and is the same time if it has.
    let twice = |first: u64, apart: u64| {
        after(|world| {
            world.go(Ground::Beside, first);
            world.go(Ground::Road, apart);
            world.go(Ground::Beside, 299);
            world.go(Ground::Beside, 1);
        })
    };
    assert_eq!(after(|world| [299, 1, 299].iter().enumerate().for_each(|(i, &ticks)| world.go([Ground::Beside, Ground::Road][i % 2], ticks))), [0, 0, 0]);
    assert_eq!(twice(5_000, 999), [1, 0, 0]);
    assert_eq!(twice(5_000, 1_000), [2, 0, 0]);
    // In the air it is still beside the road, but that doesn't count by itself.
    let over = |air: u64, beside: u64| {
        after(|world| {
            world.go(Ground::Beside, 200);
            world.go(Ground::Air, air);
            world.go(Ground::Beside, beside);
        })
    };
    assert_eq!((over(500, 99), over(500, 100)), ([0, 0, 0], [1, 0, 0]));
}

#[test]
fn the_worst_within_three_seconds_counts() {
    // Hit, lost, off and at a wall.
    let mut world = World::new();
    world.hit(0, 1, 3.5);
    world.lose(500);
    world.go(Ground::Beside, 400);
    world.wall(8.0);
    assert_eq!(world.all(), [4, 4, 0]);
    // It is worse only later, and stays one charge.
    let mut world = World::new();
    world.go(Ground::Beside, 300);
    world.wall(2.5);
    assert_eq!(world.all(), [2, 0, 0]);
    world.hit(0, 1, 3.5);
    assert_eq!(world.all(), [4, 4, 0]);
    let charge = Charge { number: 1, time: 300, what: What::Contact { other: 1, speed: 3.5 }, points: 4 };
    assert_eq!(world.points.last(0), Some(&charge));
}

#[test]
fn after_three_seconds_the_next_one_counts() {
    let twice = |apart: u64| {
        after(|world| {
            world.hit(0, 1, 3.5);
            // Light contact neither counts nor makes it last longer.
            (1..apart).for_each(|_| world.hit(0, 1, 1.0));
            world.hit(0, 1, 3.5);
        })
    };
    assert_eq!(twice(2_999), [4, 4, 0]);
    assert_eq!(twice(3_000), [8, 8, 0]);
    // The 3 s don't begin anew with each hit.
    let often = after(|world| {
        for _ in 0..4 {
            world.hit(0, 1, 2.0);
            world.run(999);
        }
    });
    assert_eq!(often, [4, 4, 0]);
}

#[test]
fn one_other_car_brings_half_of_the_limit_at_most() {
    let mut world = World::new();
    for _ in 0..5 {
        world.hit(0, 1, 9.0);
        world.run(3_000);
    }
    assert_eq!(world.all(), [9, 9, 0]);
    // What else happens counts, also in the same 3 s and in place of a contact that brings nothing more.
    world.hit(0, 1, 9.0);
    world.lose(1);
    assert_eq!(world.all(), [11, 9, 0]);
    world.run(3_000);
    world.hit(0, 2, 9.0);
    assert_eq!(world.all(), [15, 9, 4]);
    assert!(!world.points.is_at_limit(0));
    world.run(3_000);
    world.hit(0, 2, 9.0);
    assert_eq!(world.all(), [19, 9, 8]);
    assert!(world.points.is_at_limit(0));
}

/// A worse thing takes the place of a contact, so that contact no longer counts towards the half.
#[test]
fn what_was_replaced_leaves_room() {
    let mut world = World::new();
    world.hit(0, 1, 2.0);
    world.hit(0, 2, 3.0);
    assert_eq!(world.all(), [4, 2, 4]);
    for _ in 0..3 {
        world.run(3_000);
        world.hit(0, 1, 9.0);
    }
    assert_eq!(world.all(), [13, 9, 4]);
}

#[test]
fn nothing_counts_for_whoever_does_not_race() {
    let mut world = World::new();
    world.rides[0] = Ride { counts: false, is_lost: true, ground: Ground::Beside, wall: 9.0, ..FINE };
    world.run(5_000);
    world.hit(0, 1, 9.0);
    assert_eq!(world.all(), [0, 4, 0]);
    // It was off for long, but not since it counts again.
    world.rides[0] = FINE;
    world.go(Ground::Beside, 299);
    assert_eq!(world.points.of(0), 0);
    world.run(1);
    assert_eq!(world.points.of(0), 1);
    // Before the lights go out.
    let mut points = Points::new(2, 3);
    points.see(0, &[Ride { is_lost: true, wall: 9.0, ..FINE }; 2], &[Blow { cars: [0, 1], speed: 9.0 }]);
    assert_eq!((points.of(0), points.of(1)), (0, 0));
}

#[test]
fn being_put_back_costs_nothing() {
    let mut world = World::new();
    world.go(Ground::Beside, 299);
    world.rides[0].epoch += 1;
    world.run(299);
    assert_eq!(world.points.of(0), 0);
    world.run(1);
    assert_eq!(world.points.of(0), 1);
}

#[test]
fn the_limit_grows_with_the_laps() {
    assert_eq!([0, 3, 5, 10].map(limit_for), [10, 19, 25, 40]);
    assert_eq!(limit_for(u32::MAX), u32::MAX);
}

#[test]
fn takes_any_numbers() {
    let mut points = Points::new(20, 1);
    for wrong in [f64::NAN, f64::INFINITY, -1e300] {
        let rides = [Ride { wall: wrong, ..FINE }; 20];
        let blows = [[0, 1], [3, 3], [2, 99], [15, 16]].map(|cars| Blow { cars, speed: wrong });
        for time in [1, 90_000, 5, u64::MAX] {
            points.see(time, &rides, &blows);
        }
    }
    assert_eq!((points.of(MOST_CARS), points.last(MOST_CARS)), (0, None));
    points.see(1, &[], &[Blow { cars: [0, 1], speed: 9.0 }]);
}
