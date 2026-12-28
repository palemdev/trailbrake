use super::super::Pace;

const LENGTH: f64 = 1000.0;

/// A lap that begins slowly and gets faster: where it is after so many ticks, from 0.03 m after the line.
fn place(ticks: u64) -> f64 {
    let t = ticks as f64 * 1e-3;
    0.03 + 8.0 * t + 0.9 * t * t
}

/// The first tick over the line at the end.
fn time() -> u64 {
    (0..).find(|&ticks| place(ticks) >= LENGTH).unwrap()
}

/// Every 20th tick, and the one in which the next lap begins.
fn lap() -> Vec<(f64, u64)> {
    let end = time();
    let mut points: Vec<(f64, u64)> = (0..end).step_by(20).map(|ticks| (place(ticks), ticks)).collect();
    points.push((place(end) - LENGTH, end));
    points
}

#[test]
fn a_lap_is_level_with_itself() {
    let pace = Pace::new(LENGTH, lap()).unwrap();
    for ticks in 0..time() {
        assert!((pace.ticks_at(place(ticks)) - ticks as f64).abs() < 0.5);
    }
    assert!(pace.ticks_at(0.0) == 0.0 && pace.ticks_at(-3.0) == 0.0);
    assert!(pace.ticks_at(1e9) == time() as f64);
    let line = pace.ticks_at(LENGTH);
    assert!(line > time() as f64 - 1.0 && line <= time() as f64);
}

/// It stands, and rolls back: the first time at a place counts.
#[test]
fn a_place_counts_when_the_car_first_gets_there() {
    let points = [(0.0, 0), (400.0, 4000), (400.0, 5000), (390.0, 5500), (400.0, 6000), (800.0, 9000), (0.0, 11000)];
    let pace = Pace::new(LENGTH, points).unwrap();
    assert!(pace.ticks_at(200.0) == 2000.0 && pace.ticks_at(400.0) == 4000.0);
    assert!(pace.ticks_at(395.0) == 3950.0 && pace.ticks_at(900.0) == 10000.0);
}

/// Half a metre back over the line doesn't end a lap, so its points may do that.
#[test]
fn it_may_rock_on_the_line() {
    let points = [(0.1, 0), (999.8, 300), (0.2, 600), (500.0, 5000), (999.9, 9000), (0.1, 9001)];
    let pace = Pace::new(LENGTH, points).unwrap();
    assert!(pace.ticks_at(0.1) == 0.0 && pace.ticks_at(0.2) == 600.0);
    assert!((pace.ticks_at(1000.0) - 9000.5).abs() < 1e-6);
}

#[test]
fn what_is_no_lap_has_no_pace() {
    let whole = [(0.0, 0), (400.0, 4000), (800.0, 8000), (0.0, 10000)];
    assert!(Pace::new(LENGTH, whole).is_some());
    assert!(Pace::new(LENGTH, []).is_none());
    assert!(Pace::new(LENGTH, whole[..3].to_vec()).is_none());
    assert!(Pace::new(LENGTH, whole[1..].to_vec()).is_none());
    assert!(Pace::new(LENGTH, [(0.0, 0), (f64::NAN, 10), (400.0, 4000), (800.0, 8000), (0.0, 10000)]).is_none());
    for length in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        assert!(Pace::new(length, whole).is_none());
    }
}

/// The line in the middle of a piece is nothing special, and its places count from its start.
#[test]
fn a_piece_over_the_line_is_level_with_itself() {
    let points = (0..=100).map(|step| ((900.0 + 2.0 * step as f64) % LENGTH, 50 * step as u64));
    let pace = Pace::of_piece(LENGTH, points).unwrap();
    for (distance, ticks) in [(-1.0, 0.0), (0.0, 0.0), (99.0, 2475.0), (101.0, 2525.0), (200.0, 5000.0), (201.0, 5000.0)] {
        assert!((pace.ticks_at(distance) - ticks).abs() < 1e-6);
    }
    assert!(Pace::of_piece(LENGTH, []).is_none() && Pace::of_piece(LENGTH, [(f64::NAN, 0)]).is_none());
}
