//! The own car and the others, as the players have them against the server.

use guest::Counts;

use super::*;

fn far(a: math::Vec3, b: math::Vec3) -> f64 {
    (a - b).length()
}

/// How far the own car was from where the server had it when it got to the same tick, at the most over this time.
fn watch(net: &mut Net, time: u64) -> f64 {
    let count = net.seats.len();
    let mut past: Vec<Vec<(u64, math::Vec3)>> = vec![Vec::new(); count];
    let mut worst = 0.0_f64;
    for _ in 0..time {
        net.pass();
        for seat in 0..count {
            let guest = net.guest(seat);
            if guest.has_car() {
                past[seat].push((guest.tick(), guest.own().body.position));
            }
            let Some(truth) = net.host.state(guest.place()) else { continue };
            if let Some((_, at)) = past[seat].iter().rev().find(|(tick, _)| *tick == net.host.tick()) {
                worst = worst.max(far(*at, truth.chassis.position));
            }
        }
    }
    worst
}

/// Alone on the road, and with all inputs in time, both agree to the last bit.
#[test]
fn the_own_car_is_never_corrected() {
    for weather in [CALM, Weather { jitter: 15_000, twice: 100, ..CALM }, Weather { delay: 75_000, ..CALM }] {
        let mut net = Net::new(settings());
        net.join("Anna", weather);
        net.run_until(2000, |net| net.drives(0));
        net.run(300);
        net.host.take_counts();
        let exacts = net.exacts;
        let worst = watch(&mut net, 20 * SECOND);
        // A hash is enough as long as both agree.
        assert!(net.exacts == exacts, "{} exact states", net.exacts - exacts);
        let Counts { news, corrections, .. } = net.guest(0).counts();
        assert!(corrections == 0 && worst == 0.0, "{corrections} of {news}, {worst} m");
        // 31 times a second.
        assert!(news > 590 && net.host.take_counts().late == 0);
        assert!(net.went(0) > 0.015, "it stands");
    }
}

/// Packets get lost, and some inputs come too late. The car keeps its last input then, so it is hardly off.
#[test]
fn a_rough_line_moves_the_own_car_a_little() {
    let mut net = Net::new(settings());
    net.join("Anna", Weather { lost: 150, ..ROUGH });
    net.run_until(3000, |net| net.drives(0));
    let worst = watch(&mut net, 30 * SECOND);
    let counts = net.guest(0).counts();
    assert!(net.host.take_counts().late > 0 && counts.corrections > 0);
    assert!(counts.largest < 0.3 && worst < 0.3, "{} {worst}", counts.largest);
}

/// Two drive round one after the other. Each sees the other where the server has it, although all news are old.
#[test]
fn others_are_where_the_server_has_them() {
    for (weather, limit) in [(CALM, 0.03), (ROUGH, 0.15)] {
        let mut net = Net::new(settings());
        net.join("Anna", weather);
        net.run(4 * SECOND);
        net.join("Berta", weather);
        net.run_until(3000, |net| net.drives(1));
        net.run(3 * SECOND);
        let mut past: Vec<(u64, math::Vec3)> = Vec::new();
        let mut off = Vec::new();
        for _ in 0..15 * SECOND {
            net.pass();
            past.push((net.guest(0).tick(), net.other(0, 1).unwrap().snapshot.body.position));
            let truth = net.host.state(net.guest(1).place()).unwrap().chassis.position;
            if let Some((_, at)) = past.iter().rev().take(400).find(|(tick, _)| *tick == net.host.tick()) {
                off.push(far(*at, truth));
            }
        }
        off.sort_by(f64::total_cmp);
        assert!(off.len() > 14_000);
        let most = off[off.len() * 99 / 100];
        assert!(most < limit, "{most} m");
    }
}

/// The car jumps back once, and drives on with a new epoch and its gears in order.
#[test]
fn being_put_back_goes_there_and_back() {
    let mut net = Net::new(settings());
    net.join("Anna", ROUGH);
    net.run_until(2000, |net| net.drives(0));
    net.run(12 * SECOND);
    let (epoch, before) = (net.player(0).unwrap().epoch, net.guest(0).own().body.position);
    net.seats[0].guest.put_back();
    let took = net.run_until(500, |net| net.player(0).unwrap().epoch != epoch);
    assert!(took <= 80);
    net.run_until(200, |net| net.guest(0).own().body.velocity.length() < 2.0 && net.drives(0));
    assert!(net.player(0).unwrap().epoch == epoch + 1);
    assert!(far(net.guest(0).own().body.position, before) < 30.0);
    let corrections = net.guest(0).counts().corrections;
    net.run(5 * SECOND);
    // Once more would be another epoch.
    assert!(net.player(0).unwrap().epoch == epoch + 1 && net.guest(0).own().gear > 1);
    assert!(net.guest(0).counts().corrections <= corrections + 40);
    // From where it stood before anybody drove, it is the start.
    net.seats[0].guest.restart();
    net.run(SECOND);
    let start = net.world.track.info().start;
    assert!(net.player(0).unwrap().epoch == epoch + 2 && far(net.guest(0).own().body.position, start) < 8.0);
}

#[test]
fn a_calm_put_back_needs_no_correction() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(10 * SECOND);
    for _ in 0..5 {
        net.seats[0].guest.put_back();
        net.run(2 * SECOND);
    }
    assert!(net.player(0).unwrap().epoch == 6 && net.guest(0).counts().corrections == 0);
}

/// The server brings it within the limits, and both drive the same car then.
#[test]
fn a_setup_is_fitted_and_puts_the_car_at_the_start() {
    let mut net = Net::new(settings());
    let wild: Values = [Some(1e9), None, Some(-5.0), None, None, None, Some(0.9), Some(1e300)];
    net.join_with("Anna", CALM, home(0), wild);
    net.join("Berta", CALM);
    net.run_until(2000, |net| net.drives(0) && net.drives(1));
    let fitted = |net: &Net, seat: usize| net.player(seat).unwrap().setup;
    assert!(fitted(&net, 0) != wild && fitted(&net, 0) != [None; 8] && fitted(&net, 1) == [None; 8]);
    net.run(8 * SECOND);
    let garage = net.world.garage.clone();
    let steady = garage.presets()[1].values;
    let epoch = net.player(1).unwrap().epoch;
    net.seats[1].guest.change_setup(steady);
    net.run(SECOND);
    assert!(fitted(&net, 1) == steady && net.player(1).unwrap().epoch == epoch + 1);
    let before = net.guest(1).counts().corrections;
    net.run(8 * SECOND);
    assert!(net.player(1).unwrap().epoch == epoch + 1 && net.player(1).unwrap().setup_number == 1);
    for seat in 0..2 {
        assert!(sim::info(net.guest(0).car(seat)) == sim::info(&net.host.cars[seat]));
        assert!(sim::info(net.guest(1).car(seat)) == sim::info(&net.host.cars[seat]));
    }
    // They may still be near each other, but the one alone at the end was never off by much.
    assert!(net.guest(1).counts().corrections - before < 300 && net.guest(1).counts().largest < 0.05);
}

/// A car that others drive into where it is put would throw them off the road.
#[test]
fn a_car_among_others_is_touched_only_once_it_is_clear() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.join("Berta", CALM);
    // Both stand at the start, in each other.
    net.run_until(2000, |net| net.drives(0) && net.drives(1));
    let own = |net: &Net, seat: usize| net.guest(seat).own().body;
    assert!(far(own(&net, 0).position, own(&net, 1).position) < 1.0);
    assert!(net.player(0).unwrap().is_apart && net.player(1).unwrap().is_apart);
    assert!(net.other(0, 1).unwrap().visibility < 0.3);
    net.seats[0].hands.speed = 30.0;
    net.seats[1].hands.speed = 8.0;
    net.run(10 * SECOND);
    assert!(!net.player(0).unwrap().is_apart && !net.player(1).unwrap().is_apart);
    assert!(net.other(0, 1).unwrap().visibility == 1.0);
}

/// One drives into the other from behind. Both games and the server tell the same story.
#[test]
fn contact_is_the_same_for_all() {
    let mut net = Net::new(settings());
    for name in ["Anna", "Berta"] {
        net.join(name, ROUGH);
        let seat = net.seats.len() - 1;
        (net.seats[seat].hands.speed, net.seats[seat].hands.aside) = (12.0, 0.0);
        net.run(4 * SECOND);
    }
    net.run_until(3000, |net| net.drives(1) && !net.player(1).unwrap().is_apart);
    net.seats[1].hands.speed = 16.0;
    let gap = |net: &Net| {
        let at = |seat: usize| net.host.state(net.guest(seat).place()).unwrap().chassis.position;
        far(at(0), at(1))
    };
    net.run_until(30 * SECOND, |net| gap(net) < 4.2);
    let worst = watch(&mut net, 5 * SECOND);
    assert!(gap(&net) > 3.0, "one drove through the other");
    assert!(worst < 0.3, "{worst}");
}

/// Without contact they drive through each other.
#[test]
fn without_contact_nobody_is_touched() {
    let mut net = Net::new(Settings { has_contact: false, ..settings() });
    for (name, speed) in [("Anna", 10.0), ("Berta", 16.0)] {
        net.join(name, CALM);
        let seat = net.seats.len() - 1;
        (net.seats[seat].hands.speed, net.seats[seat].hands.aside) = (speed, 0.0);
        net.run(3 * SECOND);
    }
    net.run(12 * SECOND);
    for seat in 0..2 {
        assert!(net.guest(seat).counts().corrections == 0);
    }
}

/// The car keeps its last input for 250 ms, and then is hands off. Everything fits again within a second.
#[test]
fn a_gap_heals_within_a_second() {
    let mut net = Net::new(Settings { has_contact: false, ..settings() });
    net.join("Anna", CALM);
    net.run(4 * SECOND);
    net.join("Berta", CALM);
    net.run(8 * SECOND);
    net.seats[0].is_cut = true;
    net.run(500);
    let taken = net.player(0).unwrap().inbox.last();
    assert!(taken.throttle == 0.0 && taken.brake == 0.0 && taken.steering == 0.0);
    assert!(net.other(0, 1).unwrap().visibility < 0.8);
    net.seats[0].is_cut = false;
    net.run(SECOND);
    let corrections = net.guest(0).counts().corrections;
    assert!(corrections > 0);
    let worst = watch(&mut net, 3 * SECOND);
    assert!(net.guest(0).counts().corrections == corrections);
    // What is left of the smooth way back in the picture.
    assert!(worst < 1e-6);
    assert!(net.other(0, 1).unwrap().visibility > 0.9);
}

/// The player's computer stands still for a while, or the server's.
#[test]
fn a_computer_that_stands_still_catches_up() {
    for (time, is_server) in [(200, false), (1500, false), (300, true), (1800, true)] {
        let mut net = Net::new(settings());
        net.join("Anna", CALM);
        net.run(6 * SECOND);
        if is_server {
            net.is_frozen = true;
        } else {
            net.seats[0].is_frozen = true;
        }
        net.run(time);
        (net.is_frozen, net.seats[0].is_frozen) = (false, false);
        let corrections = net.guest(0).counts().corrections;
        net.run(2 * SECOND);
        assert!(net.drives(0));
        if !is_server && time > 1000 {
            // It isn't shown anywhere until it is known where it is.
            assert!(net.guest(0).counts().corrections == corrections, "{} m", net.guest(0).counts().largest);
        }
        let stalled = net.has_note(|note| matches!(note, Note::Stalled { .. }));
        assert!(stalled == (is_server && time > 1000), "{time} {is_server}");
        // The clock runs back by 1%, so a server that stood still has its player far ahead for a while.
        net.host.take_counts();
        let worst = watch(&mut net, 3 * SECOND);
        assert!(worst < 0.01 && net.host.take_counts().late == 0, "{time} {is_server} {worst}");
    }
}

/// Laps are the server's. Both see the same times.
#[test]
fn laps_come_from_the_server() {
    let mut net = Net::new(settings());
    net.join("Anna", ROUGH);
    net.seats[0].hands.aside = 0.0;
    net.run_until(20 * SECOND, |net| net.is_timed(0));
    net.run_until(90 * SECOND, |net| net.player(0).unwrap().last.is_some());
    net.run(200);
    let (own, its) = (net.guest(0).laps(), net.player(0).unwrap());
    assert!(own.last == its.last && own.best == its.best && own.best.is_some());
    let ticks = its.best.unwrap();
    assert!(ticks > 20_000 && net.has_note(|note| matches!(note, Note::Lap { ticks: of, is_valid: true, .. } if *of == ticks)));
    // The clock on the screen runs with the own car, which is ahead.
    let (tb_types::Lap::Timed { ticks: shown, .. }, tb_types::Lap::Timed { ticks: real, .. }) = (own.lap, its.laps.lap) else {
        panic!("no lap");
    };
    assert!(shown - real == net.guest(0).tick() - net.host.tick());
}
