//! Every row of the table, and each case below it.

use super::*;
use SurfaceKind::{Asphalt, Grass, Gravel, Kerb, RunOff};

#[test]
fn a_lap_is_timed_with_its_sectors() {
    let mut car = Script::on_a_lap();
    // From 1 m by 2 m a tick: at 299 m after 149 ticks, and at 301 m after 150.
    car.go_to(299.0);
    assert!(car.lap() == timed(149, 0, true));
    car.drive(&[301.0]);
    assert!(car.lap() == timed(150, 1, true));
    car.go_to(699.0);
    assert!(car.lap() == timed(349, 1, true));
    // A start is part of its sector.
    car.drive(&[700.0]);
    assert!(car.lap() == timed(350, 2, true));
    car.go_to(999.0);
    assert!(car.lap() == timed(499, 2, true) && car.times.last.is_none());
    car.drive(&[0.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(500, true), best: Some(500) });
}

#[test]
fn the_best_lap_is_the_quickest_valid_one() {
    let mut car = Script::on_a_lap();
    car.go_to(1.0);
    assert!(car.times.last == done(500, true) && car.times.best == Some(500));
    // Slower by 20 ticks.
    car.go_to(501.0);
    car.drive(&[501.0; 20]);
    car.go_to(1.0);
    assert!(car.times.last == done(520, true) && car.times.best == Some(500));
    // Quicker by 100, but invalid.
    car.go_to(401.0);
    for i in 1..=100 {
        car.drive(&[401.0 + 4.0 * i as f64]);
    }
    car.stand_on([wheel(Grass, 1.0); 4]);
    car.go_to(1.0);
    assert!(car.times.last == done(401, false) && car.times.best == Some(500) && car.lap() == timed(0, 0, true));
    // Quicker by 100 and valid.
    car.go_to(401.0);
    for i in 1..=100 {
        car.drive(&[401.0 + 4.0 * i as f64]);
    }
    car.go_to(1.0);
    assert!(car.times.last == done(400, true) && car.times.best == Some(400));
}

#[test]
fn a_fault_spoils_the_lap_and_stops_its_clock() {
    let mut car = Script::on_a_lap();
    car.go_to(101.0);
    car.now.fault = Some(Fault::NotFinite);
    car.drive(&[103.0, 500.0]);
    assert!(car.lap() == timed(50, 0, false));
    // The session begins a new epoch then, at the tick of the last good snapshot.
    car.now.fault = None;
    car.now.epoch += 1;
    car.now.tick -= 2;
    car.drive(&[101.0]);
    assert!(car.lap() == Lap::None);
    car.drive(&[103.0]);
    assert!(car.lap() == Lap::Out);
    // Nothing to spoil on the way to the line.
    car.now.fault = Some(Fault::OutOfRange);
    car.drive(&[105.0]);
    assert!(car.lap() == Lap::Out && car.times.last.is_none());
}

#[test]
fn a_reset_ends_the_lap_and_keeps_the_times() {
    let mut car = Script::on_a_lap();
    car.go_to(1.0);
    car.go_to(801.0);
    // The ticks begin again.
    car.now = snapshot(1, 0, Some(990.0));
    car.times = car.timer.after(&car.now);
    assert!(car.times == LapTimes { lap: Lap::None, last: done(500, true), best: Some(500) });
    car.drive(&[992.0]);
    assert!(car.lap() == Lap::Out);
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(500, true), best: Some(500) });
    car.drive(&[3.0]);
    assert!(car.lap() == timed(1, 0, true));
    // Ticks below the last are a new run, whatever the epoch says.
    car.now.tick = 2;
    car.drive(&[5.0]);
    assert!(car.lap() == Lap::None);
    // An epoch that goes back is another one too.
    car.now.epoch = 0;
    car.drive(&[9.0]);
    assert!(car.lap() == Lap::None);
}

#[test]
fn a_new_epoch_on_the_far_side_of_the_line_is_no_crossing() {
    let mut car = Script::on_a_lap();
    car.go_to(999.0);
    car.now.epoch = 7;
    car.drive(&[1.0]);
    assert!(car.times == LapTimes { lap: Lap::None, last: None, best: None });
}

#[test]
fn over_the_line_backward_and_forward_again() {
    let mut car = Script::on_a_lap();
    // Half a metre behind the line is still rolling back, and a little more isn't.
    car.drive(&[0.2, 999.9, 999.5]);
    assert!(car.lap() == timed(3, 0, true));
    car.drive(&[999.4]);
    assert!(car.lap() == timed(4, 2, false));
    car.drive(&[998.0, 999.0]);
    assert!(car.lap() == timed(6, 2, false));
    car.drive(&[0.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
    // The new lap counts.
    car.go_to(0.0);
    assert!(car.times.last == done(500, true) && car.times.best == Some(500));
}

#[test]
fn a_whole_lap_and_back_over_the_line() {
    let mut car = Script::on_a_lap();
    car.go_to(999.0);
    // All the way back, a little over the line, and forward again. All sectors were entered, but it isn't a lap.
    car.back_to(997.0);
    car.back_to(997.0);
    assert!(matches!(car.lap(), Lap::Timed { sector: 2, is_valid: false, .. }));
    car.drive(&[999.0, 1.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
}

#[test]
fn the_wrong_way_round() {
    let mut car = Script::on_a_lap();
    car.drive(&[999.0]);
    assert!(car.lap() == timed(1, 2, false));
    for _ in 0..3 {
        car.back_to(501.0);
        assert!(matches!(car.lap(), Lap::Timed { sector: 1, is_valid: false, .. }));
        car.back_to(999.0);
        assert!(matches!(car.lap(), Lap::Timed { sector: 2, is_valid: false, .. }) && car.times.last.is_none());
    }
    // Forward through the last sector alone.
    car.back_to(601.0);
    car.go_to(999.0);
    assert!(matches!(car.lap(), Lap::Timed { sector: 2, is_valid: false, .. }));
    car.drive(&[1.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
}

#[test]
fn turning_round_within_a_lap_costs_only_time() {
    let mut car = Script::on_a_lap();
    car.go_to(311.0);
    car.back_to(281.0);
    // The sector stays the furthest one.
    assert!(car.lap() == timed(170, 1, true));
    car.go_to(311.0);
    car.back_to(1.0);
    assert!(car.lap() == timed(340, 1, true));
    car.go_to(1.0);
    assert!(car.times.last == done(840, true));
}

#[test]
fn backward_on_the_way_to_the_line() {
    let mut car = Script::new(&track(1000.0, &[300.0]), 5.0);
    car.drive(&[3.0, 1.0, 999.0, 997.0]);
    assert!(car.lap() == Lap::Out);
    car.drive(&[999.0, 1.0]);
    assert!(car.lap() == timed(0, 0, true));
}

#[test]
fn a_cut_over_a_sector_start_leaves_no_time() {
    let mut car = Script::on_a_lap();
    car.go_to(201.0);
    car.drive(&[401.0]);
    assert!(car.lap() == timed(101, 1, false));
    // The sector goes with the car from now on.
    car.go_to(701.0);
    assert!(car.lap() == timed(251, 2, false));
    car.back_to(601.0);
    assert!(car.lap() == timed(301, 1, false));
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
    car.go_to(1.0);
    assert!(car.times.last == done(500, true));
}

#[test]
fn a_cut_within_a_sector_leaves_an_invalid_time() {
    let mut car = Script::on_a_lap();
    car.go_to(401.0);
    // Up to 5 m in a tick is driving.
    car.drive(&[406.0]);
    assert!(car.lap() == timed(201, 1, true));
    car.drive(&[411.1]);
    assert!(car.lap() == timed(202, 1, false));
    car.drive(&[601.0]);
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(403, false), best: None });
}

#[test]
fn a_jump_back_leaves_an_invalid_time() {
    let mut car = Script::on_a_lap();
    car.go_to(501.0);
    // The way back is 0.5 m more than the way ahead, for the rolling.
    car.drive(&[495.5]);
    assert!(car.lap() == timed(251, 1, true));
    car.drive(&[489.0]);
    assert!(car.lap() == timed(252, 1, false));
    car.drive(&[201.0]);
    assert!(car.lap() == timed(253, 1, false));
    car.go_to(1.0);
    assert!(car.times.last == done(653, false) && car.times.best.is_none());
}

#[test]
fn a_jump_over_the_line_is_no_crossing() {
    // Forward, on a lap.
    let mut car = Script::on_a_lap();
    car.go_to(901.0);
    car.drive(&[101.0]);
    assert!(car.times == LapTimes { lap: timed(451, 0, false), last: None, best: None });
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
    // Backward, on a lap.
    car.drive(&[901.0]);
    assert!(car.lap() == timed(1, 2, false));
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
    // Exactly half way round counts as ahead, which is within the only sector here.
    let mut car = Script::new(&track(1000.0, &[]), 999.0);
    car.drive(&[1.0, 501.0]);
    car.go_to(1.0);
    assert!(car.times.last == done(251, false));
    // Both ways, on the way to the line.
    let mut car = Script::new(&track(1000.0, &[]), 950.0);
    car.drive(&[50.0, 950.0, 50.0]);
    assert!(car.lap() == Lap::Out);
}

#[test]
fn track_limits() {
    let off = wheel(Grass, 900.0);
    let mut car = Script::on_a_lap();
    // One wheel on the track or on a kerb is enough, also in the air.
    for one in [wheel(Asphalt, 2000.0), wheel(Kerb, 2000.0), wheel(Kerb, 0.0)] {
        for i in 0..4 {
            let mut wheels = [off; 4];
            wheels[i] = one;
            car.stand_on(wheels);
        }
    }
    // It flies over the grass.
    car.stand_on([wheel(Grass, 0.0); 4]);
    assert!(car.lap() == timed(13, 0, true));
    // It lands there on one wheel.
    car.stand_on([wheel(Grass, 0.0), wheel(Gravel, 0.0), wheel(Gravel, 10.0), wheel(Grass, 0.0)]);
    assert!(car.lap() == timed(14, 0, false));
    car.go_to(1.0);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(514, false), best: None });
}

#[test]
fn run_off_is_beside_the_track() {
    let mut car = Script::on_a_lap();
    car.stand_on([wheel(RunOff, 900.0), wheel(RunOff, 900.0), wheel(RunOff, 900.0), wheel(Asphalt, 900.0)]);
    assert!(matches!(car.lap(), Lap::Timed { is_valid: true, .. }));
    car.stand_on([wheel(RunOff, 900.0); 4]);
    assert!(matches!(car.lap(), Lap::Timed { is_valid: false, .. }));
}

#[test]
fn off_at_the_line_spoils_both_laps() {
    let mut car = Script::on_a_lap();
    car.go_to(999.0);
    car.now.wheels = [wheel(Gravel, 1.0); 4];
    car.drive(&[1.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, false), last: done(500, false), best: None });
    // It doesn't matter before the lap.
    let mut car = Script::new(&track(1000.0, &[]), 990.0);
    car.now.wheels = [wheel(Gravel, 1.0); 4];
    car.drive(&[993.0, 996.0]);
    car.now.wheels = [wheel(Asphalt, 1.0); 4];
    car.drive(&[999.0, 1.0]);
    assert!(car.lap() == timed(0, 0, true));
}

#[test]
fn no_place_for_a_while() {
    let mut car = Script::on_a_lap();
    car.go_to(299.0);
    let away = |car: &mut Script| {
        for _ in 0..10 {
            car.now.tick += 1;
            car.now.place = None;
            car.times = car.timer.after(&car.now);
        }
    };
    away(&mut car);
    assert!(car.lap() == timed(159, 0, true));
    car.drive(&[303.0]);
    assert!(car.lap() == timed(160, 1, true));
    away(&mut car);
    car.drive(&[353.0]);
    assert!(car.lap() == timed(171, 1, false));
    // A place that isn't a number, or far outside, is none.
    car.drive(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 2001.0, -1001.0]);
    assert!(car.lap() == timed(178, 1, false));
    // A little outside is once round.
    car.drive(&[355.0, 1357.0, -641.0]);
    assert!(car.lap() == timed(181, 1, false));
}

#[test]
fn a_road_without_a_centreline_has_no_laps() {
    let mut timer = Timer::new(&track(1000.0, &[500.0]));
    for tick in 0..100 {
        assert!(timer.after(&snapshot(0, tick, None)) == LapTimes { lap: Lap::None, last: None, best: None });
    }
    // Where it is first seen is where it begins.
    assert!(timer.after(&snapshot(0, 100, Some(999.0))).lap == Lap::None);
    assert!(timer.after(&snapshot(0, 101, Some(1.0))).lap == timed(0, 0, true));
}

#[test]
fn standing_on_the_line() {
    // At the start, up to half a metre to either side is standing.
    let mut car = Script::new(&track(1000.0, &[]), 0.0);
    car.drive(&[999.999, 0.0, 0.001, 999.6, 0.4, 0.5, 999.5]);
    assert!(car.lap() == Lap::None);
    car.drive(&[0.6]);
    assert!(car.lap() == Lap::Out);
    // On a lap, neither lap is spoiled, and nothing begins.
    car.go_to(999.0);
    car.drive(&[0.0]);
    let start = car.now.tick;
    for i in 0..500 {
        car.drive(&[if i % 2 == 0 { 999.7 } else { 0.1 }]);
    }
    assert!(car.lap() == timed(car.now.tick - start, 0, true) && car.times.last.is_none());
}

#[test]
fn starting_close_to_the_line() {
    let mut car = Script::new(&track(1000.0, &[]), 999.8);
    car.drive(&[999.9, 0.1, 0.3]);
    assert!(car.lap() == Lap::None);
    car.drive(&[0.4]);
    assert!(car.lap() == timed(0, 0, true));
    // It begins after the line, so it goes round once first.
    let mut car = Script::new(&track(1000.0, &[]), 0.0);
    car.go_to(999.0);
    assert!(car.lap() == Lap::Out);
}

#[test]
fn jitter_never_makes_a_lap_or_spoils_one() {
    let mut car = Script::on_a_lap();
    let mut distance = 1.0;
    // Forward by 0.1 m on average, and back in every third tick.
    let mut tick = 0;
    while car.times.last.is_none() {
        distance += if tick % 3 == 2 { -0.4 } else { 0.35 };
        tick += 1;
        car.drive(&[distance % 1000.0]);
        assert!(matches!(car.lap(), Lap::Timed { is_valid: true, .. }));
    }
    let LapTime { ticks, is_valid } = car.times.last.unwrap();
    // 999 m at 0.1 m a tick, and it is up to 0.6 m ahead of the average.
    assert!(is_valid && ticks > 9980 && ticks <= 9990);
}

#[test]
fn short_tracks() {
    // Half a metre round: 0.125 m is the furthest in a tick, and 0.0625 m is rolling back.
    let mut car = Script::new(&track(0.5, &[0.25]), 0.375);
    car.drive(&[0.4375]);
    assert!(car.lap() == Lap::None);
    car.drive(&[0.46875, 0.0]);
    assert!(car.lap() == timed(0, 0, true));
    car.drive(&[0.125, 0.25, 0.375, 0.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(4, true), best: Some(4) });
    // Half a lap in a tick is a jump.
    car.drive(&[0.125, 0.375, 0.0]);
    assert!(car.times == LapTimes { lap: timed(0, 0, true), last: done(4, true), best: Some(4) });
    // Two sectors and the line in one tick.
    let mut car = Script::new(&track(100.0, &[1.0, 2.0, 98.0, 99.0]), 95.0);
    car.drive(&[97.0, 3.0]);
    assert!(car.lap() == Lap::Out);
    car.drive(&[99.0, 2.5]);
    assert!(car.lap() == timed(0, 2, true));
    for i in 1..=23 {
        car.drive(&[2.5 + 4.0 * i as f64]);
    }
    assert!(car.lap() == timed(23, 2, true));
    car.drive(&[97.5, 2.4]);
    assert!(car.times.last == done(25, true) && car.lap() == timed(0, 2, true));
    let times = car.timer.details();
    assert!(times.last.as_slice() == &[0, 0, 25, 0, 0] && times.current.as_slice() == &[0, 0]);
}

#[test]
fn tracks_without_laps() {
    for length in [0.0, -5.0, 1e-9, 7e-6, 1.1e6, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut car = Script::new(&track(length, &[1.0, f64::NAN]), 0.0);
        car.drive(&[1.0, 0.0, f64::NAN, 5e5, -1.0, 0.0]);
        assert!(car.times == LapTimes { lap: Lap::None, last: None, best: None });
        assert!(car.timer.details() == Details::NONE);
    }
}

#[test]
fn bad_sector_starts_are_left_out() {
    let starts = [f64::NAN, -3.0, 0.0, 300.0, 300.0, 200.0, f64::INFINITY, 700.0, 1000.0, 1e300, 5.0];
    let mut car = Script::new(&track(1000.0, &starts), 999.0);
    car.drive(&[1.0]);
    car.go_to(301.0);
    assert!(car.lap() == timed(150, 1, true));
    car.go_to(701.0);
    assert!(car.lap() == timed(350, 2, true));
    car.go_to(1.0);
    assert!(car.times.last == done(500, true));
}

#[test]
fn many_hours() {
    let mut car = Script::on_a_lap();
    // A lap of 10,000 hours, and then one at the end of all ticks.
    car.go_to(501.0);
    car.now.tick += 36_000_000_000;
    car.go_to(1.0);
    assert!(car.times.last == done(36_000_000_500, true));
    car.now.tick = u64::MAX - 1000;
    car.go_to(1.0);
    let ticks = car.now.tick;
    car.go_to(1.0);
    assert!(car.now.tick == ticks + 500 && car.times.last == done(500, true) && car.times.best == Some(500));
    // Then they begin again.
    car.now.tick = 0;
    car.drive(&[3.0]);
    assert!(car.lap() == Lap::None);
}

#[test]
fn the_same_tick_twice_does_nothing() {
    let mut car = Script::on_a_lap();
    car.go_to(999.0);
    for _ in 0..3 {
        let times = car.timer.after(&car.now);
        assert!(times == car.times && times == car.timer.times());
    }
    car.drive(&[1.0]);
    for _ in 0..3 {
        assert!(car.timer.after(&car.now) == car.times);
    }
    assert!(car.times.last == done(500, true));
}

#[test]
fn sector_times_and_the_difference_to_the_best_lap() {
    let mut car = Script::on_a_lap();
    assert!(car.timer.details() == Details::NONE);
    car.go_to(501.0);
    let details = car.timer.details();
    assert!(details.current.as_slice() == &[150] && details.difference.is_none());
    car.go_to(1.0);
    // At 301 m after 150 ticks, at 701 m after 350, and at 1 m after 500.
    let details = car.timer.details();
    assert!(details.last.as_slice() == &[150, 200, 150] && details.best == details.last);
    assert!(details.current.as_slice().is_empty() && details.last_difference.is_none());
    assert!(details.difference == Some(0));
    // The same speed is no difference, but for the tick that a mark is late.
    for _ in 0..499 {
        let to = car.now.place.unwrap().distance + 2.0;
        car.drive(&[to % 1000.0]);
        assert!(matches!(car.timer.details().difference, Some(-1..=0)));
    }
    car.drive(&[1.0]);
    let details = car.timer.details();
    assert!(details.last_difference == Some(0) && details.best.as_slice() == &[150, 200, 150]);
    // It stands for 30 ticks in the second sector, and then makes up for 50.
    car.go_to(401.0);
    car.drive(&[401.0; 30]);
    assert!(matches!(car.timer.details().difference, Some(29..=30)));
    for i in 1..=50 {
        car.drive(&[401.0 + 4.0 * i as f64]);
    }
    assert!(matches!(car.timer.details().difference, Some(-21..=-20)));
    car.go_to(1.0);
    let details = car.timer.details();
    assert!(car.times.last == done(480, true) && details.last_difference == Some(-20));
    assert!(details.last.as_slice() == &[150, 180, 150] && details.best == details.last);
    // A lap that gets no time has no difference, and leaves the others as they are.
    car.go_to(201.0);
    car.drive(&[401.0]);
    let after = car.timer.details();
    assert!(after.difference.is_none() && after.current.as_slice().is_empty());
    assert!(after.last == details.last && after.best == details.best && after.last_difference == Some(-20));
    car.go_to(1.0);
    assert!(car.timer.details() == Details { difference: Some(0), ..details });
}

#[test]
fn an_invalid_lap_has_sector_times_too() {
    let mut car = Script::on_a_lap();
    car.go_to(1.0);
    car.go_to(101.0);
    car.stand_on([wheel(Gravel, 1.0); 4]);
    car.go_to(1.0);
    let details = car.timer.details();
    assert!(details.last.as_slice() == &[151, 200, 150] && details.best.as_slice() == &[150, 200, 150]);
    assert!(details.last_difference == Some(1));
}

#[test]
fn many_sectors() {
    let starts: Vec<f64> = (1..20).map(|i| 50.0 * i as f64).collect();
    let mut car = Script::new(&track(1000.0, &starts), 999.0);
    car.drive(&[1.0]);
    car.go_to(999.0);
    assert!(car.lap() == timed(499, 19, true));
    car.drive(&[1.0]);
    assert!(car.times.last == done(500, true));
    assert!(car.timer.details().last.as_slice() == &[25; 8]);
}
