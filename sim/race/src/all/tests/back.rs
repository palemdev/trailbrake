//! Where a car comes back.

use super::*;

/// One car waits, and the others stand or drive there. It gives how many ticks later it was back, and where.
fn back(others: &[(f64, f64)], from: f64) -> (u64, f64) {
    let race = race(1 + others.len(), 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, from, 0.0);
    for (i, &(at, speed)) in others.iter().enumerate() {
        put(&race, &mut field, i + 1, at, speed);
    }
    race.step(&mut field, &wishes(1 + others.len(), &[(0, Wish::PutBack)]));
    let mut waited = 0;
    while !field.runners()[0].is_on_road() {
        // They stay as they are, so that the test knows where.
        for (i, &(at, speed)) in others.iter().enumerate() {
            put(&race, &mut field, i + 1, at, speed);
        }
        race.step(&mut field, &[]);
        waited += 1;
        assert!(waited < 20_000);
    }
    assert!(field.runners()[0].fate() == Fate::Racing);
    (waited, field.runners()[0].progress().metres())
}

#[track_caller]
fn assert_back(others: &[(f64, f64)], from: f64, ticks: u64, metres: f64) {
    let (waited, at) = back(others, from);
    assert!(waited == ticks && (at - metres).abs() < 0.1, "after {waited} at {at}");
}

#[test]
fn it_looks_back_for_a_free_place() {
    assert_back(&[], 500.0, 0, 500.0);
    // Somebody stands there, or a little before or after it.
    assert_back(&[(500.0, 0.0)], 500.0, 0, 490.0);
    assert_back(&[(507.0, 0.0)], 500.0, 0, 495.0);
    assert_back(&[(494.0, 0.0)], 500.0, 0, 485.0);
    assert_back(&[(509.0, 0.0)], 500.0, 0, 500.0);
    // At 20 m/s one comes 80 m in 4 s, and with the 8 m that is less than 90.
    assert_back(&[(410.0, 20.0)], 500.0, 0, 500.0);
    // From 80 m it would be too near. Right behind it is free.
    assert_back(&[(420.0, 20.0)], 500.0, 0, 410.0);
    // Somebody comes the wrong way.
    assert_back(&[(560.0, -20.0)], 500.0, 0, 470.0);
    assert_back(&[(560.0, 20.0)], 500.0, 0, 500.0);
    // Also over the line.
    assert_back(&[(3.0, 0.0)], 1.0, 0, -9.0);
}

/// If they come from everywhere, it waits for 5 s and then takes what has 8 m.
#[test]
fn it_waits_no_longer_than_it_has_to() {
    let others: Vec<(f64, f64)> = (0..9).map(|i| (195.0 + 40.0 * i as f64, 40.0)).collect();
    let (waited, at) = back(&others, 500.0);
    assert!(waited == 5_000 && at <= 500.0 && at > 480.0, "{waited} {at}");
}

/// 15 cars can't block all places.
#[test]
fn there_is_always_a_place() {
    let others: Vec<(f64, f64)> = (0..15).map(|i| (497.5 - 20.0 * i as f64, 0.0)).collect();
    let (waited, at) = back(&others, 500.0);
    assert!(waited <= 5_000 && at < 500.0, "{waited} {at}");
}

/// Who left the road comes back to where it did, and not to where it ended up.
#[test]
fn nobody_gains_by_it() {
    let race = race(1, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, 500.0, 0.0);
    // 30 m further on, but on the grass.
    let centre = race.track().centre(530.0);
    let side = centre.position + centre.left * 14.0;
    field.states[0] = sim::standing(race.car(0).unwrap(), race.track(), side, centre.forward);
    run(&race, &mut field, 100);
    assert!((field.runners()[0].progress().metres() - 530.0).abs() < 1.0);
    race.step(&mut field, &wishes(1, &[(0, Wish::PutBack)]));
    assert!((field.runners()[0].progress().metres() - 500.0).abs() < 0.1);
}

/// Who has driven back on the road comes back to where that was.
#[test]
fn the_last_place_counts_and_not_the_best() {
    let race = race(1, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, 500.0, 0.0);
    let better = field.runners()[0].good;
    put(&race, &mut field, 0, 450.0, 0.0);
    field.runners[0].good = better;
    run(&race, &mut field, 1);
    race.step(&mut field, &wishes(1, &[(0, Wish::PutBack)]));
    assert!((field.runners()[0].progress().metres() - 450.0).abs() < 0.1);
}

/// Cars that are out or wait take no place.
#[test]
fn a_car_off_the_road_blocks_nobody() {
    let race = race(2, 2);
    let mut field = started(&race);
    put(&race, &mut field, 0, 500.0, 0.0);
    put(&race, &mut field, 1, 500.0, 0.0);
    race.step(&mut field, &wishes(2, &[(0, Wish::PutBack), (1, Wish::Leave)]));
    assert!((field.runners()[0].progress().metres() - 500.0).abs() < 0.1);
}

/// Who has missed a sector comes back before its start, and can drive through it.
#[test]
fn it_comes_back_before_the_sector_that_it_missed() {
    let race = race(1, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, 200.0, 0.0);
    let progress = field.runners()[0].progress;
    put(&race, &mut field, 0, 600.0, 0.0);
    field.runners[0].progress = progress;
    run(&race, &mut field, 10);
    assert!(field.runners()[0].progress().metres() == 320.0);
    race.step(&mut field, &wishes(1, &[(0, Wish::PutBack)]));
    assert!((field.runners()[0].progress().metres() - 319.0).abs() < 0.1);
    let full = Order { input: FULL_THROTTLE, ..Order::NONE };
    for _ in 0..3_000 {
        race.step(&mut field, &[full]);
    }
    assert!(field.runners()[0].progress().metres() > 325.0);
}

/// The lower number goes first, one in a tick, and the next one sees it there.
#[test]
fn two_come_back_one_after_the_other() {
    let race = race(3, 3);
    let mut field = started(&race);
    for place in 0..3 {
        put(&race, &mut field, place, 500.0 + 20.0 * place as f64, 0.0);
    }
    for place in 0..3 {
        field.runners[place].good = 500.0;
    }
    spoil(&mut field.states[2]);
    race.step(&mut field, &wishes(3, &[(0, Wish::PutBack), (1, Wish::PutBack)]));
    assert!(field.runners()[0].is_on_road() && is_waiting(&field, 1) && is_waiting(&field, 2));
    race.step(&mut field, &[]);
    assert!(field.runners()[1].is_on_road() && is_waiting(&field, 2));
    race.step(&mut field, &[]);
    let metres: Vec<i32> = field.runners().iter().map(|runner| runner.progress().metres().round() as i32).collect();
    assert!(metres == [500, 490, 480], "{metres:?}");
}

/// Off the road, nobody touches a car and it tows nobody.
#[test]
fn nobody_meets_a_car_that_waits() {
    let race = race(2, 2);
    let mut field = started(&race);
    put(&race, &mut field, 0, 500.0, 0.0);
    put(&race, &mut field, 1, 480.0, 40.0);
    field.runners[0].fate = Fate::Waiting { since: field.tick };
    field.runners[0].is_on_road = false;
    let state = field.states()[0];
    // At the lights nobody comes back, so it waits all the time.
    field.enter(Phase::Lights);
    for _ in 0..1_000 {
        race.step(&mut field, &[]);
        assert!(field.together().touches().is_empty() && field.together().airs() == [1.0; 2]);
        assert!(field.states()[0] == state);
    }
    assert!(field.runners()[1].progress().metres() > 510.0);
}

/// Being put back shifts no gear, though the driver's count has gone on.
#[test]
fn old_shifts_are_forgotten() {
    let race = race(1, 1);
    let mut field = started(&race);
    let input = ControlInput { shift_up: 1, shift_down: 0, ..ControlInput::NONE };
    race.step(&mut field, &[Order { input, wish: Wish::PutBack }]);
    for _ in 0..500 {
        race.step(&mut field, &[Order { input, wish: Wish::None }]);
        assert!(field.states()[0].powertrain.gear == 1 && field.states()[0].powertrain.next_gear == 1);
    }
}

/// It keeps what it has done, and others drive through where it was.
#[test]
fn who_is_away_comes_back_when_they_want() {
    let race = race(2, 2);
    let mut field = race.begin();
    let away = wishes(2, &[(1, Wish::Away)]);
    // On the grid it stays where it is.
    for _ in 0..race.lights() {
        assert!(field.runners()[1].is_on_road());
        race.step(&mut field, &away);
    }
    assert!(field.phase() == Phase::Racing && field.time() == 0);
    race.step(&mut field, &away);
    assert!(is_waiting(&field, 1) && !field.runners()[1].is_on_road());
    let metres = field.runners()[1].progress().metres();
    for _ in 0..20_000 {
        race.step(&mut field, &away);
    }
    assert!(is_waiting(&field, 1) && field.runners()[1].progress().metres() == metres);
    race.step(&mut field, &[]);
    assert!(field.runners()[1].fate() == Fate::Racing && field.runners()[1].is_on_road());
}
