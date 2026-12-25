//! When each phase ends, and what the wishes do in it.

use super::*;

#[test]
fn the_lights_hold_all_cars_for_3_to_5_seconds() {
    let mut lasted = Vec::new();
    for seed in 0..12 {
        let entries = [entry(true), entry(false)];
        let race = Race::new(oval(), &entries, 2, &[0, 1], seed).unwrap();
        let mut field = race.begin();
        assert!(field.phase() == Phase::Ready && field.tick() == 0);
        let places: Vec<_> = field.states().iter().map(|state| state.chassis.position).collect();
        // Everybody floors it and shifts up all the time.
        let mut order = Order { input: FULL_THROTTLE, wish: Wish::None };
        while field.phase() != Phase::Racing {
            order.input.shift_up = order.input.shift_up.wrapping_add((field.tick() % 7 == 0) as u32);
            race.step(&mut field, &[order; 2]);
            assert!(field.time() == 0);
            assert!(field.phase() == Phase::Racing || fates(&field) == [Fate::Held; 2]);
        }
        // The engines idle, as if nobody had touched the throttle.
        assert!(field.states()[0].powertrain.engine_speed == started(&race).states()[0].powertrain.engine_speed);
        assert!(fates(&field) == [Fate::Racing; 2]);
        assert!((3_000..=5_000).contains(&field.tick()));
        lasted.push(field.tick());
        for (state, place) in field.states().iter().zip(&places) {
            assert!((state.chassis.position - *place).length() < 0.05 && state.powertrain.gear == 1);
            assert!(state.powertrain.next_gear == 1);
        }
        // What was pressed at the lights moves no gear later, and the car starts.
        for _ in 0..1000 {
            race.step(&mut field, &[order; 2]);
            assert!(field.states()[0].powertrain.next_gear == 1);
        }
        assert!(field.time() == 1000 && field.states()[0].chassis.velocity.length() > 3.0);
    }
    lasted.sort();
    assert!(lasted[0] != lasted[11]);
}

/// A race against the computer: over once the person has finished, results 3 s later, and the rest goes on for 60 s.
#[test]
fn it_is_over_when_the_person_is_home() {
    let race = race(3, 1);
    let mut field = started(&race);
    put(&race, &mut field, 1, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 200);
    // An opponent has won, and the race goes on.
    assert!(has_finished(&field, 1) && field.phase() == Phase::Racing);
    put(&race, &mut field, 0, goal(&race) - 1.0, 30.0);
    while field.phase() == Phase::Racing {
        race.step(&mut field, &[]);
    }
    assert!(has_finished(&field, 0) && field.phase() == Phase::Over);
    let over = field.tick();
    for _ in 0..60_000 {
        assert!(field.phase() == Phase::Over && field.are_results_open() == (field.tick() - over >= 3_000));
        race.step(&mut field, &[]);
    }
    assert!(field.phase() == Phase::Ended && field.are_results_open());
    // The third one still races, and nothing moves any more.
    assert!(field.runners()[2].fate() == Fate::Racing);
    let hash = field.hash();
    race.step(&mut field, &wishes(3, &[(2, Wish::Leave)]));
    assert!(field.hash() == hash);
}

/// It ends as soon as all are finished or out, but not before the results have opened.
#[test]
fn it_ends_when_all_are_done() {
    let race = race(2, 1);
    let mut field = started(&race);
    race.step(&mut field, &wishes(2, &[(1, Wish::Leave)]));
    put(&race, &mut field, 0, goal(&race) - 1.0, 30.0);
    while field.phase() == Phase::Racing {
        race.step(&mut field, &[]);
    }
    run(&race, &mut field, 2_999);
    assert!(field.phase() == Phase::Over && !field.are_results_open());
    race.step(&mut field, &[]);
    assert!(field.phase() == Phase::Ended);
}

#[test]
fn it_is_over_when_the_person_is_out() {
    let race = race(2, 1);
    let mut field = started(&race);
    for _ in 0..3 {
        while field.runners()[0].fate() != Fate::Racing {
            race.step(&mut field, &[]);
        }
        spoil(&mut field.states[0]);
        race.step(&mut field, &[]);
    }
    assert!(field.runners()[0].fate() == Fate::Out && field.phase() == Phase::Over);
}

/// Among several people it waits for all of them, but no longer than 60 s after the first.
#[test]
fn people_wait_for_each_other_for_a_minute() {
    let race = race(3, 3);
    let mut field = started(&race);
    put(&race, &mut field, 1, goal(&race) - 1.0, 30.0);
    while !has_finished(&field, 1) {
        race.step(&mut field, &[]);
    }
    run(&race, &mut field, 59_999);
    assert!(field.phase() == Phase::Racing);
    race.step(&mut field, &[]);
    assert!(field.phase() == Phase::Over);

    let mut field = started(&race);
    for place in 0..3 {
        put(&race, &mut field, place, goal(&race) - 1.0 - 10.0 * place as f64, 30.0);
    }
    run(&race, &mut field, 1_500);
    assert!((0..3).all(|place| has_finished(&field, place)) && field.phase() == Phase::Over);
}

/// A race that waits for nobody waits for all.
#[test]
fn a_race_without_people_waits_for_all() {
    let race = race(2, 0);
    let mut field = started(&race);
    put(&race, &mut field, 0, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 1_000);
    assert!(has_finished(&field, 0) && field.phase() == Phase::Racing);
    put(&race, &mut field, 1, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 1_000);
    assert!(field.phase() == Phase::Over);
}

/// Once the last person has left there is no more race, in whatever phase.
#[test]
fn it_ends_when_the_people_have_left() {
    let race = race(3, 2);
    for lights in [true, false] {
        let mut field = if lights { race.begin() } else { started(&race) };
        race.step(&mut field, &wishes(3, &[(0, Wish::Leave)]));
        assert!(fates(&field)[0] == Fate::Out && !field.runners()[0].is_on_road());
        run(&race, &mut field, 10);
        assert!(field.phase() == if lights { Phase::Lights } else { Phase::Racing });
        race.step(&mut field, &wishes(3, &[(1, Wish::Leave)]));
        assert!(field.phase() == Phase::Ended);
    }
    // Who leaves after the finish keeps the place.
    let race = super::race(2, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 500);
    assert!(field.phase() == Phase::Over);
    race.step(&mut field, &wishes(2, &[(0, Wish::Leave)]));
    assert!(has_finished(&field, 0) && !field.runners()[0].is_on_road() && field.phase() == Phase::Ended);
}

/// At the lights, the wish to be put back does nothing, and after the finish neither.
#[test]
fn being_put_back_is_for_those_who_race() {
    let race = race(2, 1);
    let back = wishes(2, &[(0, Wish::PutBack)]);
    let (mut field, mut other) = (race.begin(), race.begin());
    for _ in 0..500 {
        race.step(&mut field, &back);
        race.step(&mut other, &[]);
    }
    assert!(field.phase() == Phase::Lights && field.hash() == other.hash());

    let mut field = started(&race);
    let epoch = field.runners()[0].snapshot().epoch;
    race.step(&mut field, &back);
    assert!(field.runners()[0].snapshot().epoch == epoch + 1 || is_waiting(&field, 0));

    let mut field = started(&race);
    put(&race, &mut field, 0, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 500);
    let epoch = field.runners()[0].snapshot().epoch;
    for _ in 0..100 {
        race.step(&mut field, &back);
    }
    assert!(has_finished(&field, 0) && field.runners()[0].is_on_road());
    assert!(field.runners()[0].snapshot().epoch == epoch);
}

/// The lights go out in the very tick in which somebody asks to be put back, faults or leaves.
#[test]
fn what_happens_as_the_lights_go_out() {
    let race = race(4, 1);
    let mut field = race.begin();
    let last = started(&race).tick() - 1;
    run(&race, &mut field, last);
    assert!(field.phase() == Phase::Lights);
    spoil(&mut field.states[1]);
    race.step(&mut field, &wishes(4, &[(0, Wish::PutBack), (2, Wish::Leave)]));
    assert!(field.phase() == Phase::Racing);
    assert!(is_waiting(&field, 1) && fates(&field)[2] == Fate::Out);
    assert!(fates(&field)[0] == Fate::Racing && fates(&field)[3] == Fate::Racing);
    // The one with the fault comes back once the race runs.
    run(&race, &mut field, 5_001);
    assert!(fates(&field)[1] == Fate::Racing && field.runners()[1].is_on_road());
}
