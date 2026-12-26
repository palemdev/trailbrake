//! Practice, countdown, race and results, and what becomes of who is away or watches.

use wire::Fate;

use super::*;

/// One lap of the oval takes about 25 s from a standing start.
fn racing() -> Settings {
    Settings { practice_minutes: 1, race_laps: 1, ..settings() }
}

/// So many players, one after the other so that they don't stand in each other. Only the first two see the others.
fn joined(settings: Settings, names: &[&str]) -> Net {
    let mut net = Net::new(settings);
    for name in names {
        let seat = net.join(name, CALM);
        net.seats[seat].guest.watch(seat < 2);
        net.run(2 * SECOND);
    }
    net
}

fn make_ready(net: &mut Net) {
    for seat in &mut net.seats {
        seat.guest.set_ready(true);
    }
}

/// In the race, a moment after the lights have gone out.
fn started(settings: Settings, names: &[&str]) -> Net {
    let mut net = joined(settings, names);
    make_ready(&mut net);
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race && net.host.tick() > net.host.go_at() + 500);
    net
}

fn fate(net: &Net, seat: usize) -> Option<Fate> {
    net.player(seat).map(|player| player.fate)
}

/// From an empty server to the next practice.
#[test]
fn a_whole_race() {
    let mut net = joined(racing(), &["Anna", "Berta", "Clara"]);
    assert!(net.host.phase() == Phase::Practice);
    make_ready(&mut net);
    net.run(100);
    assert!(net.host.phase() == Phase::Countdown);
    let ends = net.guest(0).board().unwrap().ends.unwrap();
    assert!(net.run_until(11 * SECOND, |net| net.host.phase() == Phase::Race) > 9 * SECOND);
    assert!(net.host.tick() == ends);
    net.run(500);
    // On the grid by their numbers, since nobody has a lap, and on the brakes, whatever they do.
    for seat in 0..3 {
        assert!(net.drives(seat) && net.went(seat) < 1e-4 && fate(&net, seat) == Some(Fate::Racing));
    }
    let order: Vec<u8> = net.guest(0).standings().iter().map(|(place, _)| *place).collect();
    assert!(order == [0, 1, 2]);
    // The own car starts in the tick in which the lights go out, and the server agrees.
    let go_at = net.guest(0).board().unwrap().go_at;
    assert!(go_at == net.host.go_at());
    net.run_until(6 * SECOND, |net| net.guest(0).tick() == go_at);
    assert!(net.went(0) < 1e-4);
    let before: Vec<u64> = (0..3).map(|seat| net.guest(seat).counts().corrections).collect();
    net.run(150);
    assert!((0..3).all(|seat| net.went(seat) > 1e-4));
    // Clara is alone at the back, but for the tow of those ahead.
    assert!(net.guest(0).counts().largest < 0.1 && net.guest(0).counts().corrections < before[0] + 10);
    net.run_until(80 * SECOND, |net| net.host.phase() == Phase::Results);
    for seat in 0..3 {
        assert!(matches!(fate(&net, seat), Some(Fate::Finished { laps: 1, .. })));
    }
    let results = net.notes.iter().filter(|note| matches!(note, Note::Result { ticks: Some(_), laps: 1, .. })).count();
    assert!(results == 3);
    // Everybody drives on, and nothing jumps.
    assert!((0..3).all(|seat| net.drives(seat)));
    let epochs: Vec<u32> = (0..3).map(|seat| net.player(seat).unwrap().epoch).collect();
    net.run(10 * SECOND);
    assert!((0..3).all(|seat| net.player(seat).unwrap().epoch == epochs[seat] && net.went(seat) > 0.01));
    assert!(net.guest(1).standings().len() == 3 && fate(&net, 0).is_some_and(|fate| fate != Fate::None));
    assert!(net.run_until(21 * SECOND, |net| net.host.phase() == Phase::Practice) > 19 * SECOND);
    net.run(300);
    assert!((0..3).all(|seat| fate(&net, seat) == Some(Fate::None) && net.drives(seat)));
    assert!(net.player(0).unwrap().best.is_none() && !net.player(0).unwrap().is_ready);
}

/// The time counts, and one alone has no race.
#[test]
fn practice_ends_by_time_once_two_are_there() {
    let mut net = joined(racing(), &["Anna"]);
    net.seats[0].guest.set_ready(true);
    net.run(62 * SECOND);
    assert!(net.host.phase() == Phase::Practice);
    net.join("Berta", CALM);
    net.run(300);
    assert!(net.host.phase() == Phase::Countdown);
}

#[test]
fn practice_without_end_has_no_race() {
    let mut net = joined(settings(), &["Anna", "Berta"]);
    make_ready(&mut net);
    net.run(3 * SECOND);
    assert!(net.host.phase() == Phase::Practice && net.guest(0).board().unwrap().ends.is_none());
}

/// One who isn't ready holds it up, and one who has just joined and has no car doesn't.
#[test]
fn all_have_to_be_ready() {
    let mut net = joined(racing(), &["Anna", "Berta", "Clara"]);
    net.seats[0].guest.set_ready(true);
    net.seats[1].guest.set_ready(true);
    net.run(2 * SECOND);
    assert!(net.host.phase() == Phase::Practice);
    net.seats[2].guest.leave();
    net.run(50);
    assert!(net.host.phase() == Phase::Countdown);
}

#[test]
fn a_countdown_needs_two() {
    let mut net = joined(racing(), &["Anna", "Berta"]);
    make_ready(&mut net);
    net.run_until(100, |net| net.host.phase() == Phase::Countdown);
    net.run(5 * SECOND);
    net.seats[1].guest.leave();
    net.run(50);
    assert!(net.host.phase() == Phase::Practice);
    // And both leave in the same tick.
    net.join("Clara", CALM);
    net.run(300);
    make_ready(&mut net);
    net.run_until(300, |net| net.host.phase() == Phase::Countdown);
    net.seats[0].guest.leave();
    net.seats[2].guest.leave();
    net.run(50);
    assert!(net.host.phase() == Phase::Empty);
}

/// Setups are fixed from the countdown on. The wish waits for the next practice.
#[test]
fn a_setup_waits_for_practice() {
    let mut net = joined(racing(), &["Anna", "Berta"]);
    let steady = net.world.garage.presets()[1].values;
    make_ready(&mut net);
    net.run(100);
    net.seats[0].guest.change_setup(steady);
    let car = |net: &Net| net.player(0).unwrap().setup;
    net.run_until(100 * SECOND, |net| net.host.phase() == Phase::Results);
    assert!(car(&net) == [None; 8]);
    net.run_until(31 * SECOND, |net| net.host.phase() == Phase::Practice);
    net.run(300);
    assert!(car(&net) == steady);
}

/// In the countdown one still gets a place on the grid, and in the race one watches until the next practice.
#[test]
fn late_ones_race_or_watch() {
    let mut net = joined(racing(), &["Anna", "Berta"]);
    make_ready(&mut net);
    net.run(5 * SECOND);
    assert!(net.host.phase() == Phase::Countdown);
    net.join("Clara", CALM);
    net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
    assert!(fate(&net, 2) == Some(Fate::Racing));
    net.join("Dora", CALM);
    net.run(SECOND);
    assert!(net.stage(3) == Some(Stage::Watching) && fate(&net, 3) == Some(Fate::None));
    assert!(net.is_online(3) && !net.guest(3).has_car() && net.guest(3).others().count() == 3);
    assert!(net.guest(3).standings().len() == 3 && net.guest(0).others().count() == 2);
    // Somebody comes for the results.
    net.run_until(80 * SECOND, |net| net.host.phase() == Phase::Results);
    net.join("Emma", CALM);
    net.run(SECOND);
    assert!(net.stage(4) == Some(Stage::Watching));
    net.run_until(31 * SECOND, |net| net.host.phase() == Phase::Practice);
    net.run(300);
    assert!((0..5).all(|seat| net.stage(seat) == Some(Stage::Present) && net.drives(seat)));
}

/// The fastest in practice stands in front. Who has no time stands behind them.
#[test]
fn the_grid_goes_by_the_best_laps() {
    let mut net = joined(Settings { practice_minutes: 3, ..racing() }, &["Anna", "Berta", "Clara"]);
    net.seats[0].hands.speed = 1.0;
    (net.seats[1].hands.speed, net.seats[2].hands.speed) = (17.0, 24.0);
    // The two don't touch each other on their way round.
    (net.seats[1].hands.aside, net.seats[2].hands.aside) = (2.5, -1.5);
    net.run_until(170 * SECOND, |net| net.player(1).unwrap().best.is_some() && net.player(2).unwrap().best.is_some());
    make_ready(&mut net);
    net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
    net.run(500);
    let order: Vec<usize> = net.guest(0).standings().iter().map(|(place, _)| *place as usize).collect();
    assert!(order == [2, 1, 0]);
}

/// The place, the laps and the progress are kept for a minute, and the car is off the road.
#[test]
fn who_is_away_comes_back_into_the_race() {
    let mut net = started(Settings { race_laps: 3, ..racing() }, &["Anna", "Berta"]);
    net.run(10 * SECOND);
    let progress = |net: &Net| {
        let running = net.host.running.as_ref().unwrap();
        running.field().runners()[net.guest(1).place()].progress().metres()
    };
    net.seats[1].is_cut = true;
    net.run(5100);
    assert!(net.stage(1) == Some(Stage::Away) && net.guest(0).others().count() == 0);
    let before = progress(&net);
    net.run(30 * SECOND);
    assert!(net.stage(1) == Some(Stage::Away) && progress(&net) == before && fate(&net, 1) == Some(Fate::Racing));
    net.seats[1].is_cut = false;
    net.run_until(1000, |net| net.drives(1));
    assert!(net.stage(1) == Some(Stage::Present) && net.has_note(|note| matches!(note, Note::CameBack { .. })));
    assert!((progress(&net) - before).abs() < 30.0);
    net.run(5 * SECOND);
    assert!(net.went(1) > 0.01 && net.guest(0).others().count() == 1);
    // An away place counts as taken, so somebody new has another one.
    assert!(net.host.player_count() == 2);
}

#[test]
fn who_stays_away_is_out() {
    let mut net = started(Settings { race_laps: 9, ..racing() }, &["Anna", "Berta"]);
    net.seats[1].is_cut = true;
    net.seats[1].is_frozen = true;
    net.run(64 * SECOND);
    assert!(net.stage(1) == Some(Stage::Away) && net.host.phase() == Phase::Race);
    net.run(2 * SECOND);
    assert!(net.host.player_count() == 1);
    // The one who is left drives on.
    net.run(5 * SECOND);
    assert!(net.host.phase() == Phase::Race && net.guest(0).standings().len() == 1 && net.drives(0));
    // Somebody new gets the free place and isn't taken for who was there.
    net.join("Clara", CALM);
    net.run(SECOND);
    assert!(net.guest(2).place() == 1 && net.stage(2) == Some(Stage::Watching));
    assert!(net.guest(0).standings().len() == 1 && fate(&net, 2) == Some(Fate::None) && !net.guest(2).has_car());
}

/// The race goes on until their time is over, and then nobody is left.
#[test]
fn all_can_be_away() {
    let mut net = started(Settings { race_laps: 9, ..racing() }, &["Anna", "Berta"]);
    for seat in &mut net.seats {
        (seat.is_cut, seat.is_frozen) = (true, true);
    }
    net.run(64 * SECOND);
    assert!(net.host.phase() == Phase::Race && net.host.player_count() == 2);
    net.run(2 * SECOND);
    assert!(net.host.phase() == Phase::Empty && net.host.player_count() == 0);
}

/// All are gone, but somebody watched.
#[test]
fn who_watched_alone_gets_to_drive() {
    let mut net = started(Settings { race_laps: 9, ..racing() }, &["Anna", "Berta"]);
    net.join("Clara", CALM);
    net.run(SECOND);
    assert!(net.stage(2) == Some(Stage::Watching));
    net.seats[0].guest.leave();
    net.run(SECOND);
    assert!(net.host.phase() == Phase::Race);
    net.seats[1].guest.leave();
    net.run(300);
    assert!(net.host.phase() == Phase::Practice && net.drives(2));
}

/// In a race it is the race's own rule. The gears stay in order, although the counts go on from where they were.
#[test]
fn being_put_back_in_a_race() {
    let mut net = started(Settings { race_laps: 9, ..racing() }, &["Anna", "Berta"]);
    net.run(8 * SECOND);
    let epoch = net.player(0).unwrap().epoch;
    assert!(net.guest(0).own().gear > 1);
    net.seats[0].guest.put_back();
    net.run(400);
    assert!(net.player(0).unwrap().epoch == epoch + 1 && net.drives(0) && net.guest(0).own().gear == 1);
    let corrections = net.guest(0).counts().corrections;
    net.run(4 * SECOND);
    assert!(net.player(0).unwrap().epoch == epoch + 1 && net.guest(0).own().gear > 1 && net.went(0) > 0.01);
    assert!(net.guest(0).counts().largest < 0.3 && net.guest(0).counts().corrections < corrections + 130);
}

/// Nobody drives, so after 5 minutes for the lap it is over.
#[test]
fn a_race_ends_at_last() {
    let mut net = joined(racing(), &["Anna", "Berta"]);
    for seat in &mut net.seats {
        seat.hands.speed = -1000.0;
        seat.guest.watch(false);
    }
    make_ready(&mut net);
    net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
    let time = net.run_until(310 * SECOND, |net| net.host.phase() == Phase::Results);
    assert!(time == 300 * SECOND);
    assert!(net.has_note(|note| matches!(note, Note::Result { ticks: None, laps: 0, .. })));
}

/// The first one is home, and the others get another 60 s and the time for the results.
#[test]
fn the_slow_ones_get_a_minute() {
    let mut net = started(racing(), &["Anna", "Berta"]);
    net.seats[1].hands.speed = 1.0;
    net.run_until(80 * SECOND, |net| matches!(fate(net, 0), Some(Fate::Finished { .. })));
    let time = net.run_until(70 * SECOND, |net| net.host.phase() == Phase::Results);
    assert!(time > 59 * SECOND && time < 66 * SECOND, "{time}");
    assert!(net.has_note(|note| matches!(note, Note::Result { ticks: None, position: 2, .. })));
}

/// With the computer's drivers on the places that nobody has.
fn mixed(settings: Settings, names: &[&str]) -> Net {
    let mut net = Net::with_opponents(settings);
    for name in names {
        net.join(name, CALM);
        net.run(2 * SECOND);
    }
    net
}

fn computers(net: &Net) -> Vec<usize> {
    let players = net.host.players.iter().enumerate();
    players.filter(|(_, player)| player.as_ref().is_some_and(|player| player.is_computer)).map(|(place, _)| place).collect()
}

/// From one player's "Ready" to the next practice. The computer's drivers are there only for the race.
#[test]
fn one_player_races_the_computer() {
    let mut net = mixed(Settings { most_players: 5, ..racing() }, &["Anna"]);
    assert!(computers(&net).is_empty() && net.host.phase() == Phase::Practice);
    make_ready(&mut net);
    net.run(100);
    assert!(net.host.phase() == Phase::Countdown && computers(&net).is_empty());
    net.run_until(11 * SECOND, |net| net.host.phase() == Phase::Race);
    net.run(500);
    assert!(computers(&net) == [1, 2, 3, 4] && net.host.player_count() == 1);
    // The player stands in front, and sees them, with names of their own.
    assert!(net.guest(0).standings().first().is_some_and(|(place, _)| *place == 0));
    assert!(net.guest(0).standings().len() == 5 && net.guest(0).others().count() == 4);
    let name = |net: &Net, place: usize| net.guest(0).board().unwrap().player(place).unwrap().name.clone();
    assert!(name(&net, 1) == "Computer 1" && name(&net, 4) == "Computer 4");
    net.run_until(6 * SECOND, |net| net.host.tick() > net.host.go_at());
    net.run(10 * SECOND);
    let metres = |net: &Net, place: usize| net.host.running.as_ref().unwrap().field().runners()[place].progress().metres();
    assert!((1..5).all(|place| metres(&net, place) > 50.0));
    // Nothing is ever heard of them, and still they aren't away. Others hear what they do.
    assert!((1..5).all(|place| net.guest(0).board().unwrap().player(place).unwrap().stage == Stage::Present));
    assert!((1..5).any(|place| net.host.inputs[place].throttle + net.host.inputs[place].brake > 0.0));
    // The game has them where the server has them.
    for other in net.guest(0).others() {
        let there = net.host.state(other.place).unwrap().chassis.position;
        assert!((other.snapshot.body.position - there).length() < 5.0);
    }
    net.run_until(120 * SECOND, |net| net.host.phase() == Phase::Results);
    assert!(net.notes.iter().filter(|note| matches!(note, Note::Result { .. })).count() == 5);
    assert!(net.has_note(|note| matches!(note, Note::Result { name, ticks: Some(_), .. } if name.starts_with("Computer"))));
    assert!(!net.has_note(|note| matches!(note, Note::Lap { name, .. } if name.starts_with("Computer"))));
    // Their cars are gone, and they still stand in the results.
    net.run(500);
    assert!(net.drives(0) && net.guest(0).others().count() == 0 && net.guest(0).standings().len() == 5);
    net.run_until(31 * SECOND, |net| net.host.phase() == Phase::Practice);
    net.run(300);
    assert!(computers(&net).is_empty() && net.drives(0) && net.guest(0).board().unwrap().players.len() == 1);
}

/// As many as there are too few, and none if all places are taken. Without them, one alone has no race, as before.
#[test]
fn the_computer_only_fills_up() {
    for (most_players, count) in [(4, 2), (2, 0)] {
        let mut net = mixed(Settings { most_players, ..racing() }, &["Anna", "Berta"]);
        make_ready(&mut net);
        net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
        assert!(computers(&net).len() == count);
    }
    let mut net = mixed(Settings { most_players: 1, ..racing() }, &["Anna"]);
    make_ready(&mut net);
    net.run(3 * SECOND);
    assert!(net.host.phase() == Phase::Practice);
    // And there is no practice without end that a race ends.
    let mut net = mixed(settings(), &["Anna"]);
    make_ready(&mut net);
    net.run(3 * SECOND);
    assert!(net.host.phase() == Phase::Practice);
}

/// The time alone begins a race too.
#[test]
fn one_player_need_not_be_ready() {
    let mut net = mixed(Settings { most_players: 3, ..racing() }, &["Anna"]);
    net.run_until(62 * SECOND, |net| net.host.phase() == Phase::Countdown);
}

/// The full grid doesn't keep anybody out. The last of the computer's drivers makes room, also before the start.
#[test]
fn a_late_player_gets_the_place_of_the_last_computer() {
    for wait in [100, 12 * SECOND] {
        let mut net = mixed(Settings { race_laps: 9, ..racing() }, &["Anna"]);
        make_ready(&mut net);
        net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
        net.run(wait);
        assert!(computers(&net).len() == 11);
        let last = *net.host.running.as_ref().unwrap().field().order().last().unwrap();
        net.join("Berta", CALM);
        net.run(300);
        let place = net.guest(1).place();
        assert!(net.is_online(1) && net.stage(1) == Some(Stage::Watching) && !net.guest(1).has_car());
        assert!(wait > 100 || place == last);
        assert!(computers(&net).len() == 10 && !computers(&net).contains(&place) && net.host.player_count() == 2);
        let running = net.host.running.as_ref().unwrap();
        assert!(running.field().runners()[place].fate() == race::Fate::Out && net.host.state(place).is_none());
        assert!(net.guest(0).others().count() == 10 && net.guest(0).standings().len() == 11);
        // The race goes on for the others.
        net.run(5 * SECOND);
        assert!(net.host.phase() == Phase::Race && fate(&net, 0) == Some(Fate::Racing));
    }
}

/// Computers don't keep a server awake.
#[test]
fn a_race_without_people_ends() {
    let mut net = mixed(Settings { race_laps: 9, ..racing() }, &["Anna"]);
    make_ready(&mut net);
    net.run_until(12 * SECOND, |net| net.host.phase() == Phase::Race);
    net.run(6 * SECOND);
    net.seats[0].guest.leave();
    net.run(50);
    assert!(net.host.phase() == Phase::Empty && net.host.player_count() == 0 && computers(&net).is_empty());
    net.join("Berta", CALM);
    net.run(300);
    assert!(net.host.phase() == Phase::Practice && net.drives(1) && net.guest(1).place() == 0);
}

/// A player away counts as one, and comes back into the same race.
#[test]
fn who_is_away_comes_back_among_computers() {
    let mut net = mixed(Settings { most_players: 4, race_laps: 9, ..racing() }, &["Anna"]);
    make_ready(&mut net);
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race && net.host.tick() > net.host.go_at() + 500);
    net.seats[0].is_cut = true;
    net.run(8 * SECOND);
    assert!(net.stage(0) == Some(Stage::Away) && net.host.phase() == Phase::Race);
    net.seats[0].is_cut = false;
    // It waits off the road until there is a gap.
    net.run_until(10 * SECOND, |net| net.drives(0));
    assert!(net.stage(0) == Some(Stage::Present) && fate(&net, 0) == Some(Fate::Racing) && computers(&net).len() == 3);
}
