//! What a player wants besides driving, and what becomes of a car whose player isn't there.

use wire::Fate;

use super::*;

fn racing(settings: Settings, names: &[&str]) -> Net {
    let mut net = Net::new(settings);
    for name in names {
        net.join(name, CALM);
        net.run(2 * SECOND);
    }
    for seat in &mut net.seats {
        seat.guest.set_ready(true);
    }
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race);
    net
}

fn drive_off(net: &mut Net) {
    net.run_until(10 * SECOND, |net| net.host.tick() > net.host.go_at() + 3000);
}

/// The server has given up on the player, but the game may not know. It is back with the next packet.
fn is_heard_again_after(time: u64, is_mute: bool) {
    let mut net = racing(Settings { practice_minutes: 1, race_laps: 9, ..settings() }, &["Anna", "Berta"]);
    drive_off(&mut net);
    (net.seats[1].is_mute, net.seats[1].is_frozen) = (is_mute, !is_mute);
    net.run(time);
    assert!(net.stage(1) == Some(Stage::Away), "{time}");
    (net.seats[1].is_mute, net.seats[1].is_frozen) = (false, false);
    net.run_until(1500, |net| net.stage(1) == Some(Stage::Present) && net.drives(1));
    net.run(70 * SECOND);
    assert!(net.stage(1) == Some(Stage::Present) && net.drives(1) && net.went(1) > 0.01, "{time}");
    assert!(!net.has_note(|note| matches!(note, Note::Left { .. })));
}

#[test]
fn who_is_heard_again_is_present() {
    is_heard_again_after(5100, false);
}

#[test]
fn who_is_heard_again_a_little_later_is_present() {
    is_heard_again_after(5500, false);
}

#[test]
fn who_is_heard_again_after_long_is_present() {
    is_heard_again_after(9000, false);
}

#[test]
fn who_was_mute_is_present_again() {
    is_heard_again_after(6000, true);
}

/// Whether the connection ends or the player leaves: whoever has finished has finished.
fn the_winner_goes_before_the_results(says_so: bool) {
    let mut net = racing(Settings { practice_minutes: 1, race_laps: 1, ..settings() }, &["Anna", "Berta"]);
    net.seats[1].hands.speed = 8.0;
    let has_finished = |net: &Net| net.player(0).is_some_and(|player| matches!(player.fate, Fate::Finished { .. }));
    net.run_until(200 * SECOND, has_finished);
    if says_so {
        net.seats[0].guest.leave();
    } else {
        (net.seats[0].is_cut, net.seats[0].is_frozen) = (true, true);
    }
    net.run_until(100 * SECOND, |net| net.host.phase() == Phase::Results);
    let has_won = |note: &Note| match note {
        Note::Result { position: 1, name, laps: 1, ticks: Some(_), .. } => name == "Anna",
        _ => false,
    };
    assert!(net.has_note(has_won), "{says_so}");
    assert!(net.has_note(|note| matches!(note, Note::Result { position: 2, name, .. } if name == "Berta")));
    let board = net.host.board();
    assert!(board.players.iter().any(|entry| matches!(entry.fate, Fate::Finished { .. })) != says_so);
}

#[test]
fn the_winner_may_be_cut_off_before_the_results() {
    the_winner_goes_before_the_results(false);
}

#[test]
fn the_winner_may_leave_before_the_results() {
    the_winner_goes_before_the_results(true);
}

/// The second one is wanted before the first has been confirmed, and it is the one that counts.
#[test]
fn the_last_setup_counts() {
    let mut net = Net::new(settings());
    net.join("Anna", Weather { delay: 50_000, twice: 200, jitter: 40_000, ..CALM });
    net.run(3 * SECOND);
    let presets: Vec<Values> = net.world.garage.presets().iter().map(|preset| preset.values).collect();
    let mut epoch = net.player(0).unwrap().epoch;
    for gap in [1, 40, 100, 140, 200, 400] {
        net.seats[0].guest.change_setup(presets[1]);
        net.run(gap);
        net.seats[0].guest.change_setup([None; 8]);
        net.run(4 * SECOND);
        assert!(net.player(0).unwrap().setup == [None; 8], "{gap}");
        // Each puts the car at the start at most once.
        let now = net.player(0).unwrap().epoch;
        assert!(now == epoch + 1 || now == epoch + 2, "{gap}: {epoch} {now}");
        epoch = now;
    }
}

/// A packet with the setup before can take longer than one with the setup after it.
#[test]
fn an_old_setup_comes_too_late() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    let presets: Vec<Values> = net.world.garage.presets().iter().map(|preset| preset.values).collect();
    let (address, connection) = (net.seats[0].address, net.player(0).unwrap().connection);
    let wish = |net: &mut Net, number: u32, values: Values| {
        let epoch = net.player(0).unwrap().epoch;
        let mut blocks = [None; wire::BLOCKS];
        blocks[0] = Some([ControlInput::NONE; wire::BLOCK]);
        let inputs = wire::Inputs { first: 1 << 20, blocks };
        let wish = wire::Wish::Setup { number, values };
        let play = wire::Play { connection, epoch, board: 0, wants_exact: false, is_ready: false, wish, inputs };
        net.host.hear(net.now, address, &wire::ToServer::Play(play).write());
        net.run(5);
    };
    wish(&mut net, 2, presets[1]);
    let epoch = net.player(0).unwrap().epoch;
    assert!(net.player(0).unwrap().setup == presets[1]);
    wish(&mut net, 1, [None; 8]);
    assert!(net.player(0).unwrap().setup == presets[1] && net.player(0).unwrap().epoch == epoch);
}

/// The new server counts setups from the beginning.
#[test]
fn a_setup_survives_a_new_start_of_the_server() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    let presets: Vec<Values> = net.world.garage.presets().iter().map(|preset| preset.values).collect();
    for _ in 0..3 {
        net.seats[0].guest.change_setup(presets[1]);
        net.run(SECOND);
        net.seats[0].guest.change_setup([None; 8]);
        net.run(SECOND);
    }
    net.start_anew();
    net.run(5);
    net.seats[0].guest.change_setup(presets[1]);
    net.run(3 * SECOND);
    assert!(net.player(0).unwrap().setup == presets[1]);
    net.seats[0].guest.change_setup([None; 8]);
    net.run(SECOND);
    assert!(net.drives(0) && net.player(0).unwrap().setup == [None; 8]);
}

/// Twice to where it was on the road, and the third time to the start.
#[test]
fn a_car_that_faults_again_and_again_goes_to_the_start() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(12 * SECOND);
    let start = net.world.track.info().start;
    let far = |net: &Net| (net.host.states[0].chassis.position - start).length();
    assert!(far(&net) > 50.0);
    for number in 1..=3 {
        net.host.states[0].chassis.velocity.x = f64::NAN;
        net.run(3);
        assert!(net.host.states[0].chassis.position.is_finite());
        assert!((far(&net) > 50.0) == (number < 3), "{number}: {}", far(&net));
        net.run(SECOND);
    }
    assert!(net.notes.iter().filter(|note| matches!(note, Note::Fault { .. })).count() == 3);
    net.run(SECOND);
    assert!(net.drives(0) && net.guest(0).own().body.position.is_finite());
}

/// Putting back changes no tyres, as it doesn't alone. The start has new ones.
#[test]
fn worn_tyres_stay_worn() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(8 * SECOND);
    let wear = |net: &Net| net.host.states[0].treads[3].wear;
    let before = wear(&net);
    assert!(before > 0.0);
    net.seats[0].guest.put_back();
    net.run(200);
    assert!(net.player(0).unwrap().epoch == 2 && wear(&net) >= before);
    net.seats[0].guest.restart();
    net.run(200);
    assert!(net.player(0).unwrap().epoch == 3 && wear(&net) < before);
}

/// The server knows by itself that the game believes something else, and doesn't wait to be asked.
#[test]
fn a_gap_in_a_race_brings_the_exact_state() {
    let race = Settings { practice_minutes: 1, race_laps: 9, has_contact: false, ..settings() };
    let mut net = racing(race, &["Anna", "Berta"]);
    drive_off(&mut net);
    net.run(SECOND);
    let exacts = net.exacts;
    net.run(SECOND);
    assert!(net.exacts == exacts);
    net.seats[0].is_mute = true;
    net.host.take_counts();
    net.run_until(300, |net| net.host.counts.late > 0);
    // With the next news, for which it takes 32 ticks at most. To be asked for it would be impossible here.
    net.run(33);
    assert!(net.exacts > exacts);
}

/// Without contact there is none in a race either. The one behind drives through the one that stands on the grid.
#[test]
fn a_race_without_contact_has_none() {
    let race = Settings { practice_minutes: 1, race_laps: 9, has_contact: false, ..settings() };
    let mut net = racing(race, &["Anna", "Berta"]);
    net.seats[0].hands.speed = -1000.0;
    net.run(500);
    // The one in front stands beside the middle.
    net.seats[1].hands.aside = net.guest(0).own().place.unwrap().offset;
    let at = |net: &Net, seat: usize| net.host.state(net.place(seat)).unwrap().chassis.position;
    let before = at(&net, 0);
    let mut nearest = f64::INFINITY;
    for _ in 0..12 * SECOND {
        net.pass();
        nearest = nearest.min((at(&net, 0) - at(&net, 1)).length());
    }
    assert!((at(&net, 0) - before).length() < 0.01 && nearest < 2.5 && net.went(1) > 0.01, "{nearest}");
    assert!((0..2).all(|seat| net.guest(seat).counts().corrections == 0));
}

/// Shifts while the lights are on count neither on the server nor in the game.
#[test]
fn a_gear_that_is_wanted_too_early_stays_out() {
    let race = Settings { practice_minutes: 1, race_laps: 9, has_contact: false, ..settings() };
    let mut net = racing(race, &["Anna", "Berta"]);
    net.run_until(6 * SECOND, |net| net.host.tick() + 500 > net.host.go_at());
    let corrections = net.guest(0).counts().corrections;
    let exacts = net.exacts;
    net.seats[0].hands.ups += 1;
    // A game that shifted would be put right again soon, so it's looked at in every tick.
    for _ in 0..400 {
        net.pass();
        assert!(net.guest(0).own().gear == 1);
    }
    assert!(net.exacts == exacts);
    net.run(600);
    assert!(net.host.tick() > net.host.go_at());
    let gear = net.host.state(net.place(0)).unwrap().powertrain.gear;
    assert!(net.guest(0).own().gear == gear && net.guest(0).counts().corrections == corrections, "{gear}");
}

/// A few packets are much later than the rest. To wait for them would show the others further off.
#[test]
fn a_few_late_packets_dont_move_the_clock() {
    let mut ahead = Vec::new();
    for late in [0, 10] {
        let mut net = Net::new(settings());
        net.join("Anna", Weather { late, ..CALM });
        net.run(15 * SECOND);
        ahead.push(net.guest(0).tick() - net.host.tick());
    }
    assert!(ahead[1] <= ahead[0] + 10, "{ahead:?}");
}
