//! On the oval of `simlab/physics`, with a line that nobody has practised. Whole races on the real track are for
//! `simlab/race`.

use std::sync::Arc;

use race::{Fate, Order, Phase, Refusal, Wish};
use sim::Car;
use tb_types::{Aids, ControlInput, DT};

use super::circuit::TARGETS;
use super::future::{Future, Rival, STEP, STEPS};
use super::pilot::View;
use super::sights::Sight;
use super::ways::{guard, sides, Book, Desk, Situation, Way};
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

/// The person drives as an opponent would who has all the grip.
fn drive(contest: &mut Contest) {
    let own = contest.order_of(0);
    contest.step(&[own]);
}

/// Two opponents and a person, from the grid to the end. The quicker ones get past, all finish, and afterwards the
/// person's car is driven on.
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
    assert!(is_home(&contest, 0) && is_home(&contest, 1) && contest.field().order() == [1, 0, 2]);
    // The last one still comes home, then it ends with the results.
    while contest.field().phase() != Phase::Ended {
        drive(&mut contest);
    }
    assert!(contest.field().are_results_open() && is_home(&contest, 2));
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
    contest.pilots[1].as_mut().unwrap().guard();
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
    let (mut past, mut most_aside) = (Vec::new(), 0.0_f64);
    for _ in 0..9_000 {
        contest.step(&[]);
        let runner = &contest.field().runners()[1];
        past.push((runner.place().unwrap(), runner.snapshot().body.velocity.length()));
        most_aside = most_aside.max(contest.sights.of(1).unwrap().aside.abs());
    }
    // It moved across the track on the way, and was seen to do so.
    let moves = past.windows(2).map(|two| (two[1].0.offset - two[0].0.offset).abs() / DT);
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
    };
    contest.pilots[1].as_mut().unwrap().order(&view, &mut Desk::new(&contest.circuit)).0
}

fn standing(distance: f64, offset: f64) -> Sight {
    Sight { distance, offset, speed: 0.0, aside: 0.0, slows: 0.0, slides: false }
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

/// It never hits a car that brakes as hard as it can, whether that is quick or slow, and gets past it.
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
    let guess = |sight: &Sight| Future::guess(7, &circuit, &caps, sight);
    // Where one could go flat out.
    let quickest = (0..circuit.count()).max_by(|a, b| caps[*a].total_cmp(&caps[*b])).unwrap();
    let straight = quickest as f64 * circuit.spacing();
    let still = guess(&standing(straight, 2.0));
    assert!(still.is_guess && still.tick == 7 && still.way == [0.0; STEPS + 1] && still.offset == [2.0; STEPS + 1]);
    // It goes on as quickly as now, but no quicker than the bends allow, and comes back to the line.
    let moving = Sight { speed: 25.0, ..standing(straight, line(straight) + 1.0) };
    let future = guess(&moving);
    assert!((future.way[5] - 25.0).abs() < 1e-9);
    let away = |step: usize| (future.offset[step] - line(straight + future.way[step])).abs();
    assert!(away(1) > 0.8 && away(STEPS) < 0.4);
    let quick = guess(&Sight { speed: 90.0, ..moving });
    assert!((1..STEPS).all(|step| {
        quick.way[step + 1] - quick.way[step] <= caps[circuit.station(straight + quick.way[step])] * STEP + 1e-9
    }));
    // Brakes go on for a second.
    let braking = guess(&Sight { slows: 10.0, ..moving });
    assert!((braking.at(3.0).2 - 15.0).abs() < 1e-6 && braking.way.windows(2).all(|two| two[1] >= two[0]));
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

/// Cars beside each other share the road, and leave more to a stranger.
#[test]
fn each_keeps_to_its_side() {
    let circuit = oval();
    let told = Future::standing(0, 0.0);
    let guessed = Future { is_guess: true, ..told.clone() };
    let room = circuit.room(0);
    let of = |rivals: &[(f64, f64, f64, bool)]| {
        let rivals: Vec<Rival> = rivals
            .iter()
            .map(|&(gap, offset, speed, is_guess)| {
                let sight = Sight { speed, ..standing(0.0, offset) };
                Rival::of(&sight, gap, if is_guess { &guessed } else { &told }, 0)
            })
            .collect();
        let own = Situation {
            tick: 0,
            distance: 0.0,
            offset: 0.0,
            speed: 30.0,
            gear: 2,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
        };
        sides(&circuit, &own)
    };
    let half = 0.5 * WIDTH + 0.3;
    let is = |found: (f64, f64), low: f64, high: f64| {
        (found.0 - low).abs() < 1e-9 && (found.1 - high).abs() < 1e-9
    };
    assert!(of(&[]) == (f64::MIN, f64::MAX));
    let (low, high) = of(&[(1.0, 2.4, 30.0, false)]);
    assert!(low == f64::MIN && (high - (1.2 - half)).abs() < 1e-9);
    let (low, high) = of(&[(-1.0, -2.4, 30.0, true)]);
    assert!(high == f64::MAX && (low - (half + 0.3 - 1.2)).abs() < 1e-9);
    assert!(is(of(&[(1.0, 2.6, 30.0, false), (2.0, -2.8, 30.0, false)]), half - 1.4, 1.3 - half));
    // Ahead, behind, soon beside, and past within a moment.
    assert!(of(&[(9.0, 2.4, 30.0, false), (-9.0, -2.4, 30.0, false), (3.0, 0.5, 30.0, false)]) == (f64::MIN, f64::MAX));
    assert!(of(&[(9.0, 2.4, 24.0, false)]).1 < 1.0 && of(&[(-9.0, 2.4, 60.0, false)]).1 < 1.0);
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
    contest.pilots[1].as_mut().unwrap().way = Way { target: TARGETS - 1, offsets: lane, left: 0.0, guard: None };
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

/// Who slides across the road is taken to slide on until they stand, and to be as wide as a car is long.
#[test]
fn sliding_cars() {
    let circuit = oval();
    let caps = circuit.caps(1.0).swap_remove(0);
    let sliding = Sight { speed: 20.0, slides: true, ..standing(100.0, 1.0) };
    let future = Future::guess(0, &circuit, &caps, &sliding);
    assert!(future.at(5.0).2 == 0.0 && future.offset == [1.0; STEPS + 1], "{future:?}");
    assert!((future.way[STEPS] - 40.0).abs() < 3.0 && (2.0 * future.wide - (LENGTH - WIDTH)).abs() < 1e-9);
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

/// Before a bend, with somebody close behind, it takes the lane inside of it. It does so once, and not towards a car
/// beside it.
#[test]
fn defence() {
    let circuit = oval();
    let caps = circuit.caps(0.9);
    let lap = circuit.plan(&circuit.limits, 0.9);
    let book = Book { circuit: &circuit, limits: &circuit.limits, lap: &lap, caps: &caps };
    let count = circuit.count();
    let speed = 45.0;
    // 100 m before the place where 45 m/s are too many.
    let is_free = |i: usize| (0..40).all(|k| caps[0][(i + k) % count] > speed + 1.5);
    let brakes = (0..count).find(|&i| is_free(i) && caps[0][(i + 40) % count] <= speed + 1.5).unwrap() + 40;
    let away = |metres: f64| ((brakes + count) as f64 - metres / circuit.spacing()) * circuit.spacing();
    let told = Future::standing(0, 0.0);
    let of = |distance: f64, gap: f64, its_speed: f64, before: Option<(usize, usize)>| {
        let rivals = [Rival::of(&Sight { speed: its_speed, ..standing(0.0, 2.5) }, gap, &told, 0)];
        let own = Situation {
            tick: 0,
            distance,
            offset: 0.0,
            speed,
            gear: 3,
            air: 1.0,
            share: 0.9,
            rivals: &rivals,
        };
        guard(&book, &own, &Way { guard: before, ..Way::along(&circuit, 0) })
    };
    let (lane, bend) = of(away(100.0), -10.0, 46.0, None).unwrap();
    let (right, left) = circuit.room(bend);
    assert!(circuit.targets[lane][bend] * (circuit.targets[0][bend] - 0.5 * (left + right)) > 0.0);
    assert!(caps[0][bend] <= caps[0][(bend + 1) % count] && caps[0][bend] <= caps[0][(bend + count - 1) % count]);
    // Beside it, too far behind, too slow, ahead, and too close to the brakes.
    assert!(of(away(100.0), -3.0, 46.0, None).is_none() && of(away(100.0), -30.0, 46.0, None).is_none());
    assert!(of(away(100.0), -10.0, 40.0, None).is_none() && of(away(100.0), 10.0, 46.0, None).is_none());
    assert!(of(away(30.0), -10.0, 46.0, None).is_none());
    // It stays with what it has begun until the bend is behind it.
    let begun = Some((lane, bend));
    assert!(of(away(30.0), -3.0, 46.0, begun) == begun);
    let past = (bend + 2) as f64 * circuit.spacing();
    assert!(of(past, -3.0, 46.0, begun).is_none());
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

/// How quickly one may go behind another car.
#[test]
fn following() {
    assert!(follow(4.0, 0.0, 0.0) == 0.0 && follow(4.0, 20.0, 20.0) < 14.0);
    let (near, far) = (follow(20.0, 20.0, 20.0), follow(60.0, 20.0, 20.0));
    assert!(near > 20.0 && far > near && follow(20.0, 20.0, 40.0) < near);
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
