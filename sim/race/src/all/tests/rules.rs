//! With the rules on. What the judge goes by has its tests in `sim/stewards`. These show that it gets to see the race, and
//! that the race does what it says.

use sim::Presence;
use stewards::{Flag, Ground, Kind, Stewards, What};
use tb_types::SurfaceKind;

use super::super::rules::ride_of;
use super::*;

pub(super) fn judge(field: &Field) -> &Stewards {
    field.stewards().unwrap()
}

/// Three cars that are far from each other, 25 s after the start, when yellow flags are shown. The first one stands at
/// 60 m, on a straight.
fn standing(race: &Race) -> Field {
    let mut field = started(race);
    run(race, &mut field, 25_000);
    for (place, at) in [(0, 60.0), (1, 400.0), (2, 600.0)] {
        put(race, &mut field, place, at, 0.0);
    }
    run(race, &mut field, 3);
    field
}

/// Keeps cars at these speeds along the track, whatever slows them.
pub(super) fn hold(race: &Race, field: &mut Field, ticks: u64, cars: &[(usize, f64)]) {
    for _ in 0..ticks {
        for &(place, speed) in cars {
            let at = field.runners()[place].place().unwrap().distance;
            field.states[place].chassis.velocity = race.track().centre(at).forward * speed;
        }
        race.step(field, &[]);
    }
}

/// Whether car 1 touches car 0, which it comes to from 20 m behind it.
fn hits(race: &Race, field: &mut Field, orders: &[Order]) -> bool {
    let at = field.runners()[0].progress().metres() - 20.0;
    put(race, field, 1, at, 25.0);
    (0..1_500).any(|_| {
        race.step(field, orders);
        !field.together().touches().is_empty()
    })
}

#[test]
fn off_unless_asked_for() {
    let race = race(3, 1);
    let mut field = standing(&race);
    run(&race, &mut field, 5_100);
    assert!(!race.has_rules() && field.stewards().is_none() && !field.is_see_through(0));
    assert!(hits(&race, &mut field, &wishes(3, &[(0, Wish::Unsteered)])));
}

/// As long as nobody is see-through, the cars drive as without a judge.
#[test]
fn a_judge_that_has_nothing_to_say_changes_nothing() {
    let (off, on) = (race(4, 1), race(4, 1).with_rules());
    let (mut one, mut other) = (off.begin(), on.begin());
    let orders = [Order { input: ControlInput { throttle: 0.4, ..FULL_THROTTLE }, ..Order::NONE }; 4];
    for _ in 0..9_000 {
        off.step(&mut one, &orders);
        on.step(&mut other, &orders);
        assert!((0..4).all(|place| !other.is_see_through(place)));
    }
    assert!(one.states() == other.states() && one.order() == other.order() && one.hash() != other.hash());
}

#[test]
fn a_car_in_the_way_is_driven_through() {
    let race = race(3, 1).with_rules();
    let mut field = standing(&race);
    assert!(hits(&race, &mut field, &[]));
    let mut field = standing(&race);
    run(&race, &mut field, 5_100);
    assert!(field.is_see_through(0) && judge(&field).reasons(0).is_in_the_way && !judge(&field).reasons(0).is_not_driven);
    assert!(!hits(&race, &mut field, &[]) && field.presences[0] == Presence::Apart);
    // It is solid again after it has driven for 1 s, and once there is room.
    put(&race, &mut field, 1, 400.0, 0.0);
    hold(&race, &mut field, 900, &[(0, 20.0)]);
    assert!(field.is_see_through(0));
    hold(&race, &mut field, 200, &[(0, 20.0)]);
    assert!(!field.is_see_through(0) && field.presences[0] == Presence::Full);
}

/// At the lights nobody is in the way, however long they last.
#[test]
fn it_counts_from_the_lights_on() {
    let race = race(2, 1).with_rules();
    let mut field = started(&race);
    run(&race, &mut field, 4_900);
    assert!(!field.is_see_through(0));
    run(&race, &mut field, 200);
    assert!(field.is_see_through(0));
}

#[test]
fn nobody_steers() {
    let race = race(3, 1).with_rules();
    let mut field = standing(&race);
    let unsteered = wishes(3, &[(0, Wish::Unsteered)]);
    // From the first tick on, also if it would be hit in that very one.
    let presence = |field: &mut Field, orders: &[Order]| {
        race.step(field, orders);
        field.presences[0]
    };
    assert!(presence(&mut field, &[]) == Presence::Full && presence(&mut field, &unsteered) == Presence::Apart);
    assert!(field.is_see_through(0) && judge(&field).reasons(0).is_not_driven);
    assert!(!hits(&race, &mut field, &unsteered));
    // Then somebody does again, and there is room.
    put(&race, &mut field, 1, 400.0, 0.0);
    run(&race, &mut field, 3);
    assert!(!field.is_see_through(0));
}

/// Also without contact, where it only informs.
#[test]
fn the_wrong_way() {
    for race in [race(3, 1).with_rules(), race(3, 1).without_contact().with_rules()] {
        let mut field = standing(&race);
        hold(&race, &mut field, 600, &[(0, -10.0)]);
        assert!(judge(&field).is_wrong_way(0) && !field.is_see_through(0));
        hold(&race, &mut field, 1_500, &[(0, -10.0)]);
        assert!(judge(&field).reasons(0).goes_wrong_way && field.is_see_through(0));
    }
}

/// A car that is put back or faults stands in a free place afterwards, and is solid.
#[test]
fn back_on_the_road_it_is_solid() {
    for is_fault in [false, true] {
        let race = race(3, 1).with_rules();
        let mut field = standing(&race);
        run(&race, &mut field, 5_100);
        assert!(field.is_see_through(0));
        if is_fault {
            spoil(&mut field.states[0]);
            race.step(&mut field, &[]);
        } else {
            race.step(&mut field, &wishes(3, &[(0, Wish::PutBack)]));
        }
        run(&race, &mut field, 3);
        assert!(field.runners()[0].is_on_road() && !field.is_see_through(0));
    }
}

/// Who is see-through for two reasons stays so until both are over.
#[test]
fn two_reasons_at_once() {
    let race = race(3, 1).with_rules();
    let mut field = standing(&race);
    for _ in 0..5_100 {
        race.step(&mut field, &wishes(3, &[(0, Wish::Unsteered)]));
    }
    let reasons = judge(&field).reasons(0);
    assert!(reasons.is_not_driven && reasons.is_in_the_way);
    run(&race, &mut field, 10);
    assert!(field.is_see_through(0) && !judge(&field).reasons(0).is_not_driven);
}

/// With contact and without it, where being see-through makes no difference.
#[test]
fn a_yellow_flag() {
    for race in [race(3, 1).with_rules(), race(3, 1).without_contact().with_rules()] {
        let mut field = standing(&race);
        // It gets going, and then stops on the road.
        hold(&race, &mut field, 5_100, &[(0, 7.0)]);
        put(&race, &mut field, 1, 10.0, 0.0);
        let is_yellow = |field: &Field| matches!(judge(field).flag(1), Flag::Yellow { ahead } if ahead > 50.0 && ahead < 100.0);
        assert!(judge(&field).flag(1) == Flag::None);
        hold(&race, &mut field, 600, &[(0, 0.0), (1, 7.0)]);
        assert!(is_yellow(&field) && judge(&field).flag(0) == Flag::None && judge(&field).flag(2) == Flag::None);
        // Until nobody can hit it any more.
        hold(&race, &mut field, 4_500, &[(0, 0.0), (1, 0.0)]);
        assert!(field.is_see_through(0) && judge(&field).flag(1) == Flag::None);
    }
}

/// It is shown to a car that is about to be lapped, also in the tick in which that finishes, and not after it.
#[test]
fn a_blue_flag_until_the_finish() {
    let race = race(3, 1).with_rules();
    let mut field = started(&race);
    put(&race, &mut field, 2, goal(&race) - 5.0, 40.0);
    hold(&race, &mut field, 200, &[(2, 40.0)]);
    assert!(has_finished(&field, 2));
    put(&race, &mut field, 0, race.gates.length - 5.0, 20.0);
    put(&race, &mut field, 1, goal(&race) - 25.0, 20.0);
    let mut flags = Vec::new();
    while !has_finished(&field, 0) {
        hold(&race, &mut field, 1, &[(0, 20.0), (1, 20.0)]);
        flags.push(judge(&field).flag(0));
    }
    assert!(flags.len() > 200 && flags[2..].iter().all(|flag| *flag == Flag::Blue), "{flags:?}");
    hold(&race, &mut field, 1, &[(0, 20.0), (1, 20.0)]);
    assert!(!has_finished(&field, 1) && judge(&field).flag(0) == Flag::None);
}

/// Carries these cars, one through the other, from the first straight across the grass to the end of the bend, since a
/// wall stands beside this road. `lap` is where that begins in m.
pub(super) fn cut(race: &Race, field: &mut Field, lap: f64, cars: &[usize]) {
    carry(race, field, lap + 60.0, 312.0, cars);
    let speeds: Vec<(usize, f64)> = cars.iter().map(|&place| (place, 60.0)).collect();
    hold(race, field, 3_000, &speeds);
}

/// The way across the grass alone, between two places in m. The second one is on the lap.
pub(super) fn carry(race: &Race, field: &mut Field, start: f64, end: f64, cars: &[usize]) {
    let speeds: Vec<(usize, f64)> = cars.iter().map(|&place| (place, 60.0)).collect();
    cars.iter().for_each(|&place| put(race, field, place, start, 60.0));
    hold(race, field, 20, &speeds);
    let (from, to) = (field.states[cars[0]].chassis.position, race.track().centre(end).position);
    let ticks = ((to - from).length() / 0.12) as u64;
    for tick in 1..=ticks {
        for &place in cars {
            let chassis = &mut field.states[place].chassis;
            chassis.position = from + (to - from) * (tick as f64 / ticks as f64);
            chassis.velocity = (to - from) * (120.0 / (to - from).length());
        }
        race.step(field, &[]);
    }
}

#[test]
fn a_cut_is_ruled_once() {
    let race = race(2, 1).with_rules();
    let mut field = started(&race);
    cut(&race, &mut field, 0.0, &[0]);
    let rulings = judge(&field).rulings();
    assert!(rulings.len() == 1 && rulings[0].car == 0 && matches!(rulings[0].kind, Kind::Gain { .. }), "{rulings:?}");
}

/// Two rulings in one tick come by the number of the car.
#[test]
fn two_rulings_in_one_tick() {
    let race = race(3, 1).without_contact().with_rules();
    let mut field = started(&race);
    cut(&race, &mut field, 0.0, &[2, 1]);
    let rulings: Vec<(usize, u64)> = judge(&field).rulings().iter().map(|ruling| (ruling.car, ruling.time)).collect();
    assert!(rulings.len() == 2 && rulings[0].0 == 1 && rulings[1].0 == 2 && rulings[0].1 == rulings[1].1, "{rulings:?}");
}

/// How a car drives on after the finish, which the computer may do, doesn't count. Its progress ends there too, so this holds
/// for two reasons. That it isn't racing any more is what the blue flag shows above.
#[test]
fn after_the_finish_nothing_is_ruled() {
    let race = race(2, 1).with_rules();
    let mut field = started(&race);
    put(&race, &mut field, 0, goal(&race) - 5.0, 40.0);
    hold(&race, &mut field, 200, &[(0, 40.0)]);
    assert!(has_finished(&field, 0));
    cut(&race, &mut field, goal(&race), &[0]);
    assert!(judge(&field).rulings().is_empty() && judge(&field).flag(0) == Flag::None);
}

/// Whoever leaves in front of others is no danger to them any more.
#[test]
fn who_leaves_is_gone() {
    let race = race(3, 1).with_rules();
    let mut field = standing(&race);
    hold(&race, &mut field, 5_100, &[(0, 7.0)]);
    put(&race, &mut field, 1, 10.0, 0.0);
    hold(&race, &mut field, 600, &[(0, 0.0), (1, 7.0)]);
    assert!(judge(&field).flag(1) != Flag::None);
    race.step(&mut field, &wishes(3, &[(0, Wish::Leave)]));
    race.step(&mut field, &[]);
    assert!(judge(&field).flag(1) == Flag::None && field.presences[0] == Presence::Absent);
    run(&race, &mut field, 6_000);
    assert!(!judge(&field).reasons(0).any() && judge(&field).flag(1) == Flag::None);
}

/// Equal orders give equal races, and the hash knows the judge.
#[test]
fn the_hash_has_the_judge() {
    let race = race(3, 1).with_rules();
    let drive = |wish: Wish| {
        let mut field = standing(&race);
        race.step(&mut field, &wishes(3, &[(0, wish)]));
        field
    };
    let (one, same, other) = (drive(Wish::None), drive(Wish::None), drive(Wish::Unsteered));
    assert!(one.hash() == same.hash() && one.hash() != other.hash() && one.states() == other.states());
}

/// Also with an empty place, and with cars that leave.
#[test]
fn any_orders_are_fine_with_rules() {
    let entries = [entry(true), entry(true), None, entry(false), entry(false)];
    let race = Race::new(oval(), &entries, 2, &[0, 1, 3, 4], 1).unwrap().with_rules();
    for seed in 9..11 {
        let mut dice = Dice::new(seed);
        let mut field = race.begin();
        let mut orders = wishes(5, &[]);
        for tick in 0..40_000 {
            if tick % 50 == 0 {
                for order in &mut orders {
                    let numbers = [-1.0, 1.0, 0.5, 0.0, f64::NAN, 1e300];
                    let mut number = || numbers[dice.below(6) as usize];
                    order.input = ControlInput { steering: number(), throttle: number(), brake: number(), ..order.input };
                    order.wish = match dice.below(1000) {
                        0 => Wish::Leave,
                        1..200 => Wish::PutBack,
                        200..400 => Wish::Unsteered,
                        400..600 => Wish::Away,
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
            assert!(order == [0, 1, 3, 4] && !field.is_see_through(2) && judge(&field).flag(2) == Flag::None);
        }
    }
}

/// What the judge does with it has its tests in `sim/stewards`.
#[test]
fn a_reference_has_to_fit_and_reaches_the_judge() {
    let with = |change: &dyn Fn(&mut Reference)| {
        let race = race(2, 1);
        let mut reference = Reference { times: vec![vec![0.5; race.pieces()]], kinds: vec![0, 0] };
        change(&mut reference);
        race.with_reference(reference)
    };
    let strict = race(2, 1).with_penalties();
    let reference = Reference { times: vec![vec![0.5; strict.pieces()]], kinds: vec![0, 0] };
    assert!(strict.with_reference(reference).unwrap().level() == Level::Penalties);
    let race = with(&|_| {}).unwrap();
    assert!(race.level() == Level::Warnings && race.begin().hash() != self::race(2, 1).with_rules().begin().hash());
    assert!(matches!(with(&|reference| reference.times[0][3] = 0.0), Err(Refusal::Reference)));
    assert!(matches!(with(&|reference| reference.kinds.truncate(1)), Err(Refusal::Reference)));
}

/// The points get to see who hit whom.
#[test]
fn the_points_see_the_race() {
    let race = race(3, 1);
    let mut field = standing(&race);
    let mut counted = Counted::new(&race);
    let look = |counted: &mut Counted, field: &Field| {
        counted.see(field.runners(), field.together().touches(), field.time(), |_| true);
        counted.prepare(field.runners());
    };
    look(&mut counted, &field);
    let at = field.runners()[0].progress().metres() - 20.0;
    put(&race, &mut field, 1, at, 25.0);
    let mut hardest = 0.0_f64;
    for _ in 0..1_500 {
        race.step(&mut field, &[]);
        hardest = field.together().touches().iter().fold(hardest, |most, touch| most.max(touch.speed));
        look(&mut counted, &field);
    }
    let points = counted.points();
    assert!(hardest > stewards::HARD_CONTACT && [0, 1, 2].map(|car| points.of(car)) == [4, 4, 0], "{hardest}");
    assert!(matches!(points.last(1).unwrap().what, What::Contact { other: 0, speed } if speed == hardest));
}

#[test]
fn how_a_car_goes_and_what_is_below_it() {
    let race = race(1, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, 60.0, 0.0);
    let ride = |field: &mut Field, turned: f64, speed: f64| {
        let centre = race.track().centre(60.0);
        let way = centre.forward * elementary::cos(turned) + centre.left * elementary::sin(turned);
        field.states[0].chassis.velocity = way * speed;
        let runner = &mut field.runners[0];
        runner.snapshot = runner.observer.begin(&race.cars[0], race.track(), &field.states[0]);
        ride_of(&runner.snapshot, true)
    };
    let degree = std::f64::consts::PI / 180.0;
    for (turned, speed, is_lost) in [(59.0, 20.0, false), (61.0, 20.0, true), (-61.0, 5.1, true), (-61.0, 4.9, false), (180.0, 9.0, true)] {
        assert!(ride(&mut field, turned * degree, speed).is_lost == is_lost, "{turned} {speed}");
    }
    assert!(ride(&mut field, 0.0, 0.0).ground == Ground::Road);
    let centre = race.track().centre(60.0);
    field.states[0].chassis.position = field.states[0].chassis.position + centre.left * (centre.width_left + 4.0);
    assert!(ride(&mut field, 0.0, 0.0).ground == Ground::Beside);
    field.states[0].chassis.position.z += 3.0;
    assert!(ride(&mut field, 0.0, 0.0).ground == Ground::Air);
}

/// Each of three cars is off the road for long: one races, one isn't steered, and one has finished.
#[test]
fn points_are_for_those_who_race() {
    let race = race(3, 1);
    let mut field = standing(&race);
    let mut counted = Counted::new(&race);
    let see = |counted: &mut Counted, field: &Field, time: u64| {
        counted.prepare(field.runners());
        counted.see(field.runners(), &[], time, |place| place != 1);
    };
    field.runners[2].fate = Fate::Finished(Finish { ticks: 1, past: 0.0, laps: 2 });
    for runner in &mut field.runners {
        runner.snapshot.wheels.iter_mut().for_each(|wheel| wheel.surface = SurfaceKind::Grass);
    }
    (0..400).for_each(|time| see(&mut counted, &field, time));
    assert!([0, 1, 2].map(|car| counted.points().of(car)) == [1, 0, 0]);
    // Put back, it is off anew only after a while.
    let mut counted = Counted::new(&race);
    (0..290).for_each(|time| see(&mut counted, &field, time));
    field.runners[0].snapshot.epoch += 1;
    (290..500).for_each(|time| see(&mut counted, &field, time));
    assert!(counted.points().of(0) == 0);
    // A wall, whoever else is near.
    field.runners[0].snapshot.wall_speed = 2.5;
    see(&mut counted, &field, 500);
    assert!(counted.points().last(0).unwrap().what == What::Wall { speed: 2.5 });
}
