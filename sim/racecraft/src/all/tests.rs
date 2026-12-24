//! On the oval of `simlab/physics`, with a line that nobody has practised. Whole races on the real track are for
//! `simlab/race`.

use std::sync::Arc;

use race::{Fate, Order, Phase, Refusal, Wish};
use sim::Car;
use tb_types::ControlInput;

use super::pilot::View;
use super::sights::Sight;
use super::*;

fn car() -> Car {
    car_file::parse_car(include_str!("tests/reference.car")).unwrap()
}

fn oval() -> Circuit {
    let track = track::parse_track(include_str!("tests/reference.track")).unwrap();
    Circuit::unpractised(Arc::new(track), &car())
}

/// A person on the last place of the grid, behind opponents with these shares.
fn start(shares: &[f64], laps: u32) -> Start {
    let mut seats = vec![Seat::Person(car())];
    seats.extend(shares.iter().map(|&share| Seat::Driver(share)));
    let grid = (0..seats.len()).rev().collect();
    Start { seats, grid, laps, tyres: Tyres::Warm, seed: 5 }
}

/// The person drives as an opponent would after the finish.
fn drive(contest: &mut Contest) {
    let own = contest.order_of(0);
    contest.step(&[own]);
}

/// Two opponents and a person, from the grid to the end. All finish, and afterwards the person's car is driven on.
#[test]
fn a_whole_race() {
    let circuit = oval();
    let mut contest = Contest::new(&circuit, &start(&[0.9, 0.8], 1)).unwrap();
    assert!(contest.people() == [0]);
    let mut contacts = 0;
    while contest.field().phase() != Phase::Over {
        drive(&mut contest);
        contacts += contest.field().together().touches().len();
        assert!(contest.field().time() < 120_000);
    }
    assert!(contacts == 0);
    let is_home = |contest: &Contest, seat: usize| matches!(contest.field().runners()[seat].fate(), Fate::Finished(_));
    assert!((0..3).all(|seat| is_home(&contest, seat)) && contest.field().order() == [2, 1, 0]);
    // Nobody is awaited any more, so it ends with the results.
    while contest.field().phase() != Phase::Ended {
        drive(&mut contest);
    }
    assert!(contest.field().are_results_open());
}

/// An opponent drives home slowly. The person stops on the way, so that the race goes on.
#[test]
fn finished_opponents_slow_down() {
    let mut contest = Contest::new(&oval(), &start(&[0.95], 1)).unwrap();
    // The speed in the first bend, in the race and after it.
    let mut speeds = Vec::new();
    let mut last = 0.0;
    while speeds.len() < 2 {
        let mut own = contest.order_of(0);
        if contest.field().runners()[0].progress().metres() > 600.0 {
            own.input = ControlInput { throttle: 0.0, brake: 1.0, ..own.input };
        }
        contest.step(&[own]);
        assert!(contest.field().time() < 120_000);
        let runner = &contest.field().runners()[1];
        let distance = runner.place().unwrap().distance;
        if last < 270.0 && distance >= 270.0 && distance < 300.0 {
            speeds.push(runner.snapshot().body.velocity.length());
        }
        last = distance;
    }
    assert!(matches!(contest.field().runners()[1].fate(), Fate::Finished(_)) && speeds[1] < 0.95 * speeds[0], "{speeds:?}");
}

/// Once the results are open, a driver takes the person's car. No gear jumps, and it stays on the road.
#[test]
fn a_driver_takes_over_after_the_results() {
    let circuit = oval();
    // The second one is far too slow to be home within a minute.
    let mut contest = Contest::new(&circuit, &start(&[0.05], 1)).unwrap();
    while contest.field().phase() != Phase::Over {
        drive(&mut contest);
        assert!(contest.field().time() < 120_000);
        if contest.field().runners()[1].is_on_road() && contest.field().time() == 1 {
            // It would hold up the person.
            contest.pilots[1] = None;
        }
    }
    let shifts = contest.orders()[0].input.shift_up;
    assert!(shifts > 0);
    // The one who takes over hasn't driven yet.
    contest.pilots[0] = Contest::new(&circuit, &start(&[0.05], 1)).unwrap().pilots[0].take();
    // The hands are off already.
    let still = Order { input: ControlInput { shift_up: shifts, ..ControlInput::NONE }, wish: Wish::None };
    while !contest.field().are_results_open() {
        contest.step(&[still]);
        assert!(!contest.is_handed_over[0]);
    }
    let gear = contest.field().states()[0].powertrain.gear;
    for _ in 0..300 {
        contest.step(&[still]);
        let now = contest.field().states()[0].powertrain.next_gear;
        assert!(contest.is_handed_over[0] && (now - gear).abs() <= 1, "from {gear} to {now}");
    }
    let before = contest.field().states()[0].chassis.position;
    for _ in 0..20_000 {
        contest.step(&[still]);
    }
    let runner = &contest.field().runners()[0];
    assert!((contest.field().states()[0].chassis.position - before).length() > 50.0);
    assert!(runner.is_on_road() && runner.place().unwrap().offset.abs() < 6.5);
    // They can still leave, which ends the race.
    contest.step(&[Order { wish: Wish::Leave, ..still }]);
    assert!(contest.field().phase() == Phase::Ended);
}

/// Equal orders give equal races, and other ones others.
#[test]
fn races_can_be_compared() {
    let circuit = oval();
    let run = |start: &Start, throttle: f64| {
        let mut contest = Contest::new(&circuit, start).unwrap();
        let input = ControlInput { throttle, ..ControlInput::NONE };
        for _ in 0..20_000 {
            contest.step(&[Order { input, wish: Wish::None }]);
        }
        contest.hash()
    };
    let usual = start(&[0.9, 0.8], 1);
    let hash = run(&usual, 0.5);
    assert!(hash == run(&usual, 0.5));
    assert!(hash != run(&usual, 0.500001));
    assert!(hash != run(&Start { seed: 6, ..usual.clone() }, 0.5));
    assert!(hash != run(&Start { tyres: Tyres::Cold, ..usual.clone() }, 0.5));
    assert!(hash != run(&start(&[0.9, 0.81], 1), 0.5));
}

/// What a driver knows counts too, even before it does anything with it.
#[test]
fn the_hash_has_the_drivers_memory() {
    let mut contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
    for _ in 0..5_000 {
        contest.step(&[]);
    }
    let hash = contest.hash();
    contest.sights.keep(&contest.field, contest.circuit.track());
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.pilots[1].as_mut().unwrap().take_over(&ControlInput { steering: 0.25, ..ControlInput::NONE });
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.is_handed_over[0] = true;
    assert!(contest.hash() != hash);
}

/// A race that can't be held is refused, as `race` does it.
#[test]
fn a_bad_start_is_refused() {
    let bad = Start { grid: vec![0], ..start(&[0.9], 1) };
    assert!(Contest::new(&oval(), &bad).err() == Some(Refusal::Grid));
    let empty = Start { seats: vec![Seat::Empty], grid: vec![], ..bad };
    assert!(Contest::new(&oval(), &empty).err() == Some(Refusal::Cars));
}

/// Everybody is seen where they were 0.2 s ago, moved on.
#[test]
fn sights_are_late() {
    let mut contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
    let mut past = Vec::new();
    for _ in 0..9_000 {
        contest.step(&[]);
        let runner = &contest.field().runners()[1];
        past.push((runner.place().unwrap(), runner.snapshot().body.velocity.length()));
    }
    let (then, speed) = past[past.len() - 200];
    let sight = contest.sights.of(1).unwrap();
    assert!(speed > 10.0 && (sight.speed - speed).abs() < 0.5);
    assert!((sight.distance - then.distance - 0.2 * sight.speed).abs() < 1e-9 && sight.offset == then.offset);
    // Who has left the road is gone a little later.
    contest.step(&[Order { wish: Wish::Leave, ..Order::NONE }]);
    assert!(contest.sights.of(0).is_some() && !contest.field().runners()[0].is_on_road());
    for _ in 0..200 {
        contest.sights.keep(&contest.field, contest.circuit.track());
    }
    assert!(contest.sights.of(0).is_none() && contest.sights.of(1).is_some());
}

/// Calls the opponent's driver for a car that stays where it is, and gives its wishes with their ticks.
fn wishes(contest: &mut Contest, ticks: usize, has_rolled_over: bool, others: &[Sight]) -> Vec<(usize, Wish)> {
    let mut wishes = Vec::new();
    for tick in 1..ticks + 1 {
        let view = View { circuit: &contest.circuit, runner: &contest.field.runners()[1], has_rolled_over, others };
        let order = contest.pilots[1].as_mut().unwrap().order(&view);
        if order.wish != Wish::None {
            wishes.push((tick, order.wish));
        }
    }
    wishes
}

/// Stuck for 10 s, it asks to be put back, three times in a race. Then it gives up.
#[test]
fn who_is_stuck_asks_for_help() {
    let expected: Vec<(usize, Wish)> =
        [Wish::PutBack, Wish::PutBack, Wish::PutBack, Wish::Leave].iter().enumerate().map(|(i, &wish)| (10_000 * (i + 1), wish)).collect();
    for has_rolled_over in [false, true] {
        let mut contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
        let found = wishes(&mut contest, 40_000, has_rolled_over, &[]);
        assert!(found.iter().map(|wish| wish.1).eq(expected.iter().map(|wish| wish.1)));
        for (one, other) in found.iter().zip(&expected) {
            assert!(one.0.abs_diff(other.0) <= 1, "{found:?}");
        }
    }
}

/// Behind a car that stands, it stands too and neither goes backwards nor asks for help. On its roof it does.
#[test]
fn a_queue_isnt_being_stuck() {
    let mut contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
    let own = contest.field.runners()[1].place().unwrap();
    let ahead = Sight { distance: own.distance + 4.5, offset: own.offset, speed: 0.0 };
    assert!(wishes(&mut contest, 30_000, false, &[ahead]).is_empty());
    let view = View { circuit: &contest.circuit, runner: &contest.field.runners()[1], has_rolled_over: false, others: &[ahead] };
    let input = contest.pilots[1].as_mut().unwrap().order(&view).input;
    assert!(input.throttle == 0.0 && input.brake > 0.0 && input.shift_down == 0, "{input:?}");
    assert!(wishes(&mut contest, 10_000, true, &[ahead]).len() == 1);
}

/// It goes backwards when it is stuck, but not with somebody right behind it.
#[test]
fn it_reverses_only_with_room() {
    let shifts_down = |others: &dyn Fn(f64, f64) -> Vec<Sight>| {
        let mut contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
        let own = contest.field.runners()[1].place().unwrap();
        let others = others(own.distance, own.offset);
        wishes(&mut contest, 3_000, false, &others);
        let view = View { circuit: &contest.circuit, runner: &contest.field.runners()[1], has_rolled_over: false, others: &others };
        contest.pilots[1].as_mut().unwrap().order(&view).input.shift_down > 0
    };
    let at = |behind: f64, aside: f64| {
        move |distance: f64, offset: f64| vec![Sight { distance: distance - behind, offset: offset + aside, speed: 0.0 }]
    };
    assert!(shifts_down(&|_, _| Vec::new()));
    assert!(!shifts_down(&at(6.0, 0.0)) && !shifts_down(&at(13.0, 0.5)));
    assert!(shifts_down(&at(15.0, 0.0)) && shifts_down(&at(6.0, 4.0)));
}

/// It follows a slower car, and stops behind one that brakes as hard as it can, whether that is quick or slow.
#[test]
fn it_brakes_for_the_car_ahead() {
    let circuit = oval();
    // The person is ahead this time.
    let ahead = Start { grid: vec![0, 1], ..start(&[0.95], 3) };
    let mut speeds = Vec::new();
    for turn in 0..6 {
        let mut contest = Contest::new(&circuit, &ahead).unwrap();
        let from = 33_000 + 2_500 * turn;
        for tick in 0..from + 8_000 {
            let mut own = contest.order_of(0);
            if tick == from {
                speeds.push(contest.field().states()[0].chassis.velocity.length());
            }
            if tick >= from {
                own.input = ControlInput { throttle: 0.0, brake: 1.0, ..own.input };
            }
            contest.step(&[own]);
            assert!(contest.field().together().touches().is_empty(), "in tick {tick}, braking from {from}");
        }
        let metres = |seat: usize| contest.field().runners()[seat].progress().metres();
        let gap = metres(0) - metres(1);
        assert!(contest.field().states()[1].chassis.velocity.length() < 0.1 && gap > 4.0 && gap < 9.0, "{gap}");
    }
    speeds.sort_by(f64::total_cmp);
    assert!(speeds[0] < 22.0 && speeds[5] > 35.0, "{speeds:?}");
}

#[test]
fn a_field_is_spread_around_its_strength() {
    for count in 0..12 {
        for strength in [0.0, 35.0, 50.0, 100.0] {
            let mut shares = field_of(strength, count, 3);
            assert!(shares.len() == count && shares == field_of(strength, count, 3));
            shares.sort_by(f64::total_cmp);
            let middle = 0.6 + 0.004 * strength;
            for share in &shares {
                assert!((share - middle).abs() < 0.0401 && *share <= 1.0);
            }
            if count > 1 && strength < 90.0 {
                assert!((shares[0] + 0.04 - middle).abs() < 1e-9 && (shares[count - 1] - 0.04 - middle).abs() < 1e-9);
            }
        }
    }
    assert!((0..20).any(|seed| field_of(50.0, 11, seed) != field_of(50.0, 11, 3)));
    assert!(field_of(-9.0, 1, 1) == [0.6] && field_of(f64::NAN, 1, 1) == [0.6] && field_of(900.0, 1, 1) == [1.0]);
}
