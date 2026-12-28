//! Too many incident points. What gives them has its tests in `sim/stewards` and in `rules`.

use sim::Presence;

use super::rules::hold;
use super::*;

/// From the next tick on.
fn flag(field: &mut Field, place: usize) {
    let epoch = field.runners()[place].snapshot().epoch;
    field.counted.as_mut().unwrap().fill(place, epoch);
}

fn is_flagged(field: &Field, place: usize) -> bool {
    matches!(field.runners()[place].fate(), Fate::Disqualified { .. })
}

/// The leader gets it 10 m before the line, and crosses that. Another car wins, and theirs is the flag.
#[test]
fn it_comes_before_the_finish() {
    let race = race(3, 1).with_penalties();
    let mut field = started(&race);
    let goal = goal(&race);
    for (place, at) in [(0, goal - 10.0), (1, goal - 200.0), (2, goal - 300.0)] {
        put(&race, &mut field, place, at, 40.0);
    }
    flag(&mut field, 0);
    hold(&race, &mut field, 1_000, &[(0, 40.0), (1, 40.0), (2, 40.0)]);
    assert!(is_flagged(&field, 0) && !field.is_flag_out && field.order() == [1, 2, 0]);
    assert!(field.is_see_through(0) && field.has_reason(0) && field.presences[0] == Presence::Apart);
    hold(&race, &mut field, 7_000, &[(1, 40.0), (2, 40.0)]);
    assert!(has_finished(&field, 1) && has_finished(&field, 2) && is_flagged(&field, 0) && field.order() == [1, 2, 0]);
    // Then it is taken off the road, and the race is over for the one whom it waited for.
    assert!(field.runners()[0].is_on_road() && field.phase() == Phase::Racing);
    run(&race, &mut field, 2_001);
    assert!(!field.runners()[0].is_on_road() && field.phase() == Phase::Over);
    run(&race, &mut field, 3_001);
    assert!(field.phase() == Phase::Ended && is_flagged(&field, 0));
}

/// The race ends without anybody at home.
#[test]
fn everybody_can_get_it() {
    let race = race(3, 1).with_penalties();
    let mut field = started(&race);
    (0..3).for_each(|place| flag(&mut field, place));
    run(&race, &mut field, 1);
    assert!((0..3).all(|place| is_flagged(&field, place)));
    run(&race, &mut field, BLACK_FLAG);
    assert!(field.phase() == Phase::Over);
    run(&race, &mut field, 3_001);
    assert!(field.phase() == Phase::Ended && field.runners().iter().all(|runner| !runner.is_on_road()));
}

/// Neither by being put back, nor by leaving, nor by a fault. Whoever is out by those is ahead of it.
#[test]
fn nothing_takes_it_back() {
    let race = race(4, 1).with_penalties();
    for way in 0..3 {
        let mut field = started(&race);
        put(&race, &mut field, 1, 300.0, 0.0);
        flag(&mut field, 1);
        run(&race, &mut field, 1);
        race.step(&mut field, &wishes(4, &[(2, Wish::Leave)]));
        match way {
            0 => race.step(&mut field, &wishes(4, &[(1, Wish::PutBack)])),
            1 => race.step(&mut field, &wishes(4, &[(1, Wish::Leave)])),
            _ => {
                spoil(&mut field.states[1]);
                race.step(&mut field, &[]);
            }
        }
        assert!(is_flagged(&field, 1) && field.runners()[1].is_on_road() == (way == 0));
        run(&race, &mut field, 500);
        assert!(is_flagged(&field, 1) && field.order()[2..] == [2, 1], "{way} {:?}", field.order());
    }
}

/// Points count with warnings too, and a car that has finished keeps its place.
#[test]
fn only_penalties_have_it_and_only_for_those_who_race() {
    let warned = race(2, 1).with_rules();
    let mut field = started(&warned);
    flag(&mut field, 0);
    run(&warned, &mut field, 10);
    assert!(field.points().unwrap().is_at_limit(0) && field.runners()[0].fate() == Fate::Racing);
    let race = race(2, 2).with_penalties();
    let mut field = started(&race);
    put(&race, &mut field, 0, goal(&race) - 1.0, 40.0);
    hold(&race, &mut field, 100, &[(0, 40.0)]);
    assert!(has_finished(&field, 0));
    flag(&mut field, 0);
    run(&race, &mut field, 10);
    assert!(has_finished(&field, 0) && field.order()[0] == 0);
}

/// Just after a cut that would cost seconds at the line: the race is over for that car, so it gets none.
#[test]
fn it_leaves_no_seconds_for_a_time_off() {
    let race = race(2, 2).with_penalties();
    let mut field = started(&race);
    super::rules::carry(&race, &mut field, goal(&race) - 290.0, race.gates.length - 25.0, &[0]);
    flag(&mut field, 0);
    hold(&race, &mut field, 100, &[(0, 60.0)]);
    // Or this would test nothing.
    assert!(field.stewards().unwrap().rulings().iter().any(|ruling| ruling.car == 0));
    assert!(is_flagged(&field, 0) && field.runners()[0].penalty() == 0);
}
