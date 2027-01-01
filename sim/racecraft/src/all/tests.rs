//! On the oval of `simlab/physics`, with a line that nobody has practised. Whole races on the real track are for
//! `simlab/race`.

use std::sync::Arc;

use race::{Fate, Flag, Order, Phase, Reference, Refusal, Wish};
use sim::Car;
use tb_types::{Aids, ControlInput, DT};

use super::circuit::{DIVE, TARGETS, WAYS};
use super::future::{Future, Rival, STEP, STEPS};
use super::pilot::{is_lapped, is_near, laps, lets_by, look, sees, View};
use super::sights::Sight;
use super::ways::{guard, sides, Book, Desk, Prices, Room, Shortlist, Situation, Way, PARTS};
use super::*;

fn car() -> Car {
    car_file::parse_car(include_str!("tests/reference.car")).unwrap()
}

fn oval() -> Circuit {
    let track = track::parse_track(include_str!("tests/reference.track")).unwrap();
    Circuit::unpractised(Arc::new(track), &car())
}

/// How hard an opponent may hit a person who races, in m/s, as in `races limits`.
const HARD: f64 = 10.0;

/// The same for the person as they drive now: less if they are slow or stand.
fn hard(contest: &Contest) -> f64 {
    if contest.field().states()[0].chassis.velocity.length() < 8.0 { 6.0 } else { HARD }
}

/// A person on the last place of the grid, behind opponents with these shares.
fn start(shares: &[f64], laps: u32) -> Start {
    let mut seats = vec![Seat::Person(car())];
    seats.extend(shares.iter().map(|&share| Seat::Driver(share)));
    let grid = (0..seats.len()).rev().collect();
    Start { seats, grid, laps, tyres: Tyres::Warm, seed: 5 }
}

/// The person drives as an opponent would who has all the grip.
fn drive(contest: &mut Contest) {
    let own = contest.order_of(0);
    contest.step(&[own]);
}

/// Two opponents and a person, from the grid to the end. All finish, only the person is touched, and at less than `hard`, the quicker opponent gets past the
/// other one, and afterwards the person's car is driven on. Now and then the quicker one is held up for both laps, and
/// for the first one in about a third of the races. So it may happen once.
#[test]
fn a_whole_race() {
    let circuit = oval();
    let mut held_up = 0;
    for seed in 5..11 {
        let mut contest = Contest::new(&circuit, &Start { seed, ..start(&[0.9, 0.8], 2) }).unwrap();
        assert!(contest.people() == [0]);
        while contest.field().phase() != Phase::Over {
            drive(&mut contest);
            let mut touches = contest.field().together().touches().iter();
            let most = hard(&contest);
            assert!(touches.all(|touch| touch.cars.contains(&0) && touch.speed < most) && contest.field().time() < 120_000);
        }
        let is_home =
            |contest: &Contest, seat: usize| matches!(contest.field().runners()[seat].fate(), Fate::Finished(_));
        // The last one still comes home, then it ends with the results.
        while contest.field().phase() != Phase::Ended {
            drive(&mut contest);
        }
        assert!(contest.field().are_results_open() && (0..3).all(|seat| is_home(&contest, seat)));
        let order = contest.field().order();
        let place = |seat: usize| order.iter().position(|&other| other == seat);
        held_up += usize::from(place(1) > place(2));
    }
    assert!(held_up <= 1, "{held_up}");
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
    let is_home = matches!(contest.field().runners()[1].fate(), Fate::Finished(_));
    assert!(is_home && speeds[1] < 0.95 * speeds[0], "{speeds:?}");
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
    // On a server people keep their cars.
    contest = contest.keeping_people();
    contest.step(&[still]);
    assert!(!contest.is_handed_over[0]);
    contest.keeps_people = false;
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
    // A driver that gets stuck doesn't leave for them.
    let position = contest.field().runners()[0].snapshot().body.position;
    contest.pilots[0].as_mut().unwrap().hold_at(position);
    contest.step(&[still]);
    assert!(contest.field().phase() == Phase::Over);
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
    let hash = contest.hash();
    contest.futures[1].offset[STEPS] += 0.001;
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.paces[0] -= 0.01;
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.futures[0].bend += 0.001;
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.futures[0].steady.as_mut().unwrap()[STEPS] += 0.001;
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.pilots[1].as_mut().unwrap().guard();
    assert!(contest.hash() != hash);
    let hash = contest.hash();
    contest.pilots[1].as_mut().unwrap().way.before = Some((3, 7));
    assert!(contest.hash() != hash);
    contest.pilots[1].as_mut().unwrap().goes_back = true;
    let hash = contest.hash();
    contest.pilots[1].as_mut().unwrap().began_back += 0.001;
    assert!(contest.hash() != hash);
    // Between the two ticks of a decision.
    let hash = contest.hash();
    contest.pilots[1].as_mut().unwrap().shortlist = Shortlist::Best(3);
    assert!(contest.hash() != hash);
    // It ends with the place that it was for.
    let circuit = contest.circuit.clone();
    contest.pilots[1].as_mut().unwrap().begin(&circuit, 400.0, 0.0);
    assert!(contest.pilots[1].as_ref().unwrap().shortlist == Shortlist::None);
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
    let (mut past, mut most_aside) = (Vec::new(), 0.0_f64);
    for _ in 0..9_000 {
        contest.step(&[]);
        let runner = &contest.field().runners()[1];
        past.push((runner.place().unwrap(), runner.snapshot().body.velocity.length()));
        most_aside = most_aside.max(contest.sights.of(1).unwrap().aside.abs());
    }
    // It moved across the track on the way, and was seen to do so, but not yet what it did in the last 0.2 s.
    let moves = past[..past.len() - 200].windows(2).map(|two| (two[1].0.offset - two[0].0.offset).abs() / DT);
    let most = moves.fold(0.0_f64, |most, speed| most.max(speed));
    assert!(most > 0.3 && (most - most_aside).abs() < 0.1, "{most} {most_aside}");
    let (then, speed) = past[past.len() - 200];
    let sight = contest.sights.of(1).unwrap();
    assert!(speed > 10.0 && (sight.speed - speed).abs() < 0.5);
    assert!((sight.distance - then.distance - 0.2 * speed).abs() < 0.3 && sight.slows < 1.0);
    assert!((sight.offset - then.offset - 0.2 * sight.aside).abs() < 1e-9);
    // Whoever brakes is seen to do so, and taken to go on with it.
    for _ in 0..4_000 {
        drive(&mut contest);
    }
    let mut distances = Vec::new();
    for _ in 0..600 {
        contest.step(&[Order { input: ControlInput { brake: 1.0, ..Order::NONE.input }, ..Order::NONE }]);
        distances.push(contest.field().runners()[0].place().unwrap().distance);
    }
    let sight = contest.sights.of(0).unwrap();
    let speed = contest.field().runners()[0].snapshot().body.velocity.length();
    assert!(sight.slows > 5.0 && (sight.speed - speed).abs() < 0.5, "{sight:?} {speed}");
    assert!((sight.distance - distances[599]).abs() < 0.2);
    // Who has left the road is gone a little later.
    contest.step(&[Order { wish: Wish::Leave, ..Order::NONE }]);
    assert!(contest.sights.of(0).is_some() && !contest.field().runners()[0].is_on_road());
    for _ in 0..250 {
        contest.sights.keep(&contest.field, contest.circuit.track());
    }
    assert!(contest.sights.of(0).is_none() && contest.sights.of(1).is_some());
}

/// What the opponent's driver does in a tick if these are all the others.
fn asked(contest: &mut Contest, tick: u64, has_rolled_over: bool, others: &[Sight]) -> Order {
    let mut sights = vec![None, None];
    sights.extend(others.iter().map(|other| Some(*other)));
    let of = |sight: &Option<Sight>| Future::standing(0, sight.map_or(0.0, |sight| sight.offset));
    let futures: Vec<Future> = sights.iter().map(of).collect();
    let view = View {
        circuit: &contest.circuit,
        tick,
        time: contest.field().time(),
        seat: 1,
        runner: &contest.field.runners()[1],
        has_rolled_over,
        air: 1.0,
        sights: &sights,
        futures: &futures,
        lapping: None,
    };
    contest.pilots[1].as_mut().unwrap().order(&view, &mut Desk::new(&contest.circuit)).0
}

fn standing(distance: f64, offset: f64) -> Sight {
    Sight { distance, offset, speed: 0.0, aside: 0.0, slows: 0.0, slides: false, turned: 0.0 }
}

/// Calls the opponent's driver for a car that stays where it is, and gives its wishes with their ticks.
fn wishes(contest: &mut Contest, ticks: usize, has_rolled_over: bool, others: &[Sight]) -> Vec<(usize, Wish)> {
    let mut wishes = Vec::new();
    for tick in 1..ticks + 1 {
        let order = asked(contest, tick as u64, has_rolled_over, others);
        if order.wish != Wish::None {
            wishes.push((tick, order.wish));
        }
    }
    wishes
}

/// Stuck for 10 s, it asks to be put back, three times in a race. Then it gives up.
#[test]
fn who_is_stuck_asks_for_help() {
    let expected = [Wish::PutBack, Wish::PutBack, Wish::PutBack, Wish::Leave];
    let expected: Vec<(usize, Wish)> = expected.iter().enumerate().map(|(i, &wish)| (10_000 * (i + 1), wish)).collect();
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
    let ahead = standing(own.distance + 4.5, own.offset);
    assert!(wishes(&mut contest, 30_000, false, &[ahead]).is_empty());
    let input = asked(&mut contest, 30_001, false, &[ahead]).input;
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
        asked(&mut contest, 3_001, false, &others).input.shift_down > 0
    };
    let at = |behind: f64, aside: f64| {
        move |distance: f64, offset: f64| vec![standing(distance - behind, offset + aside)]
    };
    assert!(shifts_down(&|_, _| Vec::new()));
    assert!(!shifts_down(&at(6.0, 0.0)) && !shifts_down(&at(13.0, 0.5)));
    assert!(shifts_down(&at(15.0, 0.0)) && shifts_down(&at(6.0, 4.0)));
}

/// It hits a car that brakes as hard as it can at less than `HARD`, and never touches one that is slow already. And it
/// gets past it within 15 s: after a bump it may stand right behind it, and has to go back first to get round.
#[test]
fn it_brakes_for_the_car_ahead() {
    let circuit = oval();
    // The person is ahead this time.
    let ahead = Start { grid: vec![0, 1], ..start(&[0.95], 3) };
    let mut speeds = Vec::new();
    for turn in 0..6 {
        let mut contest = Contest::new(&circuit, &ahead).unwrap();
        contest.pilots[0].as_mut().unwrap().share = if turn % 2 == 0 { 0.5 } else { 0.9 };
        let from = 33_000 + 2_500 * turn;
        for tick in 0..from + 15_000 {
            let mut own = contest.order_of(0);
            if tick == from {
                speeds.push(contest.field().states()[0].chassis.velocity.length());
            }
            if tick >= from {
                own.input = ControlInput { throttle: 0.0, brake: 1.0, ..own.input };
            }
            contest.step(&[own]);
            let most = if contest.field().states()[0].chassis.velocity.length() < 8.0 { 0.0 } else { HARD };
            let mut touches = contest.field().together().touches().iter();
            assert!(touches.all(|touch| touch.speed < most), "in tick {tick}, braking from {from}");
        }
        let metres = |seat: usize| contest.field().runners()[seat].progress().metres();
        assert!(contest.field().states()[0].chassis.velocity.length() < 0.1 && metres(1) > metres(0) + 20.0);
    }
    speeds.sort_by(f64::total_cmp);
    assert!(speeds[0] < 20.0 && speeds[5] > 33.0, "{speeds:?}");
}

/// Two that are equally quick start beside each other, and get around the oval without a blow above 1 m/s.
#[test]
fn side_by_side() {
    let mut contest = Contest::new(&oval(), &start(&[0.9, 0.9, 0.88, 0.92], 2)).unwrap();
    let mut beside = 0;
    while contest.field().phase() != Phase::Over && contest.field().time() < 200_000 {
        contest.step(&[]);
        for touch in contest.field().together().touches() {
            assert!(touch.speed < 1.0, "{touch:?} in tick {}", contest.field().tick());
        }
        let metres = |seat: usize| contest.field().runners()[seat].progress().metres();
        let is_beside = |a: usize| (a + 1..5).any(|b| (metres(a) - metres(b)).abs() < 3.0 && metres(a) > 100.0);
        beside += (1..5).any(is_beside) as u32;
    }
    assert!(beside > 3_000, "{beside}");
}

/// The lanes are on the road, from right to left, and the caps leave room to brake for what follows.
#[test]
fn lanes_and_caps() {
    let circuit = oval();
    for station in 0..circuit.count() {
        let (right, left) = circuit.room(station);
        for lane in 2..TARGETS {
            assert!(circuit.targets[lane][station] > circuit.targets[lane - 1][station]);
        }
        let centre = circuit.track().centre(station as f64 * circuit.spacing());
        assert!((right + centre.width_right - 1.25).abs() < 1e-6 && (centre.width_left - left - 1.25).abs() < 1e-6);
    }
    let (slow, quick) = (circuit.caps(0.7), circuit.caps(1.0));
    let mut most = 0.0_f64;
    for target in 0..TARGETS {
        let count = circuit.count();
        for i in 0..count {
            let (here, next) = (quick[target][i], quick[target][(i + 1) % count]);
            // The stations are as far apart as on the centreline only on the lane in the middle.
            if target == 3 {
                most = most.max(0.5 * (here * here - next * next) / circuit.spacing());
            }
            assert!(slow[target][i] <= here);
        }
    }
    assert!(most > 5.0 && most < 23.0, "{most}");
}

/// What it takes somebody to do who says nothing.
#[test]
fn guesses() {
    let circuit = oval();
    let caps = circuit.caps(1.0).swap_remove(0);
    let line = |distance: f64| circuit.targets[0][circuit.station(distance)];
    let guess = |sight: &Sight| Future::guess(7, &circuit, &caps, 1.0, sight);
    // Where one could go flat out.
    let quickest = (0..circuit.count()).max_by(|a, b| caps[*a].total_cmp(&caps[*b])).unwrap();
    let straight = quickest as f64 * circuit.spacing();
    let still = guess(&standing(straight, 2.0));
    assert!(still.is_guess && still.tick == 7 && still.way == [0.0; STEPS + 1] && still.offset == [2.0; STEPS + 1]);
    // It gets quicker as its engine can, but no quicker than the bends allow, and comes back to the line.
    let moving = Sight { speed: 25.0, ..standing(straight, line(straight) + 1.0) };
    let future = guess(&moving);
    let gain = |step: usize| (future.way[step + 1] - 2.0 * future.way[step] + future.way[step - 1]) / (STEP * STEP);
    assert!(circuit.pull(25.0) > 2.0 && (1..5).all(|step| gain(step) > 1.0 && gain(step) <= circuit.pull(25.0) + 1e-6));
    let away = |step: usize| (future.offset[step] - line(straight + future.way[step])).abs();
    assert!(away(1) > 0.8 && away(STEPS) < 0.4);
    // Whoever is ahead of it reckons that it keeps its speed, and whoever is behind that it gets quicker.
    let made = |gap: f64| Rival::of(&moving, gap, &future, 7).after(2.0).0 - gap;
    assert!((made(-20.0) - 50.0).abs() < 1e-6 && made(20.0) > 54.0);
    let quick = guess(&Sight { speed: 90.0, ..moving });
    assert!((1..STEPS).all(|step| {
        quick.way[step + 1] - quick.way[step] <= caps[circuit.station(straight + quick.way[step])] * STEP + 1e-9
    }));
    // Brakes go on for a third of a second, and only then may it be on the throttle. Whoever stops stays there.
    let braking = guess(&Sight { slows: 10.0, ..moving });
    let speed = |step: usize| (braking.way[step + 1] - braking.way[step]) / STEP;
    assert!((0..2).all(|step| (speed(step) - 23.0 + 2.0 * step as f64).abs() < 1e-6) && speed(2) > speed(1));
    assert!(speed(15) > 18.0 && braking.way.windows(2).all(|two| two[1] >= two[0]));
    let stops = guess(&Sight { slows: 10.0, speed: 6.0, ..moving });
    assert!(stops.at(5.0).2 == 0.0);
    // So does a move across the track, but not off it.
    let aside = guess(&Sight { aside: 2.0, ..moving });
    assert!((aside.offset[5] - future.offset[5] - 1.0).abs() < 1e-6);
    let off = guess(&Sight { aside: 30.0, ..moving });
    let edge = |step: usize| circuit.room(circuit.station(straight + off.way[step])).1;
    assert!((1..STEPS).all(|step| off.offset[step] <= edge(step) + 1e-9));
}

/// Between two steps, beyond the last one, and with somebody who isn't quite where they said.
#[test]
fn futures_in_between() {
    let mut future = Future::standing(1_000, 0.0);
    for step in 0..STEPS + 1 {
        (future.way[step], future.offset[step]) = (10.0 * STEP * step as f64, 0.1 * step as f64);
    }
    let (way, offset, speed) = future.at(0.3);
    assert!((way - 3.0).abs() < 1e-9 && (offset - 0.15).abs() < 1e-9 && (speed - 10.0).abs() < 1e-9);
    let (way, offset, _) = future.at(8.0);
    assert!((way - 80.0).abs() < 1e-6 && offset == 0.1 * STEPS as f64);
    let sight = Sight { speed: 10.0, ..standing(0.0, 1.0) };
    let rival = Rival::of(&sight, 20.0, &future, 1_400);
    assert!((rival.age - 0.4).abs() < 1e-9 && (rival.drift(1.0) - 0.5).abs() < 1e-9);
    // Only what is still to come counts.
    future.offset[0] = -9.0;
    let rival = Rival::of(&sight, 20.0, &future, 1_400);
    assert!((rival.drift(1.0) - 0.5).abs() < 1e-9 && (rival.drift(0.2) - 0.1).abs() < 1e-9);
    // Now it is where one sees it, and a second later where it said.
    let (gap, offset, _) = rival.after(0.0);
    assert!(gap == 20.0 && (offset - 1.0).abs() < 1e-9);
    let (gap, offset, _) = rival.after(1.0);
    assert!((gap - 30.0).abs() < 1e-9 && (offset - 0.7).abs() < 1e-9);
}

/// Cars beside each other share the road, and leave more to a stranger who is in trouble. A person who races only gets room at
/// the rear wheel, as long as they are ahead.
#[test]
fn each_keeps_to_its_side() {
    let circuit = oval();
    let told = Future::standing(0, 0.0);
    let guessed = Future { is_guess: true, wide: 0.5, ..told.clone() };
    let room = circuit.room(0);
    fn own<'a>(rivals: &'a [Rival<'a>]) -> Situation<'a> {
        Situation {
            tick: 0,
            distance: 0.0,
            offset: 0.0,
            speed: 30.0,
            aside: 0.0,
            gear: 2,
            air: 1.0,
            share: 0.9,
            rivals,
            is_lapped: false,
            lets_by: false,
        }
    }
    let of = |rivals: &[(f64, f64, f64, bool)]| {
        let rivals: Vec<Rival> = rivals
            .iter()
            .map(|&(gap, offset, speed, is_guess)| {
                let sight = Sight { speed, ..standing(0.0, offset) };
                Rival::of(&sight, gap, if is_guess { &guessed } else { &told }, 0)
            })
            .collect();
        sides(&circuit, &own(&rivals), &Way::along(&circuit, 0))
    };
    let half = 0.5 * circuit.form.width + 0.25;
    let is = |found: (f64, f64), low: f64, high: f64| {
        (found.0 - low).abs() < 1e-9 && (found.1 - high).abs() < 1e-9
    };
    assert!(of(&[]) == (f64::MIN, f64::MAX));
    let (low, high) = of(&[(1.0, 2.4, 30.0, false)]);
    assert!(low == f64::MIN && (high - (1.2 - half)).abs() < 1e-9);
    // `guessed` slides, so it is treated as a non-racing hazard (`SIDE_GAP_GUESSED = 0.6`).
    let (low, high) = of(&[(-1.0, -2.4, 30.0, true)]);
    assert!(high == f64::MAX && (low - (-1.2 + 0.5 * circuit.form.width + 0.6)).abs() < 1e-9);
    let moving = Future {
        is_guess: true,
        way: std::array::from_fn(|step| 30.0 * step as f64 * STEP),
        ..told.clone()
    };
    // Beside a person who races: level or ahead of them, on their rear wheel to both sides, on that but in a dive, and behind.
    let fought = |gap: f64, offset: f64, target: usize| {
        let rivals = [Rival::of(&Sight { speed: 30.0, ..standing(0.0, offset) }, gap, &moving, 0)];
        sides(&circuit, &own(&rivals), &Way { target, ..Way::along(&circuit, 0) })
    };
    let kept = circuit.form.width + 0.25;
    assert!(fought(0.5, 2.4, 0) == (f64::MIN, f64::MAX) && fought(-2.0, -2.4, 0) == (f64::MIN, f64::MAX));
    assert!(is(fought(2.5, 2.4, 0), f64::MIN, 2.4 - kept) && is(fought(2.5, -2.4, 0), kept - 2.4, f64::MAX));
    assert!(fought(2.5, 2.4, DIVE) == (f64::MIN, f64::MAX) && fought(8.0, 2.4, 0) == (f64::MIN, f64::MAX));
    let hazard = Future { is_guess: true, wide: 0.5, ..told.clone() };
    let hazard_rivals = [Rival::of(&Sight { speed: 30.0, ..standing(0.0, 2.4) }, 1.0, &hazard, 0)];
    assert!(is(sides(&circuit, &own(&hazard_rivals), &Way::along(&circuit, 0)), f64::MIN, 1.2 - (0.5 * circuit.form.width + 1.5)));
    assert!(is(of(&[(1.0, 2.6, 30.0, false), (2.0, -2.8, 30.0, false)]), half - 1.4, 1.3 - half));
    // Ahead, behind, soon beside, and past within a moment.
    assert!(of(&[(12.0, 2.4, 30.0, false), (-9.0, -2.4, 30.0, false), (3.0, 0.5, 30.0, false)]) == (f64::MIN, f64::MAX));
    assert!(of(&[(9.0, 2.4, 24.0, false)]).1 < 1.0 && of(&[(-9.0, 2.4, 60.0, false)]).1 < 1.0);
    // Beside a non-racing hazard who is ahead it never goes nearer to them, however much room there is.
    let hazard_at = |gap: f64, offset: f64, speed: f64| {
        let rivals = [Rival::of(&Sight { speed, ..standing(0.0, offset) }, gap, &hazard, 0)];
        sides(&circuit, &own(&rivals), &Way::along(&circuit, 0))
    };
    assert!(is(hazard_at(1.0, 7.0, 30.0), f64::MIN, 0.0) && is(hazard_at(1.0, -7.0, 30.0), 0.0, f64::MAX));
    assert!(of(&[(-1.0, 7.0, 30.0, true)]).1 > 1.0 && of(&[(1.0, 7.0, 30.0, false)]).1 > 1.0);
    // It keeps its side already before it gets to a hazard, but not from one that is too far away, or comes towards it.
    let stranger = |gap: f64, speed: f64| hazard_at(gap, 7.0, speed);
    assert!(is(stranger(20.0, 20.0), f64::MIN, 0.0) && is(hazard_at(20.0, -7.0, 20.0), 0.0, f64::MAX));
    let free = (f64::MIN, f64::MAX);
    assert!(stranger(40.0, 20.0) == free && stranger(20.0, 30.0) == free && stranger(60.0, -20.0) == free);
    // Whoever only rolls back a little doesn't come towards it.
    assert!(stranger(40.0, -1.0) == stranger(40.0, 0.0) && stranger(40.0, -1.0) != free);
    // It doesn't go behind an opponent for whom it could no longer brake, but as far as beside them, and away from them.
    let (braking, kept) = (|offset: f64| (20.0, offset, 20.0, false), 2.0 * half - 0.25);
    assert!(is(of(&[braking(7.0)]), f64::MIN, 7.0 - kept) && is(of(&[braking(-7.0)]), kept - 7.0, f64::MAX));
    assert!(is(of(&[braking(kept - 0.05)]), f64::MIN, 0.0));
    // Not if there is room enough, or they are on one lane, or somebody has to be got round.
    assert!(of(&[(45.0, 7.0, 20.0, false)]) == free && of(&[(20.0, 7.0, 30.0, false)]) == free && of(&[braking(1.0)]) == free);
    assert!([-20.0, 0.0, 4.0].iter().all(|&its| of(&[braking(7.0), (50.0, 0.0, its, false)]) == free));
    assert!(of(&[braking(7.0), (-50.0, 0.0, 4.0, false)]) != free);
    // A car that it laps makes way, so it doesn't hold it up.
    let makes_way = [Rival { makes_way: true, ..Rival::of(&Sight { speed: 20.0, ..standing(0.0, 7.0) }, 20.0, &told, 0) }];
    assert!(sides(&circuit, &own(&makes_way), &Way::along(&circuit, 0)) == free);
    // Whoever is on the same way through a bend isn't on another lane.
    let mut way = Way::along(&circuit, 0);
    way.offsets[circuit.station(20.0)] = 7.0;
    let rivals = [Rival::of(&Sight { speed: 20.0, ..standing(0.0, 7.0) }, 20.0, &told, 0)];
    assert!(sides(&circuit, &own(&rivals), &way) == free);
    // From further away if they brake hard and no bend is the reason, since they may stop.
    let stops = Future { bend: 20.0, ..guessed.clone() };
    let rivals = [Rival::of(&Sight { speed: 20.0, ..standing(0.0, 7.0) }, 40.0, &stops, 0)];
    assert!(is(sides(&circuit, &own(&rivals), &Way::along(&circuit, 0)), f64::MIN, 0.0));
    // Somebody near the edge isn't pushed off the road.
    let (_, high) = of(&[(0.0, 2.0 * room.1, 30.0, false)]);
    assert!((high - (room.1 - 2.0 * half)).abs() < 1e-9, "{high} {room:?}");
}

/// A way that was changed long ago leaves nothing behind that a car comes to a lap later. It once braked for that.
#[test]
fn old_ways_are_forgotten() {
    let mut contest = Contest::new(&oval(), &start(&[0.9], 3)).unwrap();
    let pilot = |contest: &Contest| contest.pilots[1].as_ref().unwrap().way.clone();
    let count = contest.circuit.count();
    // As if it had been in the last lane for a lap, which puts it back on the line at once.
    let lane = contest.circuit.targets[TARGETS - 1].clone();
    let begins = contest.field.runners()[1].progress().metres();
    drive(&mut contest);
    contest.pilots[1].as_mut().unwrap().way = Way { target: TARGETS - 1, offsets: lane, left: 0.0, guard: None, before: None };
    while contest.field().runners()[1].progress().metres() < begins + 0.8 * contest.circuit.track().info().length {
        contest.step(&[]);
        assert!(contest.field().time() < 120_000);
    }
    let way = pilot(&contest);
    let near = contest.circuit.station(contest.field().runners()[1].place().unwrap().distance);
    assert!(way.target == 0);
    for k in 0..count / 2 {
        let i = (near + k) % count;
        assert!((way.offsets[i] - contest.circuit.targets[0][i]).abs() < 1e-9, "{k} stations ahead");
    }
}

/// Who comes back onto the road goes on with that, as far as the line.
#[test]
fn whoever_crawls_back_crosses_the_road() {
    let circuit = oval();
    let caps = circuit.caps(1.0).swap_remove(0);
    let line = circuit.targets[0][circuit.station(100.0)];
    for side in [-1.0, 1.0] {
        let back = Sight { aside: -3.0 * side, ..standing(100.0, line + 8.0 * side) };
        let away = |time: f64| side * (Future::guess(0, &circuit, &caps, 1.0, &back).at(time).1 - line);
        assert!((away(1.0) - 5.0).abs() < 1e-6 && (away(2.0) - 2.0).abs() < 1e-6 && away(4.0).abs() < 1e-6);
        // Who drives off it, or along it, doesn't.
        let off = Sight { aside: 3.0 * side, ..back };
        // At some speed, it is one who drives steeply enough, whichever way they look. Others follow the line.
        let after = |speed: f64, aside: f64| {
            let sight = Sight { speed, aside: -aside * side, ..back };
            side * (Future::guess(0, &circuit, &caps, 1.0, &sight).at(2.0).1 - line)
        };
        assert!((after(8.0, 3.0) - 2.0).abs() < 0.3 && after(8.0, 1.0) > 4.0, "{} {}", after(8.0, 3.0), after(8.0, 1.0));
        assert!(after(-30.0, 1.0) > 7.0, "{}", after(-30.0, 1.0));
        assert!(side * (Future::guess(0, &circuit, &caps, 1.0, &off).at(4.0).1 - line) >= 8.0 - 1e-6);
    }
}

/// Others brake for a bend earlier than the best driver, and go on until they are slow enough for it.
#[test]
fn whoever_brakes_for_a_bend_goes_on() {
    let circuit = oval();
    // The best driver could go at 60 m/s up to a bend, 100 m ahead, that takes 20 m/s.
    let bend = |i: usize| (100.0..150.0).contains(&(i as f64 * circuit.spacing()));
    let caps: Vec<f64> = (0..circuit.count()).map(|i| if bend(i) { 20.0 } else { 60.0 }).collect();
    let after = |slows: f64, time: f64| {
        let sight = Sight { speed: 35.0, slows, ..standing(0.5, 0.0) };
        Future::guess(0, &circuit, &caps, 1.0, &sight).at(time).2
    };
    // Somebody who only lifts goes on with that for a moment, and may be on the throttle again only then. They are taken
    // to get to 0.97 of what the bend allows.
    let (braking, slowest, lifting) = (after(5.0, 1.9), after(5.0, 4.5), after(2.0, 0.3));
    let again = after(2.0, 0.4);
    assert!(again > lifting && again < lifting + 0.2 * circuit.pull(lifting) + 0.1, "{again}");
    assert!((braking - 25.0).abs() < 0.1 && (lifting - 34.2).abs() < 0.1, "{braking} {lifting}");
    assert!(slowest >= 0.97 * 20.0 - 0.1 && slowest <= 20.0 + 0.1, "{slowest}");
}

/// Who slides across the road is taken to slide on until they stand, and to be as wide as a car is long.
#[test]
fn sliding_cars() {
    let circuit = oval();
    let caps = circuit.caps(1.0).swap_remove(0);
    let sliding = Sight { speed: 20.0, slides: true, ..standing(100.0, 1.0) };
    let future = Future::guess(0, &circuit, &caps, 1.0, &sliding);
    assert!(future.at(5.0).2 == 0.0 && future.offset == [1.0; STEPS + 1], "{future:?}");
    // So is who stands across it, also for somebody quick. One who drives is seldom turned for long.
    let wide = |speed: f64, turned: f64| Future::guess(0, &circuit, &caps, 1.0, &Sight { speed, turned, ..standing(100.0, 1.0) }).wide;
    assert!(wide(0.0, 1.0) == circuit.form.reaches(1.0) && wide(0.0, 1.0) > 1.0 && wide(0.0, 0.0) == 0.0 && wide(20.0, 1.0) == 0.0);
    assert!((future.way[STEPS] - 40.0).abs() < 3.0 && (2.0 * future.wide - (circuit.form.length - circuit.form.width)).abs() < 1e-9);
    // An opponent that has spun tells its way again, but it still stands there.
    let takes = |speed: f64, turned: f64| {
        Rival::takes(&circuit.form, &Sight { speed, turned, ..standing(100.0, 1.0) }, &Future::standing(0, 1.0))
    };
    assert!(takes(0.0, 1.0) == circuit.form.reaches(1.0) && takes(0.0, 0.0) == 0.0 && takes(20.0, 1.0) == 0.0);
    // Whatever its driver says, the others go by what they see.
    let mut contest = Contest::new(&circuit, &start(&[0.9], 1)).unwrap();
    for _ in 0..10_000 {
        contest.step(&[]);
    }
    assert!(!contest.futures[1].is_guess && !contest.sights.of(1).unwrap().slides);
    let spin = Order {
        input: ControlInput { throttle: 1.0, steering: 1.0, aids: Aids::NONE, ..ControlInput::NONE },
        ..Order::NONE
    };
    while !contest.sights.of(1).unwrap().slides {
        contest.race.step(&mut contest.field, &[Order::NONE, spin]);
        contest.sights.keep(&contest.field, contest.circuit.track());
        assert!(contest.field().time() < 20_000);
    }
    for _ in 0..200 {
        contest.see();
        contest.order_of(1);
        contest.race.step(&mut contest.field, &[Order::NONE, spin]);
        contest.sights.keep(&contest.field, contest.circuit.track());
    }
    assert!(contest.futures[1].is_guess && contest.futures[1].wide > 1.0);
}

/// Before a bend that needs the brakes, with a person close behind, it takes the way that keeps to the inside. It does so once,
/// not with somebody beside it, and not against another opponent.
#[test]
fn defence() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let count = circuit.count();
    let speed = 45.0;
    let (entry, _) = circuit.entry(0).unwrap();
    let bend = entry.apex % count;
    let away = |metres: f64| ((entry.brakes + count) as f64 - metres / circuit.spacing()) % count as f64 * circuit.spacing();
    let told = Future::standing(0, 0.0);
    let guessed = Future { is_guess: true, ..told.clone() };
    let of = |distance: f64, gap: f64, its_speed: f64, is_person: bool, before: Option<(usize, usize)>| {
        let future = if is_person { &guessed } else { &told };
        let rivals = [Rival::of(&Sight { speed: its_speed, ..standing(0.0, 2.5) }, gap, future, 0)];
        let own = Situation {
            tick: 0,
            distance,
            offset: 0.0,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        guard(&book, &own, &Way { guard: before, ..Way::along(&circuit, 0) })
    };
    let begun = Some((DIVE, bend));
    assert!(of(away(100.0), -10.0, 46.0, true, None) == begun && of(away(100.0), -10.0, 46.0, false, None).is_none());
    // That way is on the side to which the bend turns.
    let (right, left) = circuit.room(bend);
    let middle = 0.5 * (left + right);
    assert!((circuit.targets[DIVE][bend] - middle) * (circuit.targets[0][bend] - middle) > 0.0);
    // Beside it, too far behind, too slow, ahead, and too close to the brakes.
    assert!(of(away(100.0), -3.0, 46.0, true, None).is_none() && of(away(100.0), -40.0, 46.0, true, None).is_none());
    assert!(of(away(100.0), -10.0, 40.0, true, None).is_none() && of(away(100.0), 10.0, 46.0, true, None).is_none());
    assert!(of(away(10.0), -10.0, 46.0, true, None).is_none());
    // It stays with what it has begun until the bend is behind it.
    assert!(of(away(10.0), -3.0, 46.0, true, begun) == begun);
    let past = (bend + 2) as f64 * circuit.spacing();
    assert!(of(past, -3.0, 46.0, true, begun).is_none());
}

/// Nobody defends against somebody who laps them. They leave the line to them, and say so.
#[test]
fn no_defence_under_a_blue_flag() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let speed = 45.0;
    let count = circuit.count();
    let brakes = (100..count).find(|&i| caps[0][i - 1] > speed + 1.0 && caps[0][i] <= speed + 1.0).unwrap();
    let told = Future { is_guess: true, ..Future::standing(0, 0.0) };
    let drive = |is_lapped: bool| {
        let distance = brakes as f64 * circuit.spacing() - 100.0;
        let offset = circuit.targets[0][circuit.station(distance)];
        let rival = Rival::of(&Sight { speed: speed + 1.0, ..standing(0.0, offset) }, -10.0, &told, 0);
        let rivals = [Rival { laps: is_lapped, ..rival }];
        let own = Situation {
            tick: 0,
            distance,
            offset,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped,
            lets_by: is_lapped,
        };
        let (mut way, mut plan) = (Way::along(&circuit, 0), lap.clone());
        let future = Desk::new(&circuit).choose(&book, &own, &mut way, &mut plan, Shortlist::None);
        let there = circuit.station(distance + 100.0);
        (way.guard.is_some(), (way.offsets[there] - circuit.targets[0][there]).abs(), future.way[10])
    };
    let (blue, usual) = (drive(true), drive(false));
    assert!(!blue.0 && blue.1 > 2.5 && usual.0, "{blue:?} {usual:?}");
    // It says that it gets slower.
    assert!(blue.2 < usual.2 - 2.0, "{blue:?} {usual:?}");
}

/// On a straight, a stranger who slides brakes ahead of it, a little to the side. It brakes too, so those behind it have to
/// know. Beside a person who races it goes on.
#[test]
fn it_tells_that_it_brakes_behind_a_stranger() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let (distance, speed) = (400.0, 38.0);
    let offset = circuit.targets[3][circuit.station(distance)];
    let told = |slows: f64, wide: f64| {
        let its_offset = offset + circuit.form.width + 1.2;
        let mut future = Future { is_guess: true, wide, ..Future::standing(0, its_offset) };
        for step in 0..STEPS {
            future.way[step + 1] = future.way[step] + (speed - slows * step as f64 * STEP).max(0.0) * STEP;
        }
        let rivals = [Rival::of(&Sight { speed, ..standing(0.0, its_offset) }, 15.0, &future, 0)];
        let own = Situation {
            tick: 0,
            distance,
            offset,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        // Its way is the one that it keeps, whatever the others are worth.
        let mut way = Way { left: 1.0, ..Way::along(&circuit, 3) };
        Desk::new(&circuit).choose(&book, &own, &mut way, &mut lap.clone(), Shortlist::None).at(1.0).2
    };
    let (behind, freely) = (told(8.0, 0.2), told(0.0, 0.2));
    assert!(told(8.0, 0.0) > speed - 1.0);
    assert!(behind < speed - 4.0 && freely > speed - 1.0, "{behind} {freely}");
}

/// A stranger comes nearer from the side, or goes away. It leaves the room that they will have taken.
#[test]
fn it_makes_room_for_whoever_comes_nearer() {
    let circuit = oval();
    let least = |drift: f64| {
        let mut future = Future { is_guess: true, wide: 0.2, ..Future::standing(0, -2.4) };
        (0..STEPS + 1).for_each(|step| future.offset[step] = -2.4 + drift * (step as f64 * STEP / 0.8).min(1.0));
        let rivals = [Rival::of(&Sight { speed: 30.0, ..standing(0.0, -2.4) }, -1.0, &future, 0)];
        let own = Situation {
            tick: 0,
            distance: 0.0,
            offset: 0.0,
            speed: 30.0,
            aside: 0.0,
            gear: 2,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        sides(&circuit, &own, &Way::along(&circuit, 0)).0
    };
    let still = least(0.0);
    assert!((least(1.0) - still - 0.5).abs() < 1e-9 && least(-1.0) == still, "{still} {}", least(1.0));
}

/// On a straight, somebody slower who slides is 20 m ahead and comes across to its lane. It gets slower before they are there,
/// and says so. If they keep to their side, it goes on, and so it does for a person who races.
#[test]
fn it_lets_a_stranger_come_across() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let (distance, speed) = (400.0, 38.0);
    let offset = circuit.targets[1][circuit.station(distance)];
    let told = |across: f64, wide: f64| {
        let aside = circuit.form.width + 2.5;
        let mut future = Future { is_guess: true, wide, ..Future::standing(0, offset + aside) };
        for step in 0..STEPS + 1 {
            let time = step as f64 * STEP;
            (future.way[step], future.offset[step]) = (33.0 * time, offset + (aside - across * time).max(0.0));
        }
        let rivals = [Rival::of(&Sight { speed: 33.0, ..standing(0.0, offset + aside) }, 20.0, &future, 0)];
        let own = Situation {
            tick: 0,
            distance,
            offset,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        // On the lane furthest to the right it can't go anywhere else.
        let mut way = Way { left: 1.0, ..Way::along(&circuit, 1) };
        Desk::new(&circuit).choose(&book, &own, &mut way, &mut lap.clone(), Shortlist::None).at(0.5).2
    };
    let (across, beside) = (told(1.8, 0.01), told(0.0, 0.01));
    assert!(told(1.8, 0.0) > speed - 1.0);
    assert!(across < speed - 1.9 && beside > speed - 1.0, "{across} {beside}");
}

/// Whoever brakes early at the other side of the road may come across to the apex only seconds later, and nobody goes beside
/// them until then. Whoever stays at their side leaves it free.
#[test]
fn an_early_braker_comes_across_late() {
    let form = oval().form;
    let shuts = |across: f64| {
        let mut future = Future { is_guess: true, ..Future::standing(0, 6.0) };
        for step in 0..STEPS + 1 {
            let time = step as f64 * STEP;
            future.way[step] = 40.0 * time - 3.0 * time * time;
            future.offset[step] = 6.0 - across * (time - 2.6).clamp(0.0, 1.0);
        }
        Rival::of(&Sight { speed: 40.0, ..standing(0.0, 6.0) }, 20.0, &future, 0).shuts(0.0, 0.0, form.width)
    };
    assert!(shuts(5.0) && !shuts(0.0));
}

/// When it brakes for a stranger ahead who slides: for one who comes across, from further away the quicker they go, for one beside its
/// way who brakes hard, and in a bend sooner than on a straight. For a person who races only
/// if it would run into their back.
#[test]
fn whom_it_brakes_for() {
    let circuit = oval();
    let mut contest = Contest::new(&circuit, &start(&[0.9], 1)).unwrap();
    let caps = circuit.caps(0.95).swap_remove(0);
    let slowest = (0..circuit.count()).min_by(|&a, &b| caps[a].total_cmp(&caps[b])).unwrap();
    let mut most_of = |wide: Option<f64>, until: f64, own: f64, gap: f64, speed: f64, aside: f64, across: f64, slows: f64| {
        while contest.field().runners()[1].progress().metres() < until {
            contest.step(&[]);
        }
        let runner = &contest.field().runners()[1];
        let offset = runner.place().unwrap().offset;
        let mut future = Future { is_guess: wide.is_some(), wide: wide.unwrap_or(0.0), ..Future::standing(0, offset + aside) };
        for step in 0..STEPS + 1 {
            let time = step as f64 * STEP;
            future.way[step] = speed * time - 0.5 * slows * time * time;
            future.offset[step] = offset + aside - across * time;
        }
        let rivals = [Rival::of(&Sight { speed, ..standing(0.0, offset + aside) }, gap, &future, 0)];
        let (sights, futures) = ([], []);
        let view = View {
            circuit: &circuit,
            tick: 0,
            time: contest.field().time(),
            seat: 1,
            runner,
            has_rolled_over: false,
            air: 1.0,
            sights: &sights,
            futures: &futures,
            lapping: None,
        };
        look(&view, &rivals, own, &vec![offset; circuit.count()], &Future::standing(0, offset), 0.1, false).most
    };
    // Somebody who stands on the brakes and rolls back by a hair doesn't come the wrong way.
    assert!([0.0, -0.001, -1.0].iter().all(|&its| most_of(None, 400.0, 38.0, 60.0, its, 0.0, 0.0, 0.0) < 38.0));
    let fought = |gap, aside, across, slows| (400.0, 38.0, gap, 36.0, aside, across, slows);
    let of = |(until, own, gap, speed, aside, across, slows)| most_of(Some(0.0), until, own, gap, speed, aside, across, slows);
    let width = circuit.form.width;
    let found: Vec<f64> = [
        fought(8.0, 0.0, 0.0, 8.0),
        fought(8.0, width + 0.3, 0.0, 8.0),
        fought(3.0, width + 0.3, 0.0, 8.0),
        fought(40.0, width + 2.5, 1.8, 0.0),
    ]
    .into_iter()
    .map(of)
    .collect();
    assert!(found[0] < 37.0 && found[1..].iter().all(|most| *most == f64::MAX), "{found:?}");
    let mut most = |until, own, gap, speed, aside, across, slows| most_of(Some(0.01), until, own, gap, speed, aside, across, slows);
    let mut on_straight = |gap, speed, aside, across, slows| most(400.0, 38.0, gap, speed, width + aside, across, slows);
    // Who comes across: somebody quick, one who crawls, and one who comes the wrong way.
    assert!(on_straight(20.0, 33.0, 2.5, 1.8, 0.0) < 38.0 && on_straight(40.0, 33.0, 2.5, 0.0, 0.0) == f64::MAX);
    assert!(on_straight(92.0, 4.0, 2.5, 1.8, 0.0) == f64::MAX && on_straight(140.0, -15.0, 2.5, 1.8, 0.0) == f64::MAX);
    // Who brakes beside its way.
    assert!(on_straight(15.0, 38.0, 1.2, 0.0, 8.0) < 38.0 && on_straight(15.0, 38.0, 1.2, 0.0, 0.0) == f64::MAX);
    // Behind one who brakes in a bend and on the straight: turning takes braking grip so it keeps extra room in bends.
    let (there, quick) = (slowest as f64 * circuit.spacing(), caps[slowest]);
    let straight = most(400.0, quick, 12.0, quick, 0.0, 0.0, 5.0);
    let bend = most(there.max(400.0), quick, 12.0, quick, 0.0, 0.0, 5.0);
    assert!(bend < straight - 1.0, "{bend} {straight}");
}

/// A bend takes brakes from whoever is quick in it, and a straight takes none.
#[test]
fn what_a_turn_takes() {
    let circuit = oval();
    let caps = circuit.caps(0.95).swap_remove(0);
    let slowest = (0..circuit.count()).min_by(|&a, &b| caps[a].total_cmp(&caps[b])).unwrap();
    let bend = |share: f64| circuit.turn_takes(slowest as f64 * circuit.spacing(), share * caps[slowest]);
    assert!(circuit.turn_takes(500.0, 40.0) < 0.05, "{}", circuit.turn_takes(500.0, 40.0));
    assert!(bend(1.0) > 0.2 && bend(0.6) < 0.5 * bend(1.0) && bend(2.0) <= 1.0, "{} {}", bend(1.0), bend(0.6));
}

/// Behind a car that is a little slower, on a straight.
#[test]
fn whom_it_passes() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    // From 377 to 657 m the oval is straight.
    let distance = 400.0;
    let offset = circuit.targets[0][circuit.station(distance)];
    let passes = |slower: f64, laps: bool, is_lapped: bool| {
        let speed = 38.0;
        let mut told = Future::standing(0, offset);
        (0..STEPS + 1).for_each(|step| told.way[step] = (speed - slower) * step as f64 * STEP);
        let rival = Rival::of(&Sight { speed: speed - slower, ..standing(0.0, offset) }, 14.0, &told, 0);
        let rivals = [Rival { laps, ..rival }];
        let own = Situation {
            tick: 0,
            distance,
            offset,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped,
            lets_by: false,
        };
        let (mut way, mut plan) = (Way::along(&circuit, 0), lap.clone());
        Desk::new(&circuit).choose(&book, &own, &mut way, &mut plan, Shortlist::None);
        way.target != 0
    };
    assert!(passes(1.0, false, false) && passes(3.0, false, false) && passes(8.0, false, false));
    // It doesn't hurry past somebody who has just lapped it, unless they are much slower.
    assert!(!passes(3.0, true, false) && passes(8.0, true, false));
}

/// A lapped car leaves its line, but never into somebody beside it or ahead.
#[test]
fn it_makes_way_only_where_there_is_room() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let (distance, speed) = (400.0, 38.0);
    let line = circuit.targets[0][circuit.station(distance)];
    let steady = |speed: f64, offset: f64| {
        let mut told = Future::standing(0, offset);
        (0..STEPS + 1).for_each(|step| told.way[step] = speed * step as f64 * STEP);
        told
    };
    // How far it goes aside, and how near it comes to the car that doesn't lap it, in lengths and widths.
    let makes_way = |other: Option<(f64, f64, f64)>| {
        let mut cars = vec![(speed + 8.0, line, -60.0)];
        cars.extend(other);
        let told: Vec<Future> = cars.iter().map(|&(speed, offset, _)| steady(speed, offset)).collect();
        let rivals: Vec<Rival> = (0..cars.len())
            .map(|i| {
                let (speed, offset, gap) = cars[i];
                Rival { laps: i == 0, ..Rival::of(&Sight { speed, ..standing(0.0, offset) }, gap, &told[i], 0) }
            })
            .collect();
        let own = Situation {
            tick: 0,
            distance,
            offset: line,
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: true,
            lets_by: true,
        };
        let (mut way, mut plan) = (Way::along(&circuit, 0), lap.clone());
        let future = Desk::new(&circuit).choose(&book, &own, &mut way, &mut plan, Shortlist::None);
        let near = (0..STEPS + 1).map(|step| {
            let Some((speed, offset, gap)) = other else { return f64::MAX };
            let along = gap + speed * step as f64 * STEP - future.way[step];
            f64::max(along.abs() / circuit.form.length, (offset - future.offset[step]).abs() / circuit.form.width)
        });
        (future.offset[STEPS] - line, near.fold(f64::MAX, f64::min))
    };
    let (alone, _) = makes_way(None);
    assert!(alone.abs() > 2.5, "{alone}");
    let beside = line + alone.signum() * 1.3 * circuit.form.width;
    // Beside it where it would go, a little ahead there, and slower ahead of it on the line and there.
    for other in [(speed, beside, 0.0), (speed, line + alone, 6.0), (speed - 6.0, line, 15.0), (speed - 6.0, line + alone, 15.0)] {
        let (aside, near) = makes_way(Some(other));
        assert!(near > 1.0, "{other:?}: {aside} {near}");
    }
    assert!(makes_way(Some((speed - 6.0, line, 15.0))).0.abs() > 2.5);
}

fn is_blue(contest: &Contest, seat: usize) -> bool {
    contest.field().stewards().is_some_and(|stewards| stewards.flag(seat) == Flag::Blue)
}

/// With the rules on, a race in which nobody is lapped or see-through is the same.
#[test]
fn rules_alone_change_nothing() {
    let start = start(&[0.9, 0.85, 0.88], 2);
    let (mut one, mut other) =
        (Contest::new(&oval(), &start).unwrap(), Contest::new(&oval(), &start).unwrap().with_rules().unwrap());
    while one.field().phase() != Phase::Over {
        drive(&mut one);
        drive(&mut other);
        assert!((0..4).all(|seat| !other.field().is_see_through(seat) && !is_blue(&other, seat)));
    }
    assert!(one.field().states() == other.field().states());
}

#[test]
fn who_lets_somebody_by() {
    let form = oval().form;
    let told = Future::standing(0, 0.0);
    let rival = |gap: f64, offset: f64, speed: f64, laps: bool| {
        Rival { laps, ..Rival::of(&Sight { speed, ..standing(0.0, offset) }, gap, &told, 0) }
    };
    // By its plan, it drives at 40 m/s here and 45 m/s where the others are.
    let planned = |ahead: f64| if ahead == 0.0 { 40.0 } else { 45.0 };
    let lifts = |rivals: &[Rival], speed: f64| lets_by(&form, rivals, 0.0, speed, planned);
    let leader = rival(-60.0, 0.0, 50.0, true);
    assert!(lifts(&[leader], 40.0) && !lifts(&[], 40.0) && !lifts(&[rival(-160.0, 0.0, 50.0, true)], 40.0));
    assert!(is_lapped(&[leader]) && !is_lapped(&[rival(-60.0, 0.0, 50.0, false)]) && !is_lapped(&[rival(-3.0, 0.0, 4.0, true)]));
    // Only until it is clearly slower, also if the other one slows down with it.
    assert!(!lifts(&[leader], 29.0) && lifts(&[rival(-20.0, 0.0, 26.0, true)], 26.0));
    assert!(!lifts(&[rival(-20.0, 0.0, 23.0, true)], 23.0));
    // Not for somebody slower, whom it has just passed.
    assert!(!lifts(&[rival(-8.0, 0.0, 32.0, true)], 40.0));
    // Nor for somebody who is quicker only since they are still on a faster stretch.
    assert!(!lifts(&[rival(-100.0, 0.0, 44.0, true)], 30.0) && lifts(&[rival(-100.0, 0.0, 46.0, true)], 30.0));
    // Not in front of somebody in its tow, but for whoever is beside it. Not for a rival, or behind the leader.
    let towed = rival(-10.0, 0.0, 40.0, false);
    assert!(!lifts(&[leader, towed], 40.0) && lifts(&[rival(-1.0, 2.5, 50.0, true), towed], 40.0));
    assert!(!lifts(&[rival(-1.0, 2.5, 50.0, false)], 40.0) && !lifts(&[rival(20.0, 2.5, 50.0, true)], 40.0));
}

#[test]
fn who_is_held_up_at_the_start() {
    use driver::Launch;
    let told = Future::standing(0, 0.0);
    let rival = |gap: f64, speed: f64| Rival::of(&Sight { speed, ..standing(0.0, 0.0) }, gap, &told, 0);
    let is = |rivals: &[Rival]| super::pilot::launch(true, rivals, 5.0);
    assert!(is(&[]) == Launch::Clear && is(&[rival(39.0, 0.0)]) == Launch::HeldUp && is(&[rival(41.0, 0.0)]) == Launch::Clear);
    // Not by whoever gets away nearly as fast, or is behind.
    assert!(is(&[rival(8.0, 4.5), rival(-8.0, 0.0)]) == Launch::Clear && is(&[rival(8.0, 4.5), rival(16.0, 3.5)]) == Launch::HeldUp);
    assert!(super::pilot::launch(false, &[rival(8.0, 0.0)], 5.0) == Launch::Over);
}

/// Somebody who is much quicker laps an opponent within a few hundred m, without a contact and without being passed back.
#[test]
fn a_leader_gets_past() {
    let start = Start { grid: vec![2, 1, 0], ..start(&[0.68, 1.0], 30) };
    let mut contest = Contest::new(&oval(), &start).unwrap().with_rules().unwrap();
    let length = contest.race().track().info().length;
    let (mut came, mut past, mut far, mut lifted, mut hurries) = (None, None, 0, 0, 0);
    while past.is_none_or(|past| contest.field().runners()[2].progress().metres() < past + 500.0) {
        // The person keeps off the road.
        contest.step(&[Order { wish: Wish::Away, ..Order::NONE }]);
        let metres = |seat: usize| contest.field().runners()[seat].progress().metres();
        let further = metres(2) - metres(1) - length;
        assert!(contest.field().together().touches().is_empty() && contest.field().phase() != Phase::Ended);
        if is_blue(&contest, 1) {
            came = came.or(Some(metres(2)));
        }
        // Off the throttle from the flag on, also while the other one is still far behind. It goes on once it is clearly slower.
        if is_blue(&contest, 1) && further < -30.0 {
            far += 1;
            let is_lifting = contest.orders()[1].input.throttle == 0.0;
            lifted += is_lifting as u32;
            let speed = |seat: usize| contest.field().runners()[seat].snapshot().body.velocity.length();
            let place = contest.field().runners()[1].place().unwrap();
            let planned = contest.pilots[1].as_ref().unwrap().lap.marks[contest.circuit.station(place.distance)].speed;
            // The reason is that it is slow enough already. It never crawls.
            hurries += (!is_lifting && speed(1) > 0.62 * speed(2).max(planned)) as u32;
            assert!(speed(1) > 0.5 * planned.min(speed(2)), "{} {} {planned}", speed(1), speed(2));
        }
        if further > 5.0 {
            past = past.or(Some(metres(2)));
        }
        assert!(past.is_none() || further > 0.0);
    }
    let way = past.unwrap() - came.unwrap();
    assert!(way < 250.0 && far > 200 && lifted > far * 3 / 4 && hurries < 20, "{way} {far} {lifted} {hurries}");
}

/// A car that stands on the road is in the way at first, and then everybody drives through it as if it weren't there.
#[test]
fn through_a_see_through_car() {
    let through = |has_rules: bool| {
        let contest = Contest::new(&oval(), &Start { grid: vec![0, 1], ..start(&[0.9], 3) }).unwrap();
        let mut contest = if has_rules { contest.with_rules().unwrap() } else { contest };
        // The person drives 200 m and stops on the line, not all at once, or it gets hit.
        let mut nearest = f64::MAX;
        while contest.field().runners()[1].progress().laps() < 2 {
            assert!(contest.field().time() < 200_000, "it never gets past");
            let mut own = contest.order_of(0);
            let is_far = contest.field().runners()[0].progress().metres() > 100.0;
            if is_far {
                (own.input.throttle, own.input.brake, own.wish) = (0.0, 0.3, Wish::None);
            }
            contest.step(&[own]);
            assert!(contest.field().together().touches().is_empty() && contest.field().phase() != Phase::Ended);
            let place = |seat: usize| contest.field().runners()[seat].place().unwrap();
            let (one, other) = (place(0), place(1));
            if is_far && contest.field().time() > 20_000 && (one.distance - other.distance).abs() < 1.0 {
                nearest = nearest.min((one.offset - other.offset).abs());
            }
        }
        nearest
    };
    let (with_rules, without) = (through(true), through(false));
    assert!(with_rules < 1.0 && without > 1.8, "{with_rules} {without}");
}

/// Somebody stands on the road, and it stands so many m behind them and further to one side. So it goes back, and then round them.
/// With a fixed share of the way across, or with a way that it had laid from somewhere else, it went to and fro for good.
/// In the last case somebody waits 4 m behind it, and doesn't move either.
#[test]
fn it_gets_round_somebody_who_stands() {
    let cases = [(-3.0, 0.0, 0.5, false), (-3.3, -2.0, 0.5, false), (3.3, 2.0, 3.0, false), (-3.3, -2.0, 9.0, false)];
    for (his, aside, room, is_followed) in cases.into_iter().chain([(-3.3, 0.0, 5.0, true)]) {
        let mut start = Start { grid: vec![0, 1], ..start(&[0.9], 3) };
        if is_followed {
            start.seats.push(Seat::Person(car()));
            start.grid.push(2);
        }
        let contest = Contest::new(&oval(), &start).unwrap();
        let (state, metres) = (contest.field().states()[0].clone(), contest.field().runners()[0].progress().metres());
        let place = contest.field().runners()[0].place().unwrap();
        let centre = contest.circuit.track().centre(place.distance);
        let gap = contest.circuit.form.length + room;
        let (right, left) = contest.circuit.room(contest.circuit.station(place.distance));
        let put = |offset: f64, back: f64| {
            let (mut state, offset) = (state.clone(), offset.clamp(right, left));
            state.chassis.position = state.chassis.position + centre.left * (offset - place.offset) - centre.forward * back;
            (state, metres - back)
        };
        let mut cars = vec![put(his, 0.0), put(his + aside, gap)];
        if is_followed {
            cars.push(put(his + aside, gap + contest.circuit.form.length + 4.0));
        }
        let mut contest = contest.moving(&cars);
        // At the start it would give full throttle.
        assert!(!contest.pilots[1].as_ref().unwrap().is_launching());
        let stands = Order { input: ControlInput { brake: 1.0, ..ControlInput::NONE }, ..Order::NONE };
        while contest.field().runners()[1].progress().metres() < metres + 50.0 {
            contest.step(&[stands, stands]);
            assert!(contest.field().together().touches().is_empty() && contest.field().time() < 25_000, "{his} {aside} {room}");
        }
    }
}

/// Where a way leads past a car that stands straight, it may not lead past one that stands across the road.
#[test]
fn a_car_across_the_road_is_longer() {
    let circuit = oval();
    let Form { length, width, .. } = circuit.form;
    let told = Future::standing(0, 0.0);
    let passes = |turned: f64, aside: f64| {
        let reaches = circuit.form.reaches(turned);
        let rival = Rival { reaches, ..Rival::of(&standing(0.0, 0.0), 10.0, &told, 0) };
        rival.is_passed(&circuit, &vec![aside; circuit.count()], 0.0, 0.0, 0.1)
    };
    assert!(passes(0.0, width + 0.2) && !passes(1.0, width + 0.2) && !passes(0.0, width));
    assert!(passes(1.0, 0.5 * (length + width) + 0.2) && !passes(1.0, 0.5 * (length + width)));
}

/// A car whose reason to be see-through is over may be solid in any tick, so the drivers see it before that.
#[test]
fn a_car_that_waits_to_be_solid_is_seen() {
    let mut contest = Contest::new(&oval(), &Start { grid: vec![0, 1], ..start(&[0.9], 3) }).unwrap().with_rules().unwrap();
    let mut waited = 0;
    while contest.field().time() < 10_000 {
        // Nobody steers the car in front until the one behind it is on its way.
        let wish = if contest.field().time() < 1_500 { Wish::Unsteered } else { Wish::None };
        contest.step(&[Order { wish, ..Order::NONE }]);
        contest.see();
        let has_reason = contest.field().has_reason(0);
        assert!(contest.seen[0].is_none() == has_reason);
        waited += (contest.field().is_see_through(0) && !has_reason) as u32;
    }
    assert!(waited > 500, "{waited}");
}

/// Nobody drives two bends equally well, and worn tyres take speed off everybody.
#[test]
fn shares_vary_a_little() {
    let mut contest = Contest::new(&oval(), &start(&[0.9, 0.9], 3)).unwrap();
    let mut found = [Vec::new(), Vec::new()];
    while contest.field().runners()[1].progress().metres() < 1_000.0 {
        contest.step(&[]);
        assert!(contest.field().time() < 120_000);
        for seat in [1, 2] {
            let runner = &contest.field.runners()[seat];
            let condition = runner.snapshot().wheels.iter().fold(1.0_f64, |least, wheel| least.min(wheel.condition));
            found[seat - 1].push(contest.pilots[seat].as_ref().unwrap().share_at(runner) / condition);
        }
    }
    for shares in &found {
        let least = shares.iter().fold(9.0_f64, |least, share| least.min(*share));
        let most = shares.iter().fold(0.0_f64, |most, share| most.max(*share));
        assert!(least >= 0.9 * 0.985 - 1e-9 && most <= 0.9 * 1.015 + 1e-9 && most - least > 0.004, "{least} {most}");
        assert!(shares.windows(2).all(|two| (two[1] - two[0]).abs() < 0.0002));
    }
    assert!(found[0] != found[1]);
}

/// Every number that the opponents reckon with is their car's.
#[test]
fn a_larger_car_with_better_brakes_has_its_own_form() {
    let own = car();
    let mut other = own.clone();
    (other.body.nose, other.body.width) = (own.body.nose + 0.7, own.body.width + 0.3);
    for tyre in [&mut other.front_tyre, &mut other.rear_tyre] {
        (tyre.grip_forward, tyre.grip_left) = (1.5, 1.5);
    }
    (other.chassis.downforce_front, other.chassis.downforce_rear) = (0.4, 0.6);
    other.powertrain.final_ratio *= 0.6;
    let track = || Arc::new(track::parse_track(include_str!("tests/reference.track")).unwrap());
    let circuits = [own, other].map(|car| Circuit::unpractised(track(), &car));
    let [a, b] = [&circuits[0].form, &circuits[1].form];
    assert!((b.length - a.length - 0.7).abs() < 1e-9 && (b.width - a.width - 0.3).abs() < 1e-9);
    assert!(b.brakes > 1.2 * a.brakes && b.gentle > 1.2 * a.gentle && b.hardest - b.brakes > a.hardest - a.brakes + 1.0);
    // What the numbers in m of a decision are for, and until when the throttle is down at the start.
    assert!(a.vigour == 1.0 && b.vigour > 1.3 && a.launched == 20.0 && b.launched > 1.5 * a.launched);
    // It keeps its sides as far from the edges and from the others.
    let ((right, left), (its_right, its_left)) = (circuits[0].room(0), circuits[1].room(0));
    assert!((its_right - right - 0.15).abs() < 1e-9 && (left - its_left - 0.15).abs() < 1e-9);
    assert!(b.follow(9.0, 30.0, 30.0, true) < a.follow(9.0, 30.0, 30.0, true));
    assert!(b.follow(40.0, 30.0, 40.0, true) > a.follow(40.0, 30.0, 40.0, true));
}

/// How quickly one may go behind another car. Behind somebody who says nothing it is less.
#[test]
fn following() {
    let form = oval().form;
    for is_guess in [true, false] {
        let follow = |gap: f64, speed: f64, own: f64| form.follow(gap, speed, own, is_guess);
        assert!(follow(4.0, 0.0, 0.0) == 0.0 && follow(4.0, 20.0, 20.0) < 18.0);
        let (near, far) = (follow(20.0, 20.0, 20.0), follow(60.0, 20.0, 20.0));
        assert!(near > 20.0 && far > near && follow(20.0, 20.0, 40.0) < near);
    }
    // As on the way to the first bend: 9 m behind an opponent it hardly slows down, but behind a person it brakes.
    assert!(form.follow(9.0, 38.0, 38.0, false) > 36.0 && form.follow(9.0, 38.0, 38.0, true) < 34.0);
    // It comes up to a quick person later on the brakes than to an opponent, but not to a slow one, who may stand soon.
    let later = |speed: f64| form.follow(40.0, speed, speed + 10.0, true) - form.follow(40.0, speed, speed + 10.0, false);
    assert!(later(15.0) > 0.5 && later(30.0) > 0.5 && later(5.0) < 0.0);
}

/// Behind an opponent that brakes as it has told, whoever drives as fast as it may gets nearer than with `follow`, and
/// doesn't touch it. With less of the brakes left, it brakes sooner.
#[test]
fn following_what_they_tell() {
    let form = oval().form;
    // The other one goes on for 1 s, brakes with this much down to this speed, and goes on. How near this one gets to its tail.
    let drive = |slows: f64, least: f64, lost: (f64, f64), is_told: bool| {
        let way = |time: f64| {
            let (braked, whole) = ((time - 1.0).max(0.0), (45.0 - least) / slows);
            let on = braked.min(whole);
            let speed = 45.0 - slows * on;
            (45.0 * time.min(1.0) + 45.0 * on - 0.5 * slows * on * on + speed * (braked - on), speed)
        };
        let brakes = 0.9 * ((1.0 - lost.0) * form.brakes - lost.1);
        let (mut own, mut made, mut closest) = (45.0_f64, -25.0, f64::MAX);
        for tick in 0..8_000 {
            let time = tick as f64 * DT;
            let (its, speed) = way(time);
            let most = if is_told {
                form.follow_told(own, lost, |soon| (way(time + soon).0 - made, way(time + soon).1))
            } else {
                form.follow(its - made, speed, own, false)
            };
            own = if own > most { (own - brakes * DT).max(most) } else { (own + 4.0 * DT).min(most).min(55.0) };
            made += own * DT;
            closest = closest.min(its - made - form.length);
        }
        closest
    };
    for (slows, least) in [(9.0, 20.0), (7.0, 12.0), (9.0, 38.0)] {
        for lost in [(0.0, 0.0), (0.3, 0.5)] {
            let [told, usual] = [true, false].map(|is_told| drive(slows * (1.0 - lost.0), least, lost, is_told));
            assert!(told > 0.0 && told < usual - 1.0, "{slows} {least} {lost:?}: {told} {usual}");
        }
    }
    let quick = |lost: (f64, f64)| form.follow_told(45.0, lost, |soon| (25.0 + 30.0 * soon, 30.0));
    assert!(quick((0.4, 0.0)) < quick((0.0, 0.0)) - 1.0 && quick((0.0, 2.0)) < quick((0.0, 0.0)) - 0.5);
    // Too near, it falls back bit by bit.
    let close = form.follow_told(30.0, (0.0, 0.0), |soon| (form.length + 1.0 + 30.0 * soon, 30.0));
    assert!(close < 30.0 && close > 25.0, "{close}");
}

/// Behind an opponent that has told that it will stop, it keeps as much as ever. And that one gets quicker only counts once
/// it does: whoever is on the grass tells so and doesn't.
#[test]
fn behind_one_that_will_stop() {
    let circuit = oval();
    let lost = circuit.brakes_lose(400.0, 34.0);
    // How fast one may be behind it that drives at 34 m/s.
    let most = |gap: f64, speed: f64, told: &dyn Fn(f64) -> f64, crawls: bool| {
        let mut future = Future::standing(0, 0.0);
        for step in 0..STEPS {
            future.way[step + 1] = future.way[step] + told(step as f64 * STEP) * STEP;
        }
        let rival = Rival::of(&Sight { speed, ..standing(0.0, 0.0) }, gap, &future, 0);
        assert!(rival.crawls == crawls);
        let most = |rival: Rival| rival.most_behind_told(&circuit.form, lost, 34.0, 0.0, 0.0);
        (most(rival), most(Rival { crawls: false, ..rival }))
    };
    let (stops, trusts) = most(16.0, 30.0, &|time| if time < 2.0 { 30.0 } else { 0.0 }, true);
    assert!(stops < trusts - 0.5 && stops <= circuit.form.follow(16.0, 30.0, 34.0, false), "{stops} {trusts}");
    let (gains, steady) = (most(30.0, 9.0, &|time| 9.0 + 4.0 * time, false), most(30.0, 9.0, &|_| 9.0, false));
    assert!((gains.0 - steady.0).abs() < 1e-9 && steady.0 < 33.0, "{gains:?} {steady:?}");
}

/// What a bend takes from the brakes behind somebody, of which only a part counts, and that a level straight takes nothing.
#[test]
fn what_brakes_lose() {
    let circuit = oval();
    let caps = circuit.caps(0.95).swap_remove(0);
    let slowest = (0..circuit.count()).min_by(|&a, &b| caps[a].total_cmp(&caps[b])).unwrap();
    let there = slowest as f64 * circuit.spacing();
    let (lost, takes) = (circuit.brakes_lose(there, caps[slowest]).0, circuit.turn_takes(there, caps[slowest]));
    assert!(lost > 0.1 && lost < 0.8 * takes, "{lost} {takes}");
    assert!(circuit.brakes_lose(450.0, 40.0).0 < 0.05 && circuit.brakes_lose(450.0, 40.0).1 < 0.05);
}

/// With somebody near, a car that is off its way goes on from where it is and where it is heading. Alone it goes back.
#[test]
fn a_way_begins_where_the_car_is() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let (distance, speed) = (400.0, 38.0);
    let near = circuit.station(distance);
    let told = Future { way: std::array::from_fn(|step| speed * step as f64 * STEP), ..Future::standing(0, 0.0) };
    let rivals = [Rival::of(&Sight { speed, ..standing(0.0, 0.0) }, 40.0, &told, 0)];
    let begins = |rivals: &[Rival], off: f64, aside: f64| {
        let offset = circuit.targets[3][near] + off;
        let own = Situation {
            tick: 0,
            distance,
            offset,
            speed,
            aside,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals,
            is_lapped: false,
            lets_by: false,
        };
        let mut way = Way::along(&circuit, 3);
        Desk::new(&circuit).choose(&book, &own, &mut way, &mut lap.clone(), Shortlist::None);
        (way.offsets[near] - offset, way.offsets[near + 1] - way.offsets[near])
    };
    // At the edge and on its way over it, it goes on along the edge, without a kink.
    let edge = circuit.room(near).1 - circuit.targets[3][near];
    let (there, heading) = begins(&rivals, edge, 6.0);
    assert!(there.abs() < 1e-9 && heading.abs() < 0.02, "{there} {heading}");
    let (there, heading) = begins(&rivals, 2.0, 2.0);
    assert!(there.abs() < 1e-9 && (heading - circuit.spacing() * 2.0 / speed).abs() < 1e-6, "{there} {heading}");
    assert!(begins(&rivals, 0.5, 0.0).0.abs() > 0.4 && begins(&[], 2.0, 0.0).0.abs() > 1.9);
}

/// A way to a lane bends evenly in that lane's part of the road and no further, or all ways become the same one and a quicker
/// car is held up. The lane on which it defends stays as it is: on a gentle way it closed the inside too late.
#[test]
fn even_ways_keep_to_their_part() {
    let circuit = oval();
    let caps = &circuit.caps(0.9)[0];
    let slowest = (0..circuit.count()).min_by(|&a, &b| caps[a].total_cmp(&caps[b])).unwrap();
    let (speed, spacing) = (0.8 * caps[slowest], circuit.spacing());
    let distance = (slowest as f64 * spacing - 2.0 * speed).rem_euclid(circuit.course.length);
    let own = Situation {
        tick: 0,
        distance,
        offset: circuit.targets[0][circuit.station(distance)],
        speed,
        aside: 0.0,
        gear: 2,
        air: 1.0,
        share: 0.9,
        rivals: &[],
        is_lapped: false,
        lets_by: false,
    };
    let mut room = Room { offsets: Vec::new(), rooms: Vec::new(), points: Vec::new() };
    for lane in 1..TARGETS {
        let before = Way { left: 4.0 * speed, ..Way::along(&circuit, lane) };
        let mut way = before.clone();
        way.even_out(&circuit, &own, (f64::MIN, f64::MAX), &mut room);
        assert!(way.offsets != before.offsets, "{lane}");
        for (i, offset) in way.offsets.iter().enumerate() {
            let (right, left) = circuit.room(i);
            let share = (offset - right) / (left - right);
            assert!(share > PARTS[lane].0 - 1e-6 && share < PARTS[lane].1 + 1e-6, "{lane} {i} {share}");
        }
        // It keeps to its side of whoever is beside it, to the right or to the left.
        let here = circuit.targets[lane][circuit.station(distance)];
        for (low, high) in [(here - 0.02, f64::MAX), (f64::MIN, here + 0.02)] {
            let mut way = Way::along(&circuit, lane);
            way.even_out(&circuit, &own, (low, high), &mut room);
            for k in 0..(2.0 * speed / spacing) as usize {
                let offset = way.offsets[(circuit.station(distance) + k) % circuit.count()];
                assert!(offset > low - 1e-6 && offset < high + 1e-6, "{lane} {k} {offset} {low} {high}");
            }
        }
        let mut way = Way { guard: Some((lane, slowest)), ..before.clone() };
        way.even_out(&circuit, &own, (f64::MIN, f64::MAX), &mut room);
        assert!(way.offsets == before.offsets, "{lane}");
    }
}

/// Too close behind in m for the door to be closed on them.
const CLOSE_BEHIND: f64 = 4.5;

/// A way that it keeps is worth as much with an opponent or racing person behind who has told to come onto it, since
/// they have to look out. A non-racing hazard or a leader doesn't, and a change in front of somebody counts, also once
/// it has begun.
#[test]
fn it_keeps_its_way_ahead_of_an_opponent() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let distance = 400.0;
    // Its worths with a car `behind` m behind on this lane, which gets to it after 2 s and stays there.
    // It has only begun to go to `begins`, if there is one.
    let worths_at = |speed: f64, behind: f64, lane: usize, comes: bool, is_guess: bool, wide: f64, laps: bool, begins: Option<usize>| {
        let its = circuit.targets[lane][circuit.station(distance)];
        let mut told = Future { is_guess, wide, ..Future::standing(0, its) };
        for step in 0..STEPS {
            let time = step as f64 * STEP;
            told.way[step + 1] = told.way[step] + (speed + if comes && time < 2.0 { 4.5 } else { 0.0 }) * STEP;
        }
        let rivals = [Rival { laps, ..Rival::of(&Sight { speed, ..standing(0.0, its) }, -behind, &told, 0) }];
        let own = Situation {
            tick: 0,
            distance,
            offset: circuit.targets[4][circuit.station(distance)],
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        let mut desk = Desk::new(&circuit);
        let from = Way::along(&circuit, 4);
        let mut way = from.clone();
        if let Some(target) = begins {
            way.turn(&circuit, &own, &from, target);
        }
        desk.choose(&book, &own, &mut way, &mut lap.clone(), Shortlist::None);
        desk.scores.map(|score| score.unwrap())
    };
    let worths_of = |lane, comes, is_guess, wide, laps, begins| worths_at(38.0, 9.0, lane, comes, is_guess, wide, laps, begins);
    let worths = |lane: usize, comes: bool, is_guess: bool| worths_of(lane, comes, is_guess, 0.0, false, None);
    let (near, comes) = (worths(4, false, false)[4], worths(4, true, false)[4]);
    assert!((near - comes).abs() < 5.0, "{near} {comes}");
    // A racing person behind also has to look out so we hold our line/defence instead of jumping aside,
    // while a sliding/non-racing hazard behind still triggers avoidance.
    assert!((worths(4, false, true)[4] - worths(4, true, true)[4]).abs() < 5.0);
    let hazard = worths_of(4, false, true, 0.2, false, None)[4] - worths_of(4, true, true, 0.2, false, None)[4];
    assert!(hazard > 60.0, "{hazard}");
    // It closes the door on an opponent who isn't beside it yet, but not right in front of their nose.
    let across_at = |speed: f64, behind: f64, begins: Option<usize>| {
        let worth = |comes: bool| worths_at(speed, behind, 2, comes, false, 0.0, false, begins)[2];
        worth(false) - worth(true)
    };
    let across = |behind: f64, begins: Option<usize>| across_at(38.0, behind, begins);
    assert!(across(9.0, None).abs() < 5.0 && across(CLOSE_BEHIND, None) > 60.0, "{} {}", across(9.0, None), across(CLOSE_BEHIND, None));
    // Nor below `DOOR_SPEED`, as at the start.
    let (slow, quick) = (across_at(29.0, 7.0, None), across_at(31.0, 7.0, None));
    assert!(slow > 60.0 && quick.abs() < 5.0, "{slow} {quick}");
    // Nor does it keep a way yet to which it has only begun to move, and a leader counts.
    let begun = across(CLOSE_BEHIND, Some(2));
    let leads = worths_of(4, false, false, 0.0, true, None)[4] - worths_of(4, true, false, 0.0, true, None)[4];
    assert!(begun > 60.0 && leads > 60.0, "{begun} {leads}");
}

/// Behind a car that stands, whoever waits right behind it takes nothing from its way round, whatever they have told. A
/// stranger there does, and so does an opponent who still rolls up.
#[test]
fn the_first_in_a_queue_sets_off_first() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let distance = 400.0;
    let here = circuit.targets[1][circuit.station(distance)];
    let parked = Future::standing(0, here);
    // The best way round with nobody behind, or with somebody who told to drive past on the left.
    let best = |behind: Option<(bool, bool)>| {
        let (stands, is_guess) = behind.unwrap_or((true, false));
        let mut told = Future { is_guess, ..Future::standing(0, here + 2.1) };
        for step in 0..STEPS {
            told.way[step + 1] = told.way[step] + 5.0 * step as f64 * STEP * STEP;
        }
        let ahead = Rival { stands: true, ..Rival::of(&standing(0.0, here), 20.0, &parked, 0) };
        let waits = Rival { stands, ..Rival::of(&standing(0.0, here + 2.1), -circuit.form.length - 0.5, &told, 0) };
        let rivals = [ahead, waits];
        let own = Situation {
            tick: 0,
            distance,
            offset: here,
            speed: 0.0,
            aside: 0.0,
            gear: 0,
            air: 1.0,
            share: 0.9,
            rivals: if behind.is_some() { &rivals } else { &rivals[..1] },
            is_lapped: false,
            lets_by: false,
        };
        let mut desk = Desk::new(&circuit);
        desk.choose(&book, &own, &mut Way::along(&circuit, 1), &mut lap.clone(), Shortlist::None);
        desk.scores[2..].iter().fold(f64::MIN, |most, score| most.max(score.unwrap()))
    };
    let (alone, waits) = (best(None), best(Some((true, false))));
    let (rolls, stranger) = (best(Some((false, false))), best(Some((true, true))));
    assert!(alone > 20.0 && (alone - waits).abs() < 5.0, "{alone} {waits}");
    assert!(rolls < alone - 40.0 && stranger < alone - 40.0, "{rolls} {stranger}");
}

/// Once it brakes, a way that it keeps is worth as much with an opponent who comes across close behind. Before that, it is
/// worth less, or somebody much quicker would be held up.
#[test]
fn it_changes_no_sides_on_the_brakes() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    // Where the plan's speed has been falling by 6 m/s² for a while, or where it doesn't change.
    let find = |is_right: fn(f64) -> bool| {
        lap.marks.windows(3).position(|marks| marks.iter().all(|mark| is_right(mark.acceleration))).unwrap() + 2
    };
    let (brakes, rolls) = (find(|change| change < -6.0), find(|change| change.abs() < 0.2));
    let worth = |i: usize, comes: bool| {
        let (distance, slows) = (lap.marks[i].distance, lap.marks[i].acceleration.min(0.0));
        // This lane allows a little more than the line.
        let speed = lap.marks[i].speed + 2.0;
        let lane = |lane: usize| circuit.targets[lane][i];
        let mut told = Future::standing(0, lane(5));
        for step in 0..STEPS {
            told.way[step + 1] = told.way[step] + (speed + slows * step as f64 * STEP) * STEP;
            told.offset[step + 1] = lane(if comes { 2 } else { 5 });
        }
        let rivals = [Rival::of(&Sight { speed, ..standing(0.0, lane(5)) }, -CLOSE_BEHIND, &told, 0)];
        let own = Situation {
            tick: 0,
            distance,
            offset: lane(2),
            speed,
            aside: 0.0,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
            is_lapped: false,
            lets_by: false,
        };
        let mut desk = Desk::new(&circuit);
        desk.choose(&book, &own, &mut Way::along(&circuit, 2), &mut lap.clone(), Shortlist::None);
        desk.scores[2].unwrap()
    };
    let (braking, rolling) = (worth(brakes, false) - worth(brakes, true), worth(rolls, false) - worth(rolls, true));
    assert!(braking.abs() < 5.0 && rolling > 30.0, "{braking} {rolling}");
}

/// What a change costs: more with others near, much more back to where it came from, less and less for 3 s, and no more than
/// usual while it defends. And a way that it is too quick for is worth less, or it ran wide.
#[test]
fn what_changes_cost() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let slowest = (0..circuit.count()).min_by(|&a, &b| caps[0][a].total_cmp(&caps[0][b])).unwrap();
    let told = Future { way: std::array::from_fn(|step| 30.0 * step as f64 * STEP), ..Future::standing(0, 0.0) };
    let rivals = [Rival::of(&Sight { speed: 30.0, ..standing(0.0, 0.0) }, 100.0, &told, 0)];
    let own = |tick: u64, speed: f64, has_rival: bool| Situation {
        tick,
        distance: slowest as f64 * circuit.spacing(),
        offset: circuit.targets[0][slowest],
        speed,
        aside: 0.0,
        gear: 2,
        air: 1.0,
        share: 0.9,
        rivals: &rivals[..has_rival as usize],
        is_lapped: false,
        lets_by: false,
    };
    let way = Way { before: Some((2, 0)), ..Way::along(&circuit, 0) };
    let price = |way: &Way, tick: u64, has_rival: bool, target: usize| {
        let own = own(tick, 30.0, has_rival);
        Prices::of(&circuit, &own, way).change(&circuit, &own, target)
    };
    let usual = price(&way, 0, false, 3);
    assert!(price(&way, 0, true, 3) > 1.5 * usual);
    assert!(price(&Way { guard: Some((4, slowest)), ..way.clone() }, 0, true, 3) == usual);
    let back = |tick: u64| price(&way, tick, true, 2) - price(&way, tick, true, 3);
    assert!(back(0) > 10.0 && back(1_500) < 0.6 * back(0) && back(1_500) > 0.4 * back(0) && back(3_000) == 0.0);
    let worth = |speed: f64| {
        let mut desk = Desk::new(&circuit);
        desk.choose(&book, &own(0, speed, false), &mut Way::along(&circuit, 0), &mut lap.clone(), Shortlist::None);
        desk.scores[0].unwrap()
    };
    let cap = caps[0][slowest];
    assert!(worth(0.95 * cap) > worth(1.2 * cap), "{} {}", worth(0.95 * cap), worth(1.2 * cap));
}

/// With the last room, whoever comes behind a car that brakes fully, down to a stop or a bend's speed, gets away without a
/// touch, and with 4 m less they don't.
#[test]
fn the_last_room() {
    let form = oval().form;
    for (own, its, least) in [(58.0, 48.0, 20.0), (40.0, 36.0, 15.0), (30.0, 28.0, 0.0)] {
        // Both brake as hard as they can be sure of, and the one behind 0.2 s later.
        let left = |gap: f64| {
            let (mut gap, mut own, mut its, mut closest) = (gap - form.length, own, its, f64::MAX);
            let slows = super::SURE * (form.brakes + (form.hardest - form.brakes) * (own / super::FAST).min(1.0).powi(2)) * DT;
            for tick in 0..8_000 {
                its = (its - slows).max(least);
                own = if tick < 200 { own } else { (own - slows).max(least) };
                gap += (its - own) * DT;
                closest = closest.min(gap);
            }
            closest
        };
        let room = form.last_room(own, its, least);
        assert!(left(room) > 0.0 && left(room - 4.0) < 0.0, "{own} {its}: {} {}", left(room), left(room - 4.0));
    }
    // One that is slower than the other one will ever be needs no room to brake.
    assert!(form.last_room(20.0, 40.0, 38.0) < form.length + 1.0);
}

/// Whoever stands is seen from where one can still stop, however quick one is, and those who drive from no further than before.
#[test]
fn how_far_it_sees() {
    let form = oval().form;
    for speed in [10.0, 30.0, 52.0, 80.0] {
        let slows = 0.9 * (form.brakes + (form.hardest - form.brakes) * (speed / super::FAST).min(1.0).powi(2));
        let far = sees(&form, speed, 0.0);
        assert!(far > form.length + 0.5 * speed * speed / slows && far >= 3.5 * speed, "{speed} {far}");
        assert!(sees(&form, speed, -30.0) == far && sees(&form, speed, 20.0) == sees(&form, 0.0, 0.0));
    }
}

/// Its choice of a way also counts a car that hardly moves from there on, and one that drives only from nearer.
#[test]
fn it_compares_ways_for_a_slow_car_far_ahead() {
    let contest = Contest::new(&oval(), &start(&[0.9], 1)).unwrap();
    let (states, runners) = (contest.field().states(), contest.field().runners());
    let mut cars: Vec<_> = states.iter().zip(runners).map(|(state, runner)| (state.clone(), runner.progress().metres())).collect();
    let place = runners[1].place().unwrap();
    cars[1].0.chassis.velocity = contest.circuit.track().centre(place.distance).forward * 50.0;
    let mut contest = contest.moving(&cars);
    let mut ways = |speed: f64| {
        // The two ticks in which the driver in seat 1 decides.
        for tick in [32, 33] {
            asked(&mut contest, tick, false, &[Sight { speed, ..standing(place.distance + 140.0, place.offset) }]);
        }
        contest.reason(1).unwrap().scores.iter().flatten().count()
    };
    assert!(ways(0.0) == WAYS && ways(4.0) == WAYS && ways(20.0) < WAYS);
}

/// Only cars that still race lap each other, and only from half a lap on.
#[test]
fn who_laps_whom() {
    let (length, own) = (1_000.0, Some(5_000.0));
    let of = |its: f64| laps(own, Some(its), length);
    assert!(of(6_000.0) == (true, false) && of(4_000.0) == (false, true));
    assert!(of(5_600.0) == (true, false) && of(4_400.0) == (false, true));
    assert!([4_600.0, 4_990.0, 5_000.0, 5_010.0, 5_400.0].iter().all(|&its| of(its) == (false, false)));
    assert!(laps(None, Some(4_000.0), length) == (false, false) && laps(own, None, length) == (false, false));
}

/// Whoever comes the wrong way counts until they have passed each other, and others also when they are behind.
#[test]
fn who_is_near() {
    let length = oval().form.length;
    assert!(is_near(length, 3.0, 50.0, -40.0) && is_near(length, -10.0, 50.0, -40.0) && !is_near(length, -30.0, 50.0, -40.0));
    assert!(is_near(length, -30.0, 50.0, 40.0) && !is_near(length, 9.0, 50.0, -40.0) && !is_near(length, 9.0, 50.0, 40.0));
    assert!(is_near(length, -30.0, 50.0, -1.0));
}

/// Opponents close behind each other don't brake where the road is free, so the last one isn't left behind.
#[test]
fn a_field_stays_together() {
    let circuit = oval();
    let mut contest = Contest::new(&circuit, &start(&[0.95; 7], 1)).unwrap();
    let caps = circuit.caps(0.9).swap_remove(1);
    let (mut brakes, mut ticks) = (0, 0);
    while contest.field().time() < 9_000 {
        contest.step(&[]);
        for seat in 1..8 {
            let runner = &contest.field().runners()[seat];
            let (speed, place) = (runner.snapshot().body.velocity.length(), runner.place().unwrap());
            // Not before the first bend that needs brakes, on any lane.
            if contest.field().time() > 0 && caps[circuit.station(place.distance + 30.0)] > speed + 3.0 {
                ticks += 1;
                brakes += (contest.orders()[seat].input.brake > 0.1) as u32;
            }
        }
    }
    assert!(ticks > 30_000 && brakes < ticks / 50, "{brakes} of {ticks}");
}

/// A person in front of four opponents brakes as hard as possible, at twelve places. The opponents never hit each other
/// hard. They may hit the person, whom they don't expect to do that, but only at less than `hard`.
#[test]
fn a_row_of_cars_brakes() {
    let circuit = oval();
    for turn in 0..12 {
        let ahead = Start { grid: vec![0, 1, 2, 3, 4], ..start(&[0.95, 0.94, 0.96, 0.95], 3) };
        let mut contest = Contest::new(&circuit, &ahead).unwrap();
        contest.pilots[0].as_mut().unwrap().share = 0.7;
        let from = 20_000 + 2_300 * turn;
        for tick in 0..from + 6_000 {
            let mut own = contest.order_of(0);
            if tick >= from {
                own.input = ControlInput { throttle: 0.0, brake: 1.0, ..own.input };
            }
            contest.step(&[own]);
            let most = hard(&contest);
            for touch in contest.field().together().touches().iter().filter(|touch| touch.speed >= 2.0) {
                assert!(touch.cars.contains(&0) && touch.speed < most, "{touch:?} in tick {tick}, braking from {from}");
            }
        }
    }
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

/// It is out at once, on the grid as well as later, and the others race on. A person isn't sent home.
#[test]
fn a_driver_can_be_sent_home() {
    let circuit = oval();
    for time in [10, 9000] {
        let mut contest = Contest::new(&circuit, &start(&[0.9, 0.8], 1)).unwrap();
        for _ in 0..time {
            drive(&mut contest);
        }
        let before = contest.hash();
        contest.send_home(0);
        contest.send_home(7);
        assert!(contest.hash() == before);
        contest.send_home(1);
        assert!(contest.hash() != before);
        drive(&mut contest);
        let fate = |seat: usize| contest.field().runners()[seat].fate();
        assert!(fate(1) == Fate::Out && !contest.field().runners()[1].is_on_road());
        assert!(fate(0) != Fate::Out && fate(2) != Fate::Out);
        while contest.field().phase() != Phase::Ended {
            drive(&mut contest);
        }
        assert!(matches!(contest.field().runners()[2].fate(), Fate::Finished(_)) && contest.field().order()[2] == 1);
    }
}

/// Alone on the grid, the strongest has the throttle down in the first tick, and the weakest 0.2 s later. It is over once
/// the car is on its way, and a car that is put back begins without it.
#[test]
fn getting_away() {
    use super::pilot::delay;
    assert!(field_of(100.0, 11, 1).iter().all(|share| delay(*share) == 0) && delay(1.5) == 0);
    assert!(delay(0.78) == 100 && delay(0.6) == 200 && delay(0.05) == 200);
    let circuit = oval();
    for share in [1.0, 0.8, 0.6] {
        let mut contest = Contest::new(&circuit, &start(&[share], 1)).unwrap();
        while contest.field().phase() != Phase::Racing {
            contest.step(&[Order::NONE]);
        }
        let late = delay(share);
        loop {
            contest.step(&[Order::NONE]);
            // The order was given before this tick.
            let given = contest.field().time() - 1;
            let input = contest.orders()[1].input;
            let speed = contest.field().runners()[1].snapshot().body.velocity.length();
            assert!((input.throttle, input.brake) == if given < late { (0.0, 1.0) } else { (1.0, 0.0) }, "{given}");
            assert!(given < 4_500);
            if speed >= 19.9 {
                break;
            }
        }
        let is_launching = |contest: &Contest| contest.pilots[1].as_ref().unwrap().is_launching();
        assert!(is_launching(&contest));
        for _ in 0..200 {
            contest.step(&[Order::NONE]);
        }
        assert!(!is_launching(&contest));
    }
    // Somebody stands right ahead of it, on its way, so it doesn't push.
    let mut contest = Contest::new(&circuit, &start(&[1.0], 1)).unwrap();
    let place = contest.field().runners()[1].place().unwrap();
    while contest.field().phase() != Phase::Racing {
        contest.step(&[Order::NONE]);
    }
    let ahead = standing(place.distance + 4.5, place.offset);
    assert!(asked(&mut contest, 0, false, &[ahead]).input.throttle == 0.0);
}

/// What the judge compares with: a kind for each car, whatever its setup, and the time that the quickest one of the kind
/// needs at each place.
#[test]
fn each_kind_of_car_has_a_reference_lap() {
    let (mut dressed, mut heavy) = (car(), car());
    dressed.powertrain.final_ratio *= 1.05;
    dressed.chassis.front.anti_roll *= 1.2;
    heavy.chassis.sprung_mass *= 1.3;
    let mut other = heavy.clone();
    other.powertrain.final_ratio *= 1.05;
    // Of one that is alone in the race.
    let alone = |seat: Seat| {
        let contest = Contest::new(&oval(), &Start { seats: vec![seat], grid: vec![0], ..start(&[], 1) }).unwrap();
        contest.reference().times.remove(0)
    };
    let own = alone(Seat::Driver(0.8));
    let [with_dressed, with_heavy, with_other] = [&dressed, &heavy, &other].map(|car| alone(Seat::Person(car.clone())));
    let mut seats: Vec<Seat> = [dressed, heavy, other].map(Seat::Person).to_vec();
    seats.extend([Seat::Empty, Seat::Driver(0.8)]);
    let contest = Contest::new(&oval(), &Start { seats, grid: vec![0, 1, 2, 4], ..start(&[], 1) }).unwrap();
    let Reference { times, kinds } = contest.reference();
    assert!(kinds == [0, 1, 1, 0, 0] && times.len() == 2);
    // Each of the two is the quicker one somewhere. The opponents' car counts without an opponent, too.
    let is_quicker = |one: &[f64], other: &[f64]| one.iter().zip(other).any(|(one, other)| one < other);
    assert!(is_quicker(&with_heavy, &with_other) && is_quicker(&with_other, &with_heavy));
    assert!(times[1].iter().enumerate().all(|(i, time)| *time == with_heavy[i].min(with_other[i])));
    assert!(times[0] == with_dressed && is_quicker(&with_dressed, &own) && !is_quicker(&own, &with_dressed));
    for (times, car) in [own, with_heavy].iter().zip([&contest.circuit.car, contest.race().car(1).unwrap()]) {
        let circuit = &contest.circuit;
        let plan = driver::Plan::along(&circuit.course, &Limits::of(car), &circuit.line.offsets, 1.0);
        assert!((times.iter().sum::<f64>() - plan.time).abs() < 0.01);
        for (piece, time) in times.iter().enumerate() {
            let middle = &plan.marks[(piece * 2 + 1) * plan.marks.len() / (2 * times.len())];
            let way = circuit.course.length / times.len() as f64 * middle.spacing / circuit.spacing();
            assert!((time * middle.speed / way - 1.0).abs() < 0.03, "{piece}: {time} s at {} m/s", middle.speed);
        }
    }
    assert!(times[1].iter().sum::<f64>() > times[0].iter().sum::<f64>() + 0.5);
}
