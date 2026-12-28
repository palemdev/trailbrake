//! What water leaves of the grip.

use super::*;

const TYRE: Water = Water { grip: 1.0, film: 0.3, float_speed: 20.0, least: 0.2 };

#[test]
fn a_dry_road_leaves_all_of_it() {
    for speed in [0.0, 1.0, 50.0, 1e9] {
        assert!(TYRE.share(0.0, speed) == 1.0 && Water::DRY_TYRE.share(0.0, speed) == 1.0);
        assert!(Water { grip: 0.9, ..TYRE }.share(0.0, speed) == 0.9);
    }
    assert!(TYRE.is_valid() && Water::DRY_TYRE.is_valid());
}

/// 1 mm at 20 m/s: a film costs 0.3 / 1.02, and half of what is above 0.2 floats.
#[test]
fn it_is_what_one_works_out_by_hand() {
    let film = 1.0 - 0.3 / 1.02;
    assert!((TYRE.share(1.0, 0.0) - film).abs() < 1e-12);
    assert!((TYRE.share(1.0, 20.0) - (0.2 + 0.5 * (film - 0.2))).abs() < 1e-12);
    assert!((Water { grip: 0.9, ..TYRE }.share(1.0, 20.0) - 0.9 * TYRE.share(1.0, 20.0)).abs() < 1e-12);
}

/// No depth and no speed makes a step in it, takes all of it, or gives some back.
#[test]
fn it_falls_smoothly_to_its_floor() {
    let mut before = 1.0;
    for i in 0..10_000 {
        let share = TYRE.share(i as f64 * 0.001, 40.0);
        assert!(share <= before && share > 0.2 && before - share < 0.02);
        before = share;
    }
    for i in 0..1000 {
        let speed = i as f64 * 0.1;
        assert!(TYRE.share(0.5, speed + 0.1) < TYRE.share(0.5, speed));
    }
    assert!((TYRE.share(1e6, 1e3) - 0.2).abs() < 1e-9);
}

#[test]
fn numbers_out_of_range_are_not_valid() {
    for water in [
        Water { grip: 0.0, ..TYRE },
        Water { film: 0.9, ..TYRE },
        Water { float_speed: 0.0, ..TYRE },
        Water { least: 0.0, ..TYRE },
        Water { film: 0.6, least: 0.5, ..TYRE },
        Water { film: f64::NAN, ..TYRE },
    ] {
        assert!(!water.is_valid());
    }
}
