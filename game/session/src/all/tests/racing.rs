//! A race in the session. What the race itself does has its tests in `sim/race` and `sim/racecraft`.

use super::*;
use super::super::engine::IDLE;
use super::super::racer::{last_about, solidity, RaceTape, Racer, RulesNow};
use super::super::OtherCar;
use race::{Fate, Kind, Level, Order, Ruling, Wish};
use racecraft::{Circuit, Contest, Seat, Start, Tyres};
use std::sync::Arc;

pub(super) fn contest(shares: &[f64], laps: u32) -> Contest {
    let track = track::parse_track(include_str!("reference.track")).unwrap();
    let circuit = Circuit::unpractised(Arc::new(track), &car());
    let mut seats = vec![Seat::Person(car())];
    seats.extend(shares.iter().map(|share| Seat::Driver(*share)));
    let grid = (0..seats.len()).rev().collect();
    Contest::new(&circuit, &Start { seats, grid, laps, tyres: Tyres::Warm, seed: 3 }).unwrap()
}

#[derive(Default)]
struct Log {
    orders: Vec<Order>,
    /// The race's hash at each end.
    ends: Vec<u64>,
}

impl RaceTape for Log {
    fn tick(&mut self, people: &[Order], _contest: &Contest) {
        assert!(people.len() == 1 && self.ends.is_empty());
        self.orders.push(people[0]);
    }

    fn finish(&mut self, contest: &Contest) {
        self.ends.push(contest.hash());
    }
}

/// As `Stage`, for a race.
struct Grid {
    racer: Racer<Log>,
    shared: Shared,
    now: u64,
}

impl Grid {
    fn new(shares: &[f64], laps: u32) -> Grid {
        Grid::of(contest(shares, laps))
    }

    fn of(contest: Contest) -> Grid {
        let racer = Racer::new(contest, Log::default(), 0).unwrap();
        let shared = Shared::new(racer.news(0), &racer);
        Grid { racer, shared, now: 0 }
    }

    fn run(&mut self, ticks: u64) {
        let end = self.now + ticks * TICK;
        while self.racer.next_turn(self.now) <= end {
            self.now = self.racer.next_turn(self.now);
            let orders = self.shared.orders.take();
            if let Some(news) = self.racer.turn(self.now, orders) {
                self.shared.publish(&news, &mut self.racer);
            }
        }
        self.now = end;
    }

    fn reading(&self) -> crate::Reading {
        self.shared.reading(self.now)
    }

    fn others(&self) -> Vec<OtherCar> {
        let mut others = Vec::new();
        self.shared.others.give(0, &mut others, self.shared.epochs);
        others
    }

    fn race(&self) -> crate::RaceNow {
        self.reading().race.unwrap()
    }

    fn until(&mut self, phase: race::Phase) {
        let end = self.now + 200_000 * TICK;
        while self.race().phase != phase {
            assert!(self.now < end);
            self.run(100);
        }
    }
}

fn full_throttle() -> RawInput {
    RawInput { throttle: 1.0, is_automatic: true, source: Source::Gamepad, ..RawInput::NONE }
}

/// The orders on the tape make the same race again, without a session.
#[test]
fn the_tape_has_all_that_the_race_follows_from() {
    let mut grid = Grid::new(&[0.8, 0.7], 1);
    grid.shared.orders.raw = full_throttle();
    grid.run(9_000);
    grid.shared.orders.wants_recovery = true;
    grid.run(1);
    grid.shared.orders.raw = RawInput { brake: 1.0, ..full_throttle() };
    grid.run(3_000);
    grid.racer.finish();
    // A second end is none.
    grid.racer.finish();
    let Log { orders, ends } = &grid.racer.tape;
    assert!(ends.len() == 1 && orders.len() as u64 == grid.racer.timing().steps && orders.len() > 11_990);
    assert!(orders.iter().filter(|order| order.wish == Wish::PutBack).count() == 1);
    let mut again = contest(&[0.8, 0.7], 1);
    for order in orders {
        again.step(&[*order]);
    }
    assert!(again.hash() == ends[0]);
}

#[test]
fn the_others_are_from_the_same_tick() {
    let mut grid = Grid::new(&[0.8, 0.7], 1);
    grid.shared.epochs = 40;
    let others = grid.others();
    assert!(others.len() == 2 && others[0].number == 1 && others[1].number == 2);
    assert!(others.iter().all(|car| car.previous == car.latest && car.latest.epoch == 40 && car.solid == 1.0));
    grid.run(6_000);
    let reading = grid.reading();
    assert!(reading.latest.tick > 5_990 && reading.latest.epoch == 40);
    for car in grid.others() {
        assert!(car.latest.tick == reading.latest.tick && car.previous.tick == reading.previous.tick);
        assert!(car.latest.body.position != car.previous.body.position);
        let runner = &grid.racer.contest.field().runners()[car.number];
        assert!(car.latest.body == runner.snapshot().body);
    }
    // The grid from behind: the player stands last.
    let race = grid.race();
    assert!(race.place() == 3 && race.standings().count() == 3 && race.laps == 1 && race.player == 0);
}

/// No tick runs, whatever the phase, and what is pressed meanwhile doesn't shift.
#[test]
fn the_whole_race_waits_in_a_pause() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.shared.orders.is_paused = true;
    grid.run(100);
    assert!(grid.race().phase == race::Phase::Ready && grid.racer.timing().steps == 0);
    for ticks in [1_000, 6_000] {
        grid.shared.orders.is_paused = false;
        grid.run(ticks);
        grid.shared.orders.is_paused = true;
        // One that was already due may still come, and then the picture gets there.
        grid.run(3);
        let (before, others) = (grid.reading(), grid.others());
        assert!(before.phase == Phase::Paused);
        grid.shared.orders.raw.shift_up += 3;
        grid.run(5_000);
        assert!(grid.reading() == before && grid.others() == others);
    }
    grid.shared.orders.is_paused = false;
    grid.run(500);
    assert!(grid.reading().latest.gear == 1 && grid.racer.clock.dropped == 0);
    // Pressed now, it does.
    grid.shared.orders.raw.shift_up += 1;
    grid.run(500);
    assert!(grid.reading().latest.gear == 2);
    // The same for the other way.
    grid.shared.orders.is_paused = true;
    grid.run(100);
    grid.shared.orders.raw.shift_down += 1;
    grid.run(100);
    grid.shared.orders.is_paused = false;
    grid.run(500);
    assert!(grid.reading().latest.gear == 2);
}

/// They would make another race of it, or a lap out of a tow.
#[test]
fn a_race_knows_no_reset_no_other_car_and_no_laps() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.shared.orders.raw = full_throttle();
    grid.run(8_000);
    let before = grid.racer.contest.field().tick();
    grid.shared.orders.wants_reset = true;
    grid.shared.orders.wants_begin = true;
    grid.shared.orders.next_car = Prepared::of(other_car(), None, Weather::Dry);
    grid.run(100);
    let reading = grid.reading();
    assert!(grid.racer.contest.field().tick() == before + 100 && reading.latest.epoch == 0 && reading.reloads == 0);
    assert!(reading.last_jump == Jump::Start && reading.race.is_some());
    grid.racer.finish();
    assert!(grid.shared.mailbox.notes().is_empty() && grid.racer.fresh_notes().is_empty());
}

/// The player is put back while driving. The shifts go on from where they were, so none comes by itself.
#[test]
fn a_player_who_is_put_back_can_shift_as_before() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.shared.orders.raw = RawInput { is_automatic: false, ..full_throttle() };
    grid.run(7_000);
    grid.shared.orders.raw.shift_up += 2;
    grid.run(1_500);
    assert!(grid.reading().latest.gear == 3);
    grid.shared.orders.wants_recovery = true;
    grid.run(1);
    let waiting = grid.reading();
    assert!(matches!(waiting.race.unwrap().fate(), Fate::Waiting { .. } | Fate::Racing));
    grid.run(6_000);
    let back = grid.reading();
    assert!(back.latest.epoch == 1 && back.last_jump == Jump::Recovery && back.race.unwrap().fate() == Fate::Racing);
    assert!(back.latest.gear == 1);
    grid.shared.orders.raw.shift_up += 1;
    grid.run(500);
    assert!(grid.reading().latest.gear == 2);
}

/// The session still answers then, but no tick runs, and the tape has its end.
#[test]
fn a_race_ends_and_stands_still() {
    let mut grid = Grid::new(&[0.9], 1);
    let race = grid.race();
    assert!(race.phase == race::Phase::Ready && race.fate() == Fate::Held && !race.are_results_open);
    grid.shared.orders.raw = full_throttle();
    grid.until(race::Phase::Racing);
    // Nobody drives a whole lap here. Without the only person, the race is over.
    grid.racer.contest.step(&[Order { wish: Wish::Leave, ..Order::NONE }]);
    // The snapshot stays as it was, engine and all, so whoever makes a sound of it has to know.
    assert!(grid.reading().has_car);
    grid.shared.news = grid.racer.news(grid.now);
    assert!(!grid.reading().has_car && grid.reading().latest.engine_speed > 0.0);
    assert!(grid.race().phase == race::Phase::Ended && grid.reading().phase == Phase::Paused);
    assert!(grid.race().fate() == Fate::Out && grid.race().standings().any(|car| car.fate == Fate::Racing));
    grid.run(10);
    assert!(grid.racer.tape.ends.len() == 1);
    let steps = grid.racer.timing().steps;
    grid.run(1_000);
    assert!(grid.racer.timing().steps == steps && grid.racer.next_turn(5) == 5 + IDLE);
    // Whoever has left isn't there for the others.
    grid.racer.player = 1;
    let mut seen = Vec::new();
    grid.racer.see_others(&mut seen);
    assert!(seen.len() == 1 && seen[0].number == 0 && !seen[0].is_there);
}

/// One that is off the road is not in the list, and one that comes back doesn't slide there.
#[test]
fn an_opponent_off_the_road_is_not_there() {
    use super::super::others::{Others, Seen};
    let snapshot = |tick: u64, epoch: u64, x: f64| {
        let mut snapshot = Runner::new(prepared(), NewTyres::Warm, Plane::FLAT, (), 0).latest;
        (snapshot.tick, snapshot.epoch, snapshot.body.position.x) = (tick, epoch, x);
        snapshot
    };
    let seen = |number: usize, is_there: bool, snapshot: Snapshot| Seen { number, is_there, snapshot, solid: 1.0, laps: None, details: None };
    let mut others = Others::new(3);
    let mut cars = Vec::new();
    others.give(0, &mut cars, 0);
    assert!(cars.is_empty());
    others.publish(|list| list.extend([seen(1, true, snapshot(1, 0, 5.0)), seen(7, false, snapshot(1, 0, 9.0))]));
    others.give(0, &mut cars, 0);
    assert!(cars.len() == 1 && cars[0].number == 1);
    others.publish(|list| {
        list.clear();
        // Another order, another car, and one that is back.
        list.extend([seen(7, true, snapshot(2, 1, 50.0)), seen(2, true, snapshot(2, 0, 3.0)), seen(1, true, snapshot(2, 0, 6.0))]);
    });
    others.give(0, &mut cars, 10);
    let places: Vec<_> = cars.iter().map(|car| (car.number, car.previous.body.position.x, car.latest.body.position.x)).collect();
    assert!(places == [(7, 50.0, 50.0), (2, 3.0, 3.0), (1, 5.0, 6.0)]);
    assert!(cars[0].previous.epoch == 11 && cars[2].latest.epoch == 10);
}

/// A turn may come before the next tick is due. What the player asked for in it isn't lost, and counts once.
#[test]
fn a_wish_waits_for_the_next_tick() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.shared.orders.raw = full_throttle();
    grid.until(race::Phase::Racing);
    let before = grid.racer.tape.orders.len();
    assert!(grid.racer.turn(grid.now + 1, Orders { wants_recovery: true, ..grid.shared.orders.take() }).is_none());
    assert!(grid.racer.turn(grid.now + 2, grid.shared.orders.take()).is_none());
    grid.run(5);
    let wishes: Vec<Wish> = grid.racer.tape.orders[before..].iter().map(|order| order.wish).collect();
    assert!(wishes[0] == Wish::PutBack && wishes[1..].iter().all(|wish| *wish == Wish::None) && wishes.len() == 5);
}

/// The devices have counted since the game began, and the session's time may be far on.
#[test]
fn presses_from_before_the_race_are_not_for_it() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.now = 3_000 * TICK;
    grid.shared.orders.raw = RawInput { shift_up: 9, shift_down: 4, is_automatic: false, ..full_throttle() };
    grid.run(20);
    let orders = &grid.racer.tape.orders;
    // It looks for orders now and then, and begins with the first ones.
    assert!(orders.len() > 10 && orders.len() < 20 && grid.racer.clock.dropped == 0);
    assert!(orders.iter().all(|order| order.input.shift_up == 0 && order.input.shift_down == 0));
}

/// The timer is the player's own, and the steering of a car that is put back begins straight.
#[test]
fn a_jump_lets_go_of_the_steering_and_says_why_it_came() {
    let mut grid = Grid::new(&[0.8], 1);
    grid.shared.orders.raw = RawInput { steering: 1.0, source: Source::Keyboard, ..full_throttle() };
    let first = grid.reading().laps;
    grid.until(race::Phase::Racing);
    grid.run(1_000);
    assert!(grid.reading().laps != first);
    let steering = |grid: &Grid| grid.racer.tape.orders.last().unwrap().input.steering.abs();
    let held = steering(&grid);
    let mut epoch = grid.reading().latest.epoch;
    for (is_faulty, jump) in [(true, Jump::Fault), (false, Jump::Recovery)] {
        let mut latest = grid.reading().latest;
        if is_faulty {
            // It waits for a place first.
            grid.racer.follow(latest, true);
        }
        epoch += 1;
        latest.epoch = epoch;
        grid.racer.follow(latest, false);
        assert!(grid.racer.news(grid.now).last_jump == jump && grid.racer.timing().faults == 1);
        // From there on it begins anew.
        let orders = grid.racer.tape.orders.len();
        grid.run(1);
        assert!(grid.racer.tape.orders.len() == orders + 1 && steering(&grid) < 0.5 * held, "{} {held}", steering(&grid));
        grid.run(500);
        epoch = grid.reading().latest.epoch;
    }
}

/// After a reset the car counts its shifts from 0 again, so none from before may come with it.
#[test]
fn whoever_begins_anew_has_no_old_shifts() {
    let raw = RawInput { shift_up: 9, shift_down: 4, ..RawInput::NONE };
    let latest = Runner::new(prepared(), NewTyres::Warm, Plane::FLAT, (), 0).latest;
    let mut hands = super::super::hands::Hands::new(&sim::info(&car()));
    hands.control(&raw, &latest);
    hands.begin(&raw);
    let input = hands.control(&raw, &latest);
    assert!(input.shift_up == 0 && input.shift_down == 0);
}

/// The player stands on the grid, and then goes backwards.
#[test]
fn the_player_hears_of_the_rules() {
    let mut grids = [Grid::new(&[0.8], 1), Grid::of(contest(&[0.8], 1).with_level(Level::Penalties).unwrap())];
    for (has_rules, grid) in [false, true].into_iter().zip(&mut grids) {
        grid.shared.orders.raw = RawInput { is_automatic: false, ..full_throttle() };
        grid.shared.orders.raw.throttle = 0.0;
        grid.until(race::Phase::Racing);
        // For a race over one lap.
        let limit = if has_rules { 13 } else { 0 };
        let none = RulesNow { has_penalties: has_rules, limit, ..RulesNow::NONE };
        assert!(grid.race().rules == none);
        grid.run(12_000);
        assert!(grid.race().rules == RulesNow { is_see_through: has_rules, ..none });
        // Near the player, others see it less.
        let field = grid.racer.contest.field();
        let place = field.runners()[0].snapshot().body.position;
        let solid = |from: Option<Vec3>| solidity(field, 0, from);
        let expected = if has_rules { [0.2, 0.5, 0.5] } else { [1.0; 3] };
        assert!([solid(Some(place)), solid(Some(place + vec3(30.0, 0.0, 0.0))), solid(None)] == expected);
        assert!(solidity(field, 1, Some(place)) == 1.0);
        grid.shared.orders.raw.shift_down += 2;
        grid.run(500);
        grid.shared.orders.raw.throttle = 0.5;
        grid.run(5_000);
        assert!(grid.reading().latest.gear == -1 && grid.race().rules.is_wrong_way == has_rules);
    }
}

#[test]
fn a_ruling_about_somebody_else_is_not_for_the_player() {
    let ruling = |number: u32, car: usize| Ruling { number, time: 0, car, kind: Kind::Gain { seconds: 1.0 } };
    let rulings = [ruling(1, 0), ruling(2, 1), ruling(3, 0), ruling(4, 2)];
    assert!(last_about(&rulings, 0) == Some(rulings[2]) && last_about(&rulings, 1) == Some(rulings[1]));
    assert!(last_about(&rulings, 3).is_none() && last_about(&[], 0).is_none());
}
