use super::*;

fn risen(most: i32) -> Limiter {
    let mut limiter = Limiter::new(most);
    for _ in 0..RISE {
        limiter.next(0, 0, 0, true);
    }
    assert!(limiter.phase() == Phase::On);
    limiter
}

#[test]
fn it_rises_and_falls_in_its_time() {
    let mut limiter = Limiter::new(5000);
    assert!(limiter.phase() == Phase::Off);
    for i in 1..=RISE {
        let given = limiter.next(9000, 9000, 0, true);
        assert!(given <= 5000 * i / RISE);
        assert!(limiter.phase() == if i < RISE { Phase::Rising } else { Phase::On });
    }
    assert!(limiter.next(9000, 9000, 0, true) == 5000);
    for i in 1..=FALL {
        assert!(limiter.next(9000, 9000, 0, false) <= 5000 - 5000 * i / FALL);
        assert!(limiter.phase() == if i < FALL { Phase::Falling } else { Phase::Off });
    }
    assert!(limiter.next(9000, 9000, 0, false) == 0);
}

#[test]
fn a_permission_that_returns_goes_on_from_there() {
    let mut limiter = risen(5000);
    for _ in 0..FALL / 2 {
        limiter.next(5000, 5000, 0, false);
    }
    assert!(limiter.phase() == Phase::Falling);
    let before = limiter.next(5000, 5000, 0, true);
    assert!(limiter.phase() == Phase::Rising && before > 2000 && before < 3000);
}

#[test]
fn every_push_fades_on_a_fast_rim() {
    for (rate, given) in [(0, 4000), (900, 4000), (1050, 2000), (1200, 0), (3000, 0), (i32::MAX, 0)] {
        for (wanted, rate) in [(4000, rate), (-4000, rate), (4000, -rate), (-4000, -rate)] {
            let mut limiter = risen(5000);
            let mut last = 0;
            for _ in 0..20 {
                last = limiter.next(wanted, wanted, rate, true);
            }
            assert!(last == given * wanted.signum());
        }
    }
}

#[test]
fn a_rim_that_runs_from_its_push_locks_it() {
    for side in [1, -1] {
        let mut limiter = risen(5000);
        for _ in 0..PATIENCE - 1 {
            limiter.next(-3000 * side, -3000 * side, 1100 * side, true);
        }
        assert!(limiter.phase() == Phase::On);
        limiter.next(-3000 * side, -3000 * side, 1100 * side, true);
        assert!(limiter.phase() == Phase::Locked);
        // Not before it has let go.
        limiter.unlock();
        assert!(limiter.phase() == Phase::Locked);
        for _ in 0..FALL {
            limiter.next(-3000 * side, -3000 * side, 0, true);
        }
        assert!(limiter.next(-3000 * side, -3000 * side, 0, true) == 0 && limiter.phase() == Phase::Locked);
        limiter.unlock();
        assert!(limiter.next(-3000 * side, -3000 * side, 0, true).abs() <= 5000 / RISE && limiter.phase() == Phase::Rising);
    }
}

#[test]
fn it_stays_open_for_what_a_right_wheel_does() {
    // With the push, against it but slower, against next to nothing, and with a break in it.
    let orders: [&dyn Fn(i32) -> (i32, i32); 4] = [
        &|_| (3000, 2000),
        &|_| (-3000, RUNAWAY),
        &|_| (1 - TELLING, 2000),
        &|i| (-3000, if i % PATIENCE == 0 { 0 } else { 1200 }),
    ];
    for order in orders {
        let mut limiter = risen(5000);
        for i in 0..1000 {
            let (wanted, rate) = order(i);
            limiter.next(wanted, wanted, rate, true);
        }
        assert!(limiter.phase() == Phase::On);
    }
}

#[test]
fn damping_tells_nothing() {
    let mut limiter = risen(5000);
    for _ in 0..1000 {
        limiter.next(-3000, 0, 1100, true);
    }
    assert!(limiter.phase() == Phase::On);
}

/// The three promises, for orders that mean nothing.
#[test]
fn nothing_gets_past_it() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) as i32
    };
    for most in [0, 1, 7, 500, 5000, 13_000, STRONGEST, i32::MAX, -5] {
        let mut limiter = Limiter::new(most);
        let most = most.clamp(0, STRONGEST);
        let (mut before, mut waited, mut is_allowed) = (0, FALL, false);
        for _ in 0..1_200_000 {
            let word = random();
            if word % 300 == 0 {
                is_allowed = !is_allowed;
            }
            if word % 1000 == 1 {
                limiter.unlock();
            }
            let wanted = if word & 1 == 0 { random() } else { random() % 20_000 };
            let rate = if word & 2 == 0 { random() } else { random() % 1500 };
            let given = limiter.next(wanted, random(), rate, is_allowed);
            waited = if is_allowed { 0 } else { waited + 1 };
            assert!(given.abs() <= most);
            assert!((given - before).abs() <= most / 8 + 1);
            assert!(waited < FALL || given == 0);
            before = given;
        }
    }
}
