//! A race that somebody only watches.

use super::super::engine::{Engine, Orders, IDLE};
use super::super::show::Show;
use super::super::{OtherCar, Shared, NOBODY};
use super::racing::contest;
use super::*;
use race::Fate;

/// As `Grid`, without a person.
struct Track {
    show: Show,
    shared: Shared,
    now: u64,
}

impl Track {
    fn new(shares: &[f64]) -> Track {
        let show = Show::new(contest_of(shares), 0).unwrap();
        let shared = Shared::new(show.news(0), &show);
        Track { show, shared, now: 0 }
    }

    fn run(&mut self, ticks: u64) {
        let end = self.now + ticks * TICK;
        while self.show.next_turn(self.now) <= end {
            self.now = self.show.next_turn(self.now);
            let orders: Orders = self.shared.orders.take();
            if let Some(news) = self.show.turn(self.now, orders) {
                self.shared.publish(&news, &mut self.show);
            }
        }
        self.now = end;
    }

    fn cars(&self) -> Vec<OtherCar> {
        let mut cars = Vec::new();
        self.shared.others.give(0, &mut cars, 0);
        cars
    }
}

fn contest_of(shares: &[f64]) -> racecraft::Contest {
    use racecraft::{Circuit, Contest, Seat, Start, Tyres};
    let track = track::parse_track(include_str!("reference.track")).unwrap();
    let circuit = Circuit::unpractised(std::sync::Arc::new(track), &car());
    let seats: Vec<Seat> = shares.iter().map(|share| Seat::Driver(*share)).collect();
    let grid = (0..seats.len()).collect();
    Contest::new(&circuit, &Start { seats, grid, laps: 1, tyres: Tyres::Warm, seed: 3 }).unwrap()
}

#[test]
fn all_cars_are_there_and_none_is_the_players() {
    let mut track = Track::new(&[0.8, 0.7, 0.75]);
    track.run(9_000);
    let reading = track.shared.reading(track.now);
    let race = reading.race.unwrap();
    assert!(race.player == NOBODY && race.fate() == Fate::Empty && race.phase == race::Phase::Racing);
    assert!(reading.latest.tick > 8_900 && reading.latest.epoch == 0 && track.show.timing().dropped == 0);
    let cars = track.cars();
    assert!(cars.iter().map(|car| car.number).collect::<Vec<_>>() == [0, 1, 2]);
    for car in cars {
        assert!(car.latest.tick == reading.latest.tick && car.previous.tick + 1 == car.latest.tick);
        assert!(car.latest.body.position != car.previous.body.position && car.laps.is_some());
    }
}

#[test]
fn it_waits_in_a_pause_and_ends_once_all_are_home() {
    let mut track = Track::new(&[0.9, 0.8]);
    track.shared.orders.is_paused = true;
    track.run(500);
    assert!(track.show.timing().steps == 0 && track.show.next_turn(5) == 5 + IDLE);
    track.shared.orders.is_paused = false;
    while track.shared.reading(track.now).race.unwrap().phase != race::Phase::Ended {
        assert!(track.now < 400_000 * TICK);
        track.run(1_000);
    }
    let race = track.shared.reading(track.now).race.unwrap();
    assert!(race.standings().all(|car| matches!(car.fate, Fate::Finished(_))) && race.are_results_open);
    assert!(track.cars().iter().all(|car| car.laps.unwrap().last.is_some()));
    let steps = track.show.timing().steps;
    track.run(1_000);
    assert!(track.show.timing().steps == steps);
}

#[test]
fn there_is_none_with_a_person() {
    assert!(Show::new(contest(&[0.8], 1), 0).is_none());
}
