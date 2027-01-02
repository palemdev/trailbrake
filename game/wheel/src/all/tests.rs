mod trial;

use super::*;

const TUNING: Tuning =
    Tuning { half_range: 7.854, strength: 1.0, damping: 1.0, road: 1.0, least: 0.0, base: 25.0, inertia: 0.05, delay: 0.008 };
const ROADSTER: Steering = Steering { lock: 0.5585, arm: 0.12 };

fn rim_at(tuning: Tuning, angle: f64) -> Rim {
    let mut rim = Rim::new(&tuning, &ROADSTER);
    rim.see(angle, 1e-3);
    rim
}

#[test]
fn the_force_is_that_of_a_real_car() {
    let rim = rim_at(TUNING, 0.0);
    assert!((rim.push(1402.0, 30.0).torque - 11.96).abs() < 0.01 && rim.push(-1402.0, 30.0).torque == -rim.push(1402.0, 30.0).torque);
    let half = rim_at(Tuning { strength: 0.5, ..TUNING }, 0.0);
    assert!((half.push(1402.0, 30.0).torque - 5.98).abs() < 0.01);
    // A quicker steering is a heavier one.
    let weak = Tuning { strength: 0.1, ..TUNING };
    let quick = rim_at(Tuning { half_range: 0.5 * 7.854, ..weak }, 0.0);
    assert!((quick.push(1402.0, 30.0).torque - 2.393).abs() < 0.001);
}

/// With less way from the middle to the lock, a rim that nobody holds swings at a strength that is calm at 900 degrees.
#[test]
fn a_narrow_range_takes_less_strength() {
    let whole = 7.853_981_633_974_483;
    let at = |degrees: f64, strength: f64, delay: f64| Tuning { half_range: whole * degrees / 900.0, strength, delay, ..TUNING };
    let torque = |tuning: Tuning| rim_at(tuning, 0.0).push(100.0, 30.0).torque;
    // 900 degrees and more take all of it, and a slow device half.
    for degrees in [900.0, 1440.0] {
        assert!(at(degrees, 1.0, 0.008).strongest() == 1.0 && at(degrees, 1.0, 0.02).strongest() == 0.5);
    }
    // 80% of how steep 100% is there.
    for (degrees, most) in [(720.0, 0.512), (540.0, 0.288), (360.0, 0.128), (270.0, 0.072)] {
        for (delay, share) in [(0.008, 1.0), (0.02, 0.5)] {
            let most = most * share;
            assert!((at(degrees, 1.0, delay).strongest() - most).abs() < 1e-9);
            assert!((torque(at(degrees, 1.0, delay)) - torque(at(degrees, most, delay))).abs() < 1e-9);
            assert!(torque(at(degrees, 0.5 * most, delay)) < 0.51 * torque(at(degrees, most, delay)));
        }
    }
    // More range never takes less.
    for i in 200..1000 {
        assert!(at(i as f64, 1.0, 0.008).strongest() <= at(i as f64 + 1.0, 1.0, 0.008).strongest());
    }
    // What may go out at most stays as the player set it, so that kerbs aren't cut off.
    assert!(at(360.0, 0.4, 0.008).most() == at(900.0, 0.4, 0.008).most());
}

#[test]
fn damping_grows_with_speed_and_inertia_but_not_past_the_delay() {
    let damping = |tuning: Tuning, speed: f64| Rim::new(&tuning, &ROADSTER).damping(speed);
    assert!((damping(TUNING, 30.0) - 0.65).abs() < 1e-9 && (damping(TUNING, 60.0) - 1.1).abs() < 1e-9);
    assert!(damping(TUNING, -30.0) == damping(TUNING, 30.0));
    assert!((damping(TUNING, 0.0) - 0.8).abs() < 1e-9);
    let late = Tuning { delay: 0.05, ..TUNING };
    assert!((damping(late, 60.0) - 0.5).abs() < 1e-9);
}

#[test]
fn a_turning_rim_is_held_back() {
    let mut rim = rim_at(TUNING, 0.0);
    for i in 1..100 {
        rim.see(i as f64 * 2e-3, 1e-3);
    }
    assert!((rim.rate() - 2.0).abs() < 1e-3 && (rim.push(0.0, 30.0).torque + 1.3).abs() < 1e-3);
    rim.forget();
    assert!(rim.rate() == 0.0 && rim.push(1000.0, 30.0).torque == 0.0);
}

/// Most older wheels tell a new angle only every 2 to 16 ms.
#[test]
fn the_rate_holds_between_two_reports() {
    for every in [1, 2, 4, 8, 16] {
        let mut rim = rim_at(TUNING, 0.0);
        for i in 1..=200 {
            rim.see((i / every * every) as f64 * 0.02, 1e-3);
            assert!(i < 100 || (rim.rate() - 20.0).abs() < 0.5, "{every}, {i}: {}", rim.rate());
        }
        // Then it stands still.
        for _ in 0..every / 2 + 50 {
            rim.see(4.0, 1e-3);
        }
        assert!(rim.rate() < 0.1, "{every}: {}", rim.rate());
    }
}

/// A busy computer sees a report some ms late now and then. The lock after a runaway starts anew with every dip.
#[test]
fn a_late_report_makes_no_dip() {
    let mut rim = rim_at(TUNING, 0.0);
    let mut now = 0;
    for round in 0..40 {
        for gap in [1, 1, 2, 1, 4, 1, 1, 5, 1, 3] {
            for i in 1..=gap {
                let seen = if i < gap { now } else { now + gap };
                rim.see(seen as f64 * 0.026, 1e-3);
                assert!(round < 5 || (rim.rate() - 26.0).abs() < 0.3, "{}", rim.rate());
            }
            now += gap;
        }
    }
}

#[test]
fn a_jerk_after_a_rest_ends_too() {
    for rest in [0, 1, 49, 50, 51, 5000] {
        let mut rim = rim_at(TUNING, 0.0);
        for _ in 0..rest {
            rim.see(0.0, 1e-3);
        }
        rim.see(0.5, 1e-3);
        assert!(rim.rate() > 0.0);
        for _ in 0..200 {
            rim.see(0.5, 1e-3);
        }
        assert!(rim.rate() < 1e-3, "{rest}: {}", rim.rate());
    }
}

#[test]
fn past_the_lock_there_is_a_spring() {
    let past = |angle: f64| rim_at(TUNING, angle).push(0.0, 0.0).torque;
    assert!(past(7.8) == 0.0 && past(-7.8) == 0.0);
    assert!((past(8.054) + 6.0).abs() < 1e-9 && (past(-8.054) - 6.0).abs() < 1e-9);
    assert!(steering(8.054, 7.854) == 1.0 && steering(-3.927, 7.854) == -0.5);
}

#[test]
fn what_nobody_knows_makes_it_weaker() {
    let unknown = Tuning { base: f64::NAN, ..TUNING }.checked();
    assert!(unknown.base == STRONGEST_BASE);
    assert!(level(5.0, unknown.base, false) < level(5.0, 8.0, false));
    assert!(level(5.0, 8.0, true) == -level(5.0, 8.0, false));
    assert!(Tuning { strength: f64::NAN, ..TUNING }.most() == 0.0);
    assert!(Tuning { delay: 0.02, ..TUNING }.most() == 8.0 && TUNING.most() == 16.0);
    let strongest = Tuning { road: 9.0, ..TUNING };
    assert!(strongest.checked().road == 3.0 && Tuning { delay: 0.02, ..strongest }.checked().road == 2.0);
    assert!(Tuning { base: 2.5, ..TUNING }.most() == 2.5);
}

#[test]
fn no_number_breaks_it() {
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0, 1e300, -1e300, 1e-300, 3.0];
    for a in odd {
        for b in odd {
            for c in odd {
                let tuning = Tuning { half_range: a, strength: b, damping: c, road: 1.0, least: a, base: a, inertia: b, delay: c };
                let mut rim = Rim::new(&tuning, &Steering { lock: a, arm: c });
                for angle in [a, b, c, 0.1] {
                    rim.see(angle, 1e-3);
                    rim.see(b, c);
                    assert!(rim.push(a, b).torque.is_finite() && rim.push(b, c).torque.is_finite());
                }
                assert!(tuning.most().is_finite() && level(a, b, false).abs() <= 1.0 && steering(b, c).abs() <= 1.0);
            }
        }
    }
}

/// A bump comes through as strong as the player wants it, and what lasts, such as a bend, as before.
#[test]
fn only_what_is_quick_gets_stronger() {
    let felt = |road: f64, force: &dyn Fn(f64) -> f64| {
        let mut rim = rim_at(Tuning { road, ..TUNING }, 0.0);
        let mut most = 0.0_f64;
        for i in 0..3000 {
            let force = force(i as f64 * 1e-3);
            rim.roll(force, 1e-3);
            if i >= 2000 {
                most = most.max(rim.push(force, 30.0).torque.abs());
            }
        }
        most
    };
    let wave = |rate: f64| move |time: f64| 100.0 * (std::f64::consts::TAU * rate * time).sin();
    let share = |rate: f64| felt(3.0, &wave(rate)) / felt(1.0, &wave(rate));
    assert!(share(40.0) > 2.6 && share(40.0) < 3.1, "{}", share(40.0));
    assert!(share(0.5) < 1.1, "{}", share(0.5));
    assert!((felt(3.0, &|_| 1000.0) - felt(1.0, &|_| 1000.0)).abs() < 1e-6);
    // As it comes, not a bit of the force is another, and a wrong number counts as that.
    let mut rim = rim_at(Tuning { road: f64::NAN, ..TUNING }, 0.0);
    rim.roll(1402.0, 1e-3);
    assert!(rim.push(1402.0, 30.0) == rim_at(TUNING, 0.0).push(1402.0, 30.0));
    for wrong in [f64::NAN, f64::INFINITY, -1e300] {
        let mut rim = rim_at(Tuning { road: 3.0, ..TUNING }, 0.0);
        rim.roll(wrong, 1e-3);
        rim.roll(0.0, wrong);
        assert!(rim.push(0.0, 30.0).torque.is_finite());
    }
}

/// A weak motor turns none of what is below its friction into a movement, so the player lifts it. It may never get steeper
/// than what keeps a rim calm, and changes nothing at a high strength.
#[test]
fn a_minimum_force_lifts_only_what_is_weak() {
    let torque = |strength: f64, least: f64, delay: f64, force: f64| {
        let tuning = Tuning { strength, least, delay, base: 5.0, ..TUNING };
        rim_at(tuning, 0.0).push(force, 30.0).torque
    };
    for side in [1.0, -1.0] {
        // 20% of 5 N m on top, and nothing without a force.
        let (plain, lifted) = (torque(0.2, 0.0, 0.008, side * 800.0), torque(0.2, 0.2, 0.008, side * 800.0));
        assert!((lifted - plain - side).abs() < 1e-9);
        // In the middle as steep as at 80%, or at 40% on a slow device.
        for (delay, steepest) in [(0.008, 0.8), (0.02, 0.4)] {
            let wanted = torque(steepest, 0.0, delay, side * 10.0);
            assert!((torque(0.2, 0.2, delay, side * 10.0) - wanted).abs() < 1e-9);
        }
        // A wheel that turns by 540 degrees is as calm as one of 900 only at 36% of its strength.
        let narrow = |strength: f64, least: f64| {
            rim_at(Tuning { strength, least, base: 5.0, half_range: 0.6 * 7.853_981_633_974_483, ..TUNING }, 0.0).push(side * 10.0, 30.0).torque
        };
        assert!((narrow(0.1, 0.2) - narrow(0.8 * 0.36, 0.0)).abs() < 1e-9 && narrow(0.3, 0.2) == narrow(0.3, 0.0));
        assert!(torque(0.8, 0.2, 0.008, side * 800.0) == torque(0.8, 0.0, 0.008, side * 800.0));
        assert!(torque(1.0, 0.2, 0.008, side * 800.0) == torque(1.0, 0.0, 0.008, side * 800.0));
        // Of a strong base it is never more than 1.5 N m.
        let strong = |least: f64| rim_at(Tuning { strength: 0.2, least, ..TUNING }, 0.0).push(side * 800.0, 30.0).torque;
        assert!((strong(0.2) - strong(0.0) - 1.5 * side).abs() < 1e-9);
    }
    assert!(torque(0.2, 0.2, 0.008, 0.0) == 0.0 && torque(0.0, 0.2, 0.008, 800.0) == 0.0);
    assert!(torque(0.2, f64::NAN, 0.008, 800.0) == torque(0.2, 0.0, 0.008, 800.0));
}
