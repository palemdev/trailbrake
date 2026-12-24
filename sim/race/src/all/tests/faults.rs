//! Cars whose physics went wrong.

use super::*;

/// The fault takes it off the road, and it comes back at rest and with a new epoch. The others don't notice.
#[test]
fn a_fault_puts_a_car_back() {
    let race = race(2, 1);
    let mut field = started(&race);
    put(&race, &mut field, 0, 400.0, 30.0);
    put(&race, &mut field, 1, 100.0, 0.0);
    let epoch = field.runners()[0].snapshot().epoch;
    field.states[0].treads[1].wear = 0.25;
    spoil(&mut field.states[0]);
    race.step(&mut field, &[]);
    let runner = &field.runners()[0];
    assert!(runner.fate() == Fate::Racing && runner.is_on_road() && runner.snapshot().epoch == epoch + 1);
    assert!((runner.progress().metres() - 400.0).abs() < 0.1);
    let state = &field.states()[0];
    assert!(state.fault.is_none() && state.chassis.velocity == ZERO && state.treads[1].wear == 0.25);
    assert!(state.tick == field.tick());
}

/// Tyres that went bad are new ones.
#[test]
fn bad_tyres_are_changed() {
    let race = race(1, 1);
    let mut field = started(&race);
    field.states[0].treads[1].wear = f64::NAN;
    race.step(&mut field, &[]);
    assert!(field.states()[0].treads == race.car(0).unwrap().new_tyres());
}

/// The third fault within 10 s puts it out, and a third one after that time doesn't.
#[test]
fn three_faults_are_too_many() {
    let race = race(1, 1);
    for (pause, is_out) in [(4_990, true), (5_010, false)] {
        let mut field = started(&race);
        for fault in 0..3 {
            assert!(field.runners()[0].fate() == Fate::Racing);
            spoil(&mut field.states[0]);
            race.step(&mut field, &[]);
            if fault < 2 {
                run(&race, &mut field, pause);
            }
        }
        assert!((field.runners()[0].fate() == Fate::Out) == is_out, "{:?}", field.runners()[0].fate());
        assert!(field.runners()[0].is_on_road() != is_out);
    }
}

/// After the finish, a fault only takes it off the road.
#[test]
fn a_finished_car_keeps_its_place() {
    let race = race(2, 1);
    let mut field = started(&race);
    put(&race, &mut field, 1, goal(&race) - 1.0, 30.0);
    run(&race, &mut field, 200);
    let fate = field.runners()[1].fate();
    spoil(&mut field.states[1]);
    run(&race, &mut field, 6_000);
    assert!(has_finished(&field, 1) && field.runners()[1].fate() == fate && !field.runners()[1].is_on_road());
    assert!(field.order() == [1, 0]);
}

/// Neither who faults in the tick at the line has finished, nor who asks to be put back in it.
#[test]
fn a_fault_at_the_line_is_no_finish() {
    let race = race(1, 1);
    for faults in [true, false] {
        let mut field = started(&race);
        put(&race, &mut field, 0, goal(&race) - 0.01, 30.0);
        let mut other = started(&race);
        put(&race, &mut other, 0, goal(&race) - 0.01, 30.0);
        race.step(&mut other, &[]);
        assert!(has_finished(&other, 0));
        if faults {
            spoil(&mut field.states[0]);
            race.step(&mut field, &[]);
        } else {
            race.step(&mut field, &wishes(1, &[(0, Wish::PutBack)]));
        }
        assert!(field.runners()[0].fate() == Fate::Racing && field.phase() == Phase::Racing);
        assert!(field.runners()[0].progress().laps() == 1);
    }
}
