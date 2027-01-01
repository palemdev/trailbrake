use super::*;
use race::Finish;
use session::{Jump, Lapped, Standing};
use tb_types::Aids;

fn weekend(opponents: usize) -> Weekend {
    let names = (0..=opponents).map(|number| if number == PLAYER { String::from("You") } else { format!("Opponent {number}") });
    Weekend::new(names.collect(), NewTyres::Warm, 7)
}

fn lap(ticks: u64, is_valid: bool) -> Note {
    let splits = timing::Splits::of(&[ticks]);
    Note::Lap(Lapped { end: ticks, ticks, splits, is_valid, aids: Aids::NONE, is_automatic: false })
}

fn times(laps: [(u64, bool); LAPS]) -> Driven {
    Driven { laps: laps.map(|(ticks, is_valid)| (ticks > 0).then_some(LapTime { ticks, is_valid })) }
}

/// In qualifying, with the car at the start.
fn qualifying(opponents: usize) -> Weekend {
    let mut weekend = weekend(opponents);
    weekend.begin_qualifying();
    weekend.hear(&[Note::Jump(Jump::Start)]);
    weekend
}

const START: Note = Note::Begun;

#[test]
fn a_lap_is_used_up_once_it_has_begun() {
    // On the way to the line, going back costs nothing.
    let mut one = qualifying(1);
    one.hear(&[Note::Jump(Jump::Reset), Note::Jump(Jump::Recovery)]);
    assert!(one.laps_left() == 2 && !one.is_on_a_lap());
    for why in [Jump::Reset, Jump::Recovery, Jump::Fault] {
        let mut one = qualifying(1);
        one.hear(&[START]);
        assert!(one.laps_left() == 1 && one.is_on_a_lap());
        one.hear(&[Note::Jump(why)]);
        assert!(one.laps_left() == 1 && !one.is_on_a_lap());
        one.hear(&[START, lap(90_000, true), START]);
        assert!(one.laps_left() == 0 && !one.is_on_a_lap() && one.own.best == Some(90_000));
        // What comes after them counts for nothing.
        one.hear(&[lap(80_000, true)]);
        assert!(one.own.best == Some(90_000));
    }
}

#[test]
fn the_best_valid_lap_counts() {
    let mut one = qualifying(1);
    one.hear(&[START, lap(80_000, false), START, lap(90_000, true), START]);
    assert!(one.own.best == Some(90_000));
    let mut one = qualifying(1);
    one.hear(&[START, lap(90_000, true), START, lap(91_000, true), START]);
    assert!(one.own.best == Some(90_000));
    // The first one gets no time, and the second begins all the same.
    let mut one = qualifying(1);
    one.hear(&[START, START, lap(90_000, true)]);
    assert!(one.own.best == Some(90_000) && one.laps_left() == 0);
}

/// The notes of the drive before may still come.
#[test]
fn laps_of_another_drive_dont_count() {
    let mut one = weekend(1);
    one.hear(&[START]);
    one.begin_qualifying();
    one.hear(&[START, lap(90_000, true)]);
    assert!(one.laps_left() == 2 && one.own.best.is_none());
    one.hear(&[Note::Jump(Jump::Start), START]);
    assert!(one.laps_left() == 1);
}

#[test]
fn it_ends_some_seconds_after_the_second_lap() {
    let mut one = qualifying(1);
    one.hear(&[START, lap(90_000, true), START]);
    one.pass(500.0);
    assert!(!one.has_qualified());
    one.hear(&[lap(90_000, true), START]);
    one.pass(2.9);
    assert!(!one.has_qualified());
    one.pass(0.2);
    assert!(one.has_qualified());
    one.end_qualifying();
    assert!(!one.has_qualified() && one.table().is_none());
}

/// Number 1 has no valid lap, number 2 is as quick as the player, and 3 and 4 are quicker, both the same.
#[test]
fn the_grid_is_the_order_of_the_times() {
    let mut one = qualifying(5);
    one.hear(&[START, lap(90_000, true), START]);
    assert!(one.grid().is_none() && one.why_no_race().is_some());
    let quick = times([(89_000, true), (95_000, true)]);
    one.take_driven(Some(vec![times([(80_000, false), (0, true)]), times([(90_000, true), (0, true)]), quick, quick, times([(0, true); 2])]));
    one.end_qualifying();
    assert!(one.grid().unwrap() == [3, 4, 0, 2, 1, 5] && one.why_no_race().is_none() && one.start() == Start::Place(3));
    let (_, rows) = one.last_part().unwrap();
    let rows: Vec<(&str, &str)> = rows.iter().map(|(name, time)| (name.as_str(), time.as_str())).collect();
    assert!(rows[0] == ("1  Opponent 3", "1:29.000") && rows[2] == ("3  You", "1:30.000, +1.000"), "{rows:?}");
    assert!(rows[4] == ("5  Opponent 1", "No time"), "{rows:?}");
}

#[test]
fn whoever_has_no_lap_starts_last() {
    let mut one = weekend(3);
    one.take_driven(None);
    assert!(one.grid().unwrap() == [1, 2, 3, 0] && one.start() == Start::Last);
}

/// The first lap of the opponent ends 88 s after the player's began, and the second 87 s later.
#[test]
fn the_opponents_times_come_one_by_one() {
    let mut one = qualifying(1);
    one.take_driven(Some(vec![times([(88_000, true), (87_000, true)])]));
    let row = |one: &Weekend| {
        let rows = one.table().unwrap().rows;
        rows.into_iter().find(|row| !row.is_own).unwrap().value
    };
    one.pass(1000.0);
    assert!(row(&one) == "-" && one.table().unwrap().note == "2 laps");
    one.hear(&[START]);
    one.pass(87.9);
    assert!(row(&one) == "-" && one.table().unwrap().note == "Lap 1 of 2");
    one.pass(0.2);
    assert!(row(&one) == "1:28.000");
    one.pass(86.8);
    assert!(row(&one) == "1:28.000");
    one.pass(0.2);
    assert!(row(&one) == "1:27.000");
}

#[test]
fn each_part_is_open_at_its_time() {
    let race_in = |phase: Phase, fate: Fate| RaceNow::new(phase, 1, 3, PLAYER, &[Standing { number: PLAYER, fate, metres: 0.0, penalty: 0, points: 0 }]);
    let race = |fate: Fate| race_in(Phase::Racing, fate);
    let mut one = weekend(2);
    assert!(one.next() == Part::Practice && one.why_no_practice().is_none() && one.why_no_qualifying().is_none() && one.why_no_race().is_some());
    one.take_driven(None);
    one.begin_practice();
    one.end_practice();
    assert!(one.next() == Part::Qualifying && one.why_no_practice().is_none());
    one.begin_qualifying();
    one.end_qualifying();
    assert!(one.next() == Part::Race && one.why_no_practice().is_some() && one.why_no_qualifying().is_some() && one.why_no_race().is_none());
    // A race that is left has no result, and one that is over has.
    one.begin_race();
    assert!(one.would_be_missed(Some(&race(Fate::Racing))));
    one.end_race(Some(&race(Fate::Racing)), vec![]);
    assert!(one.would_be_missed(None) && one.last_part().unwrap().0 == "Qualifying");
    one.begin_race();
    // Whoever is too slow is still on the way as it ends.
    assert!(!one.would_be_missed(Some(&race_in(Phase::Ended, Fate::Racing))));
    let finished = race(Fate::Finished(Finish { ticks: 300_000, past: 0.0, laps: 3 }));
    assert!(!one.would_be_missed(Some(&finished)));
    one.end_race(Some(&finished), vec![]);
    assert!(!one.would_be_missed(None) && one.last_part().unwrap().0 == "The last race");
    assert!(one.start() == Start::AsBefore && one.why_no_qualifying().is_some());
}

/// It has as many laps as somebody likes, over several drives, and none of them count for the grid.
#[test]
fn practice_has_a_table_of_its_own() {
    let mut one = weekend(1);
    one.begin_practice();
    one.hear(&[Note::Jump(Jump::Start), START, lap(95_000, true), START, lap(92_000, true), START, lap(80_000, false), START]);
    assert!(one.table().unwrap().note == "Lap 4" && !one.is_on_a_lap());
    one.end_practice();
    let rows = |one: &Weekend| one.last_part().unwrap().1.into_iter().map(|(_, time)| time).collect::<Vec<String>>();
    assert!(rows(&one) == ["1:32.000", "Still driving"]);
    // What the page's car does behind it is none, and nor is a lap that was left.
    one.hear(&[lap(70_000, true)]);
    one.begin_practice();
    one.hear(&[lap(70_000, true), Note::Jump(Jump::Start), START, lap(93_000, true)]);
    one.end_practice();
    one.take_driven(Some(vec![times([(99_000, true); 2])]));
    one.take_practised(Some(vec![times([(90_000, true); 2])]));
    assert!(one.last_part().unwrap().0 == "Practice" && rows(&one) == ["1:30.000", "1:32.000, +2.000"]);
    assert!(one.start() == Start::Last && one.grid().unwrap() == [1, 0]);
    // They stay in the table for whoever comes back, also before a lap has begun.
    one.begin_practice();
    let table: Vec<String> = one.table().unwrap().rows.into_iter().map(|row| row.value).collect();
    assert!(table == ["1:30.000", "1:32.000"]);
}

/// Their laps of qualifying come first, and those of practice only if somebody sees them.
#[test]
fn the_opponents_practise_when_it_is_seen() {
    let mut one = weekend(1);
    one.take_driven(None);
    assert!(!one.wants_practised());
    let mut one = weekend(1);
    one.begin_practice();
    assert!(!one.wants_practised());
    one.take_driven(None);
    assert!(one.wants_practised());
    one.end_practice();
    assert!(one.wants_practised());
    one.begin_qualifying();
    assert!(!one.wants_practised() && !one.is_practice_open());
    one.end_qualifying();
    assert!(!one.wants_practised());
}

/// Each race is another one.
#[test]
fn the_seed_decides_all() {
    let (mut one, mut other) = (weekend(3), weekend(3));
    assert!(one.qualifying_seed() == other.qualifying_seed());
    let first = one.race_seed();
    assert!(one.practice_seed() == other.practice_seed() && one.practice_seed() != one.qualifying_seed());
    assert!(first == other.race_seed() && first != one.race_seed() && first != one.qualifying_seed());
}

#[test]
fn only_an_opponents_valid_laps_count() {
    assert!(times([(90_000, false), (91_000, true)]).best() == Some(91_000));
    assert!(times([(90_000, false), (0, true)]).best().is_none());
}
