//! Qualifying between practice and the race: who may touch whom, which laps count, and what a lost connection costs.

use super::phases::{joined, make_ready};
use super::*;

fn qualifying() -> Settings {
    Settings { practice_minutes: 3, qualifying_minutes: 1, race_laps: 1, ..settings() }
}

/// Past a practice in which nobody did anything. Everybody has heard of it.
fn begun(names: &[&str]) -> Net {
    let mut net = joined(qualifying(), names);
    make_ready(&mut net);
    net.run_until(300, |net| net.host.phase() == Phase::Qualifying);
    net.run(300);
    net
}

/// Nobody works out where the others are any more, which takes most of the time.
fn look_away(net: &mut Net) {
    net.seats.iter_mut().for_each(|seat| seat.guest.watch(false));
}

fn best(net: &Net, seat: usize) -> Option<u64> {
    net.player(seat).and_then(|player| player.best)
}

fn grid(net: &mut Net) -> Vec<usize> {
    net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
    net.run(500);
    net.guest(0).standings().iter().map(|(place, _)| *place as usize).collect()
}

/// The quickest in practice is slow in qualifying, and that counts. "Ready" from practice doesn't end it at once.
#[test]
fn it_sets_the_grid_and_practice_does_not() {
    let mut net = joined(Settings { qualifying_minutes: 2, ..qualifying() }, &["Anna", "Berta", "Clara"]);
    look_away(&mut net);
    net.run_until(60 * SECOND, |net| best(net, 0).is_some());
    make_ready(&mut net);
    net.run_until(300, |net| net.host.phase() == Phase::Qualifying);
    assert!((0..3).all(|seat| best(&net, seat).is_none()));
    net.seats.iter_mut().for_each(|seat| seat.guest.watch(true));
    (net.seats[0].hands.speed, net.seats[1].hands.speed, net.seats[2].hands.speed) = (1.0, 18.0, 24.0);
    net.run(5 * SECOND);
    // Side by side and one through the other, but nobody is touched.
    assert!(net.host.phase() == Phase::Qualifying && net.guest(0).board().unwrap().has_qualifying);
    assert!((0..3).all(|seat| net.drives(seat) && net.player(seat).unwrap().is_apart && !net.player(seat).unwrap().is_ready));
    assert!((0..3).all(|seat| net.guest(seat).counts().largest < 0.01));
    look_away(&mut net);
    net.run_until(100 * SECOND, |net| best(net, 1).is_some() && best(net, 2).is_some());
    make_ready(&mut net);
    assert!(grid(&mut net) == [2, 1, 0]);
}

/// Who has begun a lap in time ends it. Who stands around isn't waited for, and what begins later counts for nothing.
#[test]
fn a_lap_that_has_begun_in_time_counts() {
    let mut net = begun(&["Anna", "Berta"]);
    net.seats[1].hands.speed = -1000.0;
    net.seats[0].hands.speed = 1.0;
    net.run(20 * SECOND);
    net.seats[0].hands.speed = 20.0;
    let ends = net.host.ends().unwrap();
    net.run_until(41 * SECOND, |net| net.host.tick() == ends);
    let since = net.player(0).unwrap().lap_since;
    assert!(net.is_timed(0) && since < ends && !net.is_timed(1));
    let before = best(&net, 0);
    let time = net.run_until(60 * SECOND, |net| net.host.phase() == Phase::Countdown);
    let last = net.player(0).unwrap().last.unwrap();
    assert!(time > SECOND && net.host.tick() == since + last.ticks);
    assert!(before.is_none() && best(&net, 0) == Some(last.ticks));
    assert!(grid(&mut net) == [0, 1]);
}

/// Somebody stops on their lap. The others don't wait for ever, and what they drive meanwhile counts for nothing.
#[test]
fn it_ends_at_last() {
    let mut net = begun(&["Anna", "Berta"]);
    look_away(&mut net);
    net.seats[1].hands.speed = 16.0;
    net.run_until(40 * SECOND, |net| net.is_timed(0));
    net.seats[0].hands.speed = -1000.0;
    let ends = net.host.ends().unwrap();
    net.run_until(60 * SECOND, |net| net.host.tick() == ends);
    net.run_until(70 * SECOND, |net| net.player(1).unwrap().lap_since > ends);
    let lap = best(&net, 1).unwrap();
    net.seats[1].hands.speed = 24.0;
    net.run_until(250 * SECOND, |net| net.host.phase() == Phase::Countdown);
    assert!(net.host.tick() == ends + 180 * SECOND);
    assert!(best(&net, 1) == Some(lap) && net.player(1).unwrap().last.unwrap().ticks < lap);
}

/// All are ready while Anna is about to end her lap.
#[test]
fn the_countdown_fixes_the_times() {
    let mut net = begun(&["Anna", "Berta"]);
    net.seats[1].hands.speed = 1.0;
    let length = net.world.track.info().length;
    let is_near_the_line = |net: &Net| net.player(0).unwrap().snapshot.place.is_some_and(|place| place.distance > 0.9 * length);
    net.run_until(50 * SECOND, |net| net.is_timed(0) && is_near_the_line(net));
    make_ready(&mut net);
    net.run_until(300, |net| net.host.phase() == Phase::Countdown);
    net.run_until(9 * SECOND, |net| net.has_note(|note| matches!(note, Note::Lap { .. })));
    assert!(net.host.phase() == Phase::Countdown && best(&net, 0).is_none() && net.player(0).unwrap().last.is_some());
    assert!(!net.has_note(|note| matches!(note, Note::Lap { is_valid: true, .. })));
}

/// The lap waits for whoever comes back before the race, with the setup that it was driven with. Who leaves has none.
#[test]
fn a_lost_connection_does_not_cost_the_lap() {
    let mut net = begun(&["Anna", "Berta", "Clara"]);
    (net.seats[0].hands.speed, net.seats[2].hands.speed) = (1.0, 1.0);
    net.run_until(55 * SECOND, |net| best(net, 1).is_some());
    let lap = best(&net, 1);
    net.seats[1].is_cut = true;
    net.run(7 * SECOND);
    assert!(net.host.player_count() == 2);
    net.seats[1].is_cut = false;
    net.run_until(5 * SECOND, |net| net.drives(1) && net.host.player_count() == 3);
    assert!(net.host.phase() == Phase::Qualifying && best(&net, 1) == lap);
    // Only once.
    assert!(net.host.kept.is_empty());
    net.seats[2].guest.leave();
    net.run(300);
    assert!(net.host.kept.is_empty());
    let late = net.join("Dora", CALM);
    net.run(SECOND);
    assert!(net.drives(late) && best(&net, late).is_none() && net.player(late).unwrap().is_apart);
    make_ready(&mut net);
    assert!(grid(&mut net)[0] == net.place(1));
}

#[test]
fn too_few_are_back_in_practice() {
    let mut net = begun(&["Anna", "Berta"]);
    net.seats[1].guest.leave();
    net.run(300);
    assert!(net.host.phase() == Phase::Practice && net.drives(0));
}
