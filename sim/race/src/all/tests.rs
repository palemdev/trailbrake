//! On the oval of `simlab/physics`, which is 954 m long, with sectors from 320 and 640 m. The cars are mostly put where
//! the test needs them, since how they drive there makes no difference to the rules.

use std::sync::Arc;

use math::ZERO;
use sim::{Car, State};
use tb_types::{ControlInput, Fault};
use track::Track;

use super::progress::{Gates, Progress};
use super::*;

mod back;
mod faults;
mod finish;
mod laps;
mod phases;

const FULL_THROTTLE: ControlInput = ControlInput { throttle: 1.0, ..ControlInput::NONE };
const SECTORS: [f64; 3] = [0.0, 320.0, 640.0];

fn car() -> Car {
    car_file::parse_car(include_str!("tests/reference.car")).unwrap()
}

fn oval() -> Arc<Track> {
    Arc::new(track::parse_track(include_str!("tests/reference.track")).unwrap())
}

fn entry(is_awaited: bool) -> Option<Entry> {
    let car = car();
    Some(Entry { treads: car.new_tyres(), car, is_awaited })
}

/// So many cars of two laps, which start in their order. The race waits for the first `awaited` of them.
fn race(count: usize, awaited: usize) -> Race {
    let entries: Vec<Option<Entry>> = (0..count).map(|place| entry(place < awaited)).collect();
    let grid: Vec<usize> = (0..count).collect();
    Race::new(oval(), &entries, 2, &grid, 1).unwrap()
}

/// A field in which the lights have just gone out.
fn started(race: &Race) -> Field {
    let mut field = race.begin();
    while field.phase() != Phase::Racing {
        race.step(&mut field, &[]);
    }
    field
}

fn run(race: &Race, field: &mut Field, ticks: u64) {
    for _ in 0..ticks {
        race.step(field, &[]);
    }
}

fn wishes(count: usize, whose: &[(usize, Wish)]) -> Vec<Order> {
    let mut orders = vec![Order::NONE; count];
    for (place, wish) in whose {
        orders[*place].wish = *wish;
    }
    orders
}

/// Puts a car at `at` m since the line, on the centreline and with this speed, as if it had driven there.
fn put(race: &Race, field: &mut Field, place: usize, at: f64, speed: f64) {
    let centre = race.track().centre(at);
    let mut state = sim::standing(&race.cars[place], race.track(), centre.position, centre.forward);
    state.tick = field.tick;
    state.chassis.velocity = centre.forward * speed;
    let radius = 0.3;
    state.powertrain.wheel_spin = [speed / radius; 4];
    field.states[place] = state;
    let runner = &mut field.runners[place];
    let mut progress = Progress::new(-GRID_GAP);
    let mut to = -GRID_GAP;
    while to < at {
        to = (to + 4.0).min(at);
        progress.go_to(to.rem_euclid(race.gates.length), &race.gates);
    }
    if at < -GRID_GAP {
        progress = Progress::new(at);
    }
    (runner.progress, runner.good) = (progress, at);
    runner.snapshot = runner.observer.begin(&race.cars[place], race.track(), &field.states[place]);
}

fn spoil(state: &mut State) {
    state.fault = Some(Fault::NotFinite);
}

fn fates(field: &Field) -> Vec<Fate> {
    field.runners().iter().map(|runner| runner.fate()).collect()
}

fn has_finished(field: &Field, place: usize) -> bool {
    matches!(field.runners()[place].fate(), Fate::Finished(_))
}

fn is_waiting(field: &Field, place: usize) -> bool {
    matches!(field.runners()[place].fate(), Fate::Waiting { .. })
}

/// Two laps of the oval.
fn goal(race: &Race) -> f64 {
    2.0 * race.gates.length
}

#[test]
fn only_a_race_that_can_be_held_begins() {
    let refusal = |entries: &[Option<Entry>], laps: u32, grid: &[usize]| {
        Race::new(oval(), entries, laps, grid, 1).err()
    };
    let two = [entry(true), entry(false)];
    assert!(refusal(&two, 3, &[1, 0]).is_none());
    assert!(refusal(&[], 3, &[]) == Some(Refusal::Cars));
    assert!(refusal(&[None, None], 3, &[]) == Some(Refusal::Cars));
    assert!(refusal(&vec![entry(true); 17], 3, &(0..17).collect::<Vec<usize>>()) == Some(Refusal::Cars));
    assert!(refusal(&vec![entry(true); 16], 3, &(0..16).collect::<Vec<usize>>()).is_none());
    for laps in [0, 101] {
        assert!(refusal(&two, laps, &[0, 1]) == Some(Refusal::Laps));
    }
    for grid in [&[0][..], &[0, 0], &[0, 1, 1], &[0, 2], &[0, 1, 2], &[]] {
        assert!(refusal(&two, 3, grid) == Some(Refusal::Grid), "{grid:?}");
    }
    // An empty place isn't on the grid.
    assert!(refusal(&[entry(true), None], 3, &[0, 1]) == Some(Refusal::Grid));
    assert!(refusal(&[entry(true), None], 3, &[0]).is_none());
    let mut bad = two.clone();
    bad[1].as_mut().unwrap().car.chassis.sprung_mass = -1.0;
    assert!(refusal(&bad, 3, &[0, 1]) == Some(Refusal::Car(1)));
    let mut bad = two.clone();
    bad[0].as_mut().unwrap().treads[2].wear = f64::NAN;
    assert!(refusal(&bad, 3, &[0, 1]) == Some(Refusal::Car(0)));
}

/// 16 cars stand 8 m apart, by turns in the left and in the right half of the road.
#[test]
fn the_grid_has_its_order() {
    let entries = vec![entry(true); 16];
    let grid: Vec<usize> = (0..16).rev().collect();
    let race = Race::new(oval(), &entries, 1, &grid, 1).unwrap();
    let field = race.begin();
    assert!(field.order() == grid);
    for (row, &place) in grid.iter().enumerate() {
        let runner = &field.runners()[place];
        let at = runner.place().unwrap();
        let metres = -8.0 * (row + 1) as f64;
        assert!(runner.progress().metres() == metres && runner.fate() == Fate::Held && runner.is_on_road());
        assert!((race.gates.between(0.0, at.distance) - metres).abs() < 0.2, "{at:?}");
        // The last ones stand in the banked bend, where the middle of a car isn't right above the place on the ground.
        let width = race.track().centre(metres).width_left;
        assert!(row > 11 || (at.offset - if row % 2 == 0 { 0.5 } else { -0.5 } * width).abs() < 0.1, "{at:?}");
        assert!(field.states()[place].chassis.velocity == ZERO);
    }
}

/// The others get the same bits as if there were no such place, wherever it is.
#[test]
fn an_empty_place_changes_nothing() {
    let orders = |place: usize| Order { input: FULL_THROTTLE, ..wishes(3, &[])[place] };
    let full = race(2, 1);
    let gap = Race::new(oval(), &[entry(true), None, entry(false)], 2, &[0, 2], 1).unwrap();
    let (mut one, mut other) = (full.begin(), gap.begin());
    for _ in 0..12_000 {
        full.step(&mut one, &[orders(0), orders(1)]);
        gap.step(&mut other, &[orders(0), orders(1), orders(2)]);
    }
    assert!(one.states()[0] == other.states()[0] && one.states()[1] == other.states()[2]);
    assert!(one.runners()[1].progress() == other.runners()[2].progress());
    assert!(other.runners()[1].fate() == Fate::Empty && !other.runners()[1].is_on_road());
    assert!(other.order().len() == 2 && gap.car(1).is_none() && gap.car(2).is_some());
}

/// Equal orders give equal races, and the hash tells of a difference in anything that lasts.
#[test]
fn the_hash_tells_races_apart() {
    let race = race(3, 1);
    let drive = |change: &dyn Fn(&mut Field)| {
        let mut field = started(&race);
        run(&race, &mut field, 500);
        change(&mut field);
        field.hash()
    };
    let same = drive(&|_| {});
    assert!(same == drive(&|_| {}));
    let changes: [&dyn Fn(&mut Field); 14] = [
        &|field| field.tick += 1,
        &|field| field.phase = Phase::Over,
        &|field| field.since += 1,
        &|field| field.lights_out += 1,
        &|field| field.is_flag_out = true,
        &|field| field.first_home = Some(0),
        &|field| field.has_left[2] = true,
        &|field| field.runners[1].is_on_road = false,
        &|field| field.runners[1].fate = Fate::Waiting { since: 0 },
        &|field| field.runners[1].good += 1.0,
        &|field| field.runners[1].recent_faults[0] = Some(0),
        &|field| field.runners[1].snapshot.epoch += 1,
        &|field| field.runners[1].progress.put(3.0),
        &|field| field.states[2].tick += 1,
    ];
    for (i, change) in changes.iter().enumerate() {
        assert!(drive(change) != same, "{i}");
    }
}

/// Whatever the orders are, nothing panics, and nobody is in two places of the order.
#[test]
fn any_orders_are_fine() {
    let race = race(5, 2);
    for seed in 0..4 {
        let mut dice = Dice::new(seed);
        let mut field = race.begin();
        let mut orders = wishes(5, &[]);
        for tick in 0..40_000 {
            if tick % 50 == 0 {
                for order in &mut orders {
                    let numbers = [-1.0, 1.0, 0.5, 0.0, f64::NAN, f64::INFINITY, 1e300];
                    let mut number = || numbers[dice.below(7) as usize];
                    order.input = ControlInput { steering: number(), throttle: number(), brake: number(), ..order.input };
                    order.input.shift_up = order.input.shift_up.wrapping_add(dice.below(3) as u32);
                    order.input.shift_down = dice.number() as u32;
                    order.wish = match dice.below(2000) {
                        0 => Wish::Leave,
                        1..100 => Wish::PutBack,
                        _ => Wish::None,
                    };
                }
            }
            if dice.below(2000) == 0 {
                spoil(&mut field.states[dice.below(5) as usize]);
            }
            race.step(&mut field, &orders);
            let mut order = field.order().to_vec();
            order.sort();
            assert!(order == [0, 1, 2, 3, 4]);
        }
    }
}
