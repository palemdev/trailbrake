//! Which laps count.

use super::*;

fn gates() -> Gates {
    Gates::new(oval().info())
}

/// Drives from where the car is to `to` m since the line, forward or backwards, by steps of 0.1 m.
fn drive(progress: &mut Progress, gates: &Gates, from: f64, to: f64) -> u32 {
    let steps = ((to - from).abs() / 0.1).ceil() as usize;
    let mut crossings = 0;
    for i in 1..steps + 1 {
        let at = from + (to - from) * i as f64 / steps as f64;
        crossings += progress.go_to(at.rem_euclid(gates.length), gates).is_some() as u32;
    }
    crossings
}

fn assert_at(progress: &Progress, metres: f64, laps: u32) {
    assert!((progress.metres() - metres).abs() < 1e-6 && progress.laps() == laps, "{progress:?}");
}

#[test]
fn a_lap_goes_from_line_to_line() {
    let gates = gates();
    let length = gates.length;
    let mut progress = Progress::new(-24.0);
    assert!(drive(&mut progress, &gates, -24.0, -0.05) == 0);
    assert_at(&progress, -0.05, 0);
    assert!(drive(&mut progress, &gates, -0.05, 1.0) == 1);
    assert_at(&progress, 1.0, 0);
    assert!(drive(&mut progress, &gates, 1.0, length - 0.05) == 0);
    assert_at(&progress, length - 0.05, 0);
    assert!(drive(&mut progress, &gates, length - 0.05, length + 0.05) == 1);
    assert_at(&progress, length + 0.05, 1);
    // It doesn't drift in a hundred laps.
    drive(&mut progress, &gates, length + 0.05, 101.0 * length + 7.0);
    assert_at(&progress, 101.0 * length + 7.0, 101);
}

/// How far past the line the car is tells who was first in a tick.
#[test]
fn a_crossing_tells_how_far_past_the_line_the_car_is() {
    let gates = gates();
    let mut progress = Progress::new(-1.0);
    let crossing = progress.go_to(0.25, &gates).unwrap();
    assert!((crossing.past - 0.25).abs() < 1e-9);
    // Right on the line is over it.
    let mut progress = Progress::new(-1.0);
    assert!(progress.go_to(0.0, &gates).unwrap().past == 0.0 && progress.gate_at() == SECTORS[1]);
}

/// Back over the line and forward again is the same lap, however often.
#[test]
fn a_lap_doesnt_count_twice() {
    let gates = gates();
    let length = gates.length;
    let mut progress = Progress::new(-8.0);
    drive(&mut progress, &gates, -8.0, length + 5.0);
    for _ in 0..3 {
        drive(&mut progress, &gates, length + 5.0, length - 5.0);
        assert_at(&progress, length - 5.0, 1);
        drive(&mut progress, &gates, length - 5.0, length + 5.0);
        assert_at(&progress, length + 5.0, 1);
    }
    // Nor does a lap backwards, which has to be driven back first.
    drive(&mut progress, &gates, length + 5.0, -length);
    assert!(progress.metres() < 0.0 && progress.laps() == 1);
    drive(&mut progress, &gates, -length, length + 5.0);
    assert_at(&progress, length + 5.0, 1);
}

/// Across the infield from one straight to the other, past the second sector's start at 320 m.
#[test]
fn who_misses_a_sector_stays_there() {
    let gates = gates();
    let length = gates.length;
    let mut progress = Progress::new(-8.0);
    drive(&mut progress, &gates, -8.0, 150.0);
    progress.go_to(600.0, &gates);
    assert_at(&progress, 320.0, 0);
    // It goes on, over the line and through the third sector's start, and stays there.
    let mut cut = progress;
    drive(&mut cut, &gates, 600.0, length + 319.0);
    assert_at(&cut, 320.0, 0);
    // Until it drives through it.
    drive(&mut cut, &gates, length + 319.0, length + 321.0);
    assert_at(&cut, 321.0, 0);
    drive(&mut cut, &gates, 321.0, length + 1.0);
    assert_at(&cut, length + 1.0, 1);
    // Or it turns round and drives back at once.
    drive(&mut progress, &gates, 600.0, 310.0);
    assert_at(&progress, 310.0, 0);
    drive(&mut progress, &gates, 310.0, 330.0);
    assert_at(&progress, 330.0, 0);
}

/// Across the line to the other straight, or back over it, no lap ends.
#[test]
fn a_jump_over_the_line_ends_no_lap() {
    let gates = gates();
    let length = gates.length;
    let mut progress = Progress::new(-8.0);
    drive(&mut progress, &gates, -8.0, length - 150.0);
    assert!(progress.go_to(100.0, &gates).is_none());
    assert_at(&progress, length, 0);
    let mut progress = Progress::new(-8.0);
    drive(&mut progress, &gates, -8.0, 100.0);
    assert!(progress.go_to(length - 150.0, &gates).is_none());
    assert_at(&progress, -150.0, 0);
}

/// A sector start that isn't one is left out.
#[test]
fn odd_sectors_are_left_out() {
    let mut info = oval().info().clone();
    info.sector_starts = vec![-5.0, 0.0, 300.0, 200.0, f64::NAN, 302.0, 5000.0];
    let gates = Gates::new(&info);
    let mut progress = Progress::new(-1.0);
    drive(&mut progress, &gates, -1.0, 1.0);
    assert!(progress.gate_at() == 300.0);
    drive(&mut progress, &gates, 1.0, 298.0);
    // Through two of them in one tick.
    progress.go_to(302.5, &gates);
    assert!(progress.gate_at() == gates.length);
}
