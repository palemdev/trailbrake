//! Who is ahead, and who has finished.

use super::*;

fn finish(field: &Field, place: usize) -> Finish {
    match field.runners()[place].fate() {
        Fate::Finished(finish) => finish,
        fate => panic!("{fate:?}"),
    }
}

#[test]
fn the_order_goes_by_progress() {
    let race = race(4, 4);
    let mut field = started(&race);
    // Just over the line is ahead of just before it.
    for (place, at) in [(0, -3.0), (1, 3.0), (2, 900.0), (3, 1000.0)] {
        put(&race, &mut field, place, at, 0.0);
    }
    race.step(&mut field, &[]);
    assert!(field.order() == [3, 2, 1, 0]);
    // Who is out is last, even in front, and who waits keeps the place.
    race.step(&mut field, &wishes(4, &[(3, Wish::Leave)]));
    field.runners[2].fate = Fate::Waiting { since: field.tick };
    field.runners[2].is_on_road = false;
    race.step(&mut field, &[]);
    assert!(field.order() == [2, 1, 0, 3]);
    race.step(&mut field, &wishes(4, &[(0, Wish::Leave)]));
    assert!(field.order() == [2, 1, 3, 0]);
}

/// The winner ends the race for the others, who finish when they next cross the line, whatever lap they are in.
#[test]
fn all_finish_at_the_line_after_the_winner() {
    let race = race(4, 4);
    let mut field = started(&race);
    let length = goal(&race) / 2.0;
    // The second is in the same lap as the first. The third is a lap behind, but nearer to the line than the second.
    put(&race, &mut field, 0, 2.0 * length - 10.0, 30.0);
    put(&race, &mut field, 1, 2.0 * length - 60.0, 30.0);
    put(&race, &mut field, 2, length - 30.0, 30.0);
    put(&race, &mut field, 3, 400.0, 0.0);
    while !has_finished(&field, 0) {
        assert!(!(1..4).any(|place| has_finished(&field, place)));
        race.step(&mut field, &[]);
    }
    while !has_finished(&field, 2) {
        race.step(&mut field, &[]);
    }
    // It still has a lap less, so who is yet to come is ahead of it.
    assert!(!has_finished(&field, 1) && finish(&field, 2).laps == 1);
    assert!(field.order() == [0, 1, 2, 3]);
    while !has_finished(&field, 1) {
        race.step(&mut field, &[]);
    }
    assert!(finish(&field, 1).laps == 2 && finish(&field, 1).ticks > finish(&field, 2).ticks);
    // The fourth will have as many laps as the third, but later.
    assert!(field.order() == [0, 1, 2, 3]);
}

/// A lap that doesn't count ends no race. After the winner, its line is the end all the same.
#[test]
fn a_lap_without_a_sector_doesnt_win() {
    let race = race(2, 2);
    let mut field = started(&race);
    let length = goal(&race) / 2.0;
    put(&race, &mut field, 0, length + 200.0, 30.0);
    // Across to the other side, past a sector's start and up to the line.
    let mut progress = field.runners[0].progress;
    progress.go_to(600.0, &race.gates);
    progress.go_to(900.0, &race.gates);
    put(&race, &mut field, 0, 2.0 * length - 5.0, 30.0);
    field.runners[0].progress = progress;
    run(&race, &mut field, 500);
    let runner = &field.runners()[0];
    assert!(runner.fate() == Fate::Racing && runner.progress().laps() == 1);
    assert!((runner.progress().metres() - (length + 320.0)).abs() < 1e-6);
    // Once more, just behind the winner.
    put(&race, &mut field, 0, 2.0 * length - 20.0, 30.0);
    field.runners[0].progress = progress;
    put(&race, &mut field, 1, 2.0 * length - 5.0, 30.0);
    run(&race, &mut field, 1_000);
    assert!(finish(&field, 1).laps == 2 && finish(&field, 0).laps == 1 && field.order() == [1, 0]);
}

/// Two in the same tick: whoever is further past the line, and then the lower number.
#[test]
fn a_dead_heat_has_an_order() {
    let race = race(3, 3);
    let mut field = started(&race);
    // They would hit each other, so the place is only in the progress.
    let base = goal(&race);
    for (place, at) in [(0, base - 0.02), (1, base - 0.01), (2, base - 0.01)] {
        put(&race, &mut field, place, at, 30.0);
        field.presences[place] = sim::Presence::Apart;
        field.runners[place].fate = Fate::Racing;
    }
    let ends = [(0, 0.01), (1, 0.02), (2, 0.02)];
    for (place, past) in ends {
        field.runners[place].fate = Fate::Finished(Finish { ticks: 77, past, laps: 2 });
    }
    field.sort();
    assert!(field.order() == [1, 2, 0]);
    field.runners[0].fate = Fate::Finished(Finish { ticks: 76, past: 0.0, laps: 2 });
    field.sort();
    assert!(field.order() == [0, 1, 2]);
}

/// Beside each other over the line in one tick, both have finished, also the one that is a lap behind.
#[test]
fn two_finish_in_one_tick() {
    let race = race(2, 2);
    let mut field = started(&race);
    let length = goal(&race) / 2.0;
    put(&race, &mut field, 0, length - 0.010, 30.0);
    put(&race, &mut field, 1, 2.0 * length - 0.015, 30.0);
    // Beside each other.
    let left = race.track().centre(0.0).left;
    field.states[0].chassis.position += left * 1.5;
    field.states[1].chassis.position += left * -1.5;
    race.step(&mut field, &[]);
    assert!(finish(&field, 0).ticks == finish(&field, 1).ticks && field.order() == [1, 0]);
    assert!(finish(&field, 0).laps == 1 && finish(&field, 1).laps == 2 && field.phase() == Phase::Over);
}
