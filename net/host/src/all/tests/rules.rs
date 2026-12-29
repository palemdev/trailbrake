//! Races with rules: what the judge says has to reach the right players. What it goes by has its tests in `sim/stewards`,
//! and what a race does with it those in `sim/race`.

use wire::{Fate, Flag, Outing, Rules};

use super::*;

/// One packet in five gets lost.
const STORM: Weather = Weather { lost: 200, ..ROUGH };

fn three_laps() -> Settings {
    Settings { practice_minutes: 1, race_laps: 3, ..settings() }
}

/// Two players, a moment after the lights have gone out. Berta stands behind Anna.
fn started(mut net: Net, weather: Weather) -> Net {
    for name in ["Anna", "Berta"] {
        net.join(name, weather);
        net.run(2 * SECOND);
    }
    for seat in &mut net.seats {
        seat.guest.set_ready(true);
    }
    net.run_until(30 * SECOND, |net| net.host.phase() == Phase::Race && net.host.tick() > net.host.go_at() + 500);
    net
}

fn field(net: &Net) -> &race::Field {
    net.host.running.as_ref().unwrap().field()
}

fn metres(net: &Net, place: usize) -> f64 {
    field(net).runners()[place].progress().metres()
}

/// How solid Anna sees Berta's car.
fn solid(net: &Net) -> f64 {
    net.other(0, 1).unwrap().visibility
}

fn is_ruling(note: &Note) -> bool {
    matches!(note, Note::OffRoad { name, account, .. } if name == "Berta" && account.ruled.is_some())
}

/// Berta goes backwards from the grid, while Anna drives away. All know it, although packets get lost.
#[test]
fn whoever_goes_the_wrong_way_is_see_through_for_all() {
    let mut net = started(Net::new(three_laps()), STORM);
    net.seats[1].hands.is_backwards = true;
    net.run_until(10 * SECOND, |net| field(net).is_see_through(1));
    net.run(400);
    assert!(net.guest(1).rules().is_wrong_way && net.guest(1).is_see_through() && !net.guest(0).is_see_through());
    assert!(net.guest(0).rules() == Rules::NONE);
    // From far, too, where a car that was only put back would be solid again.
    assert!((net.host.state(0).unwrap().chassis.position - net.host.state(1).unwrap().chassis.position).length() > 20.0);
    assert!(solid(&net) <= 0.5);
    net.run_until(20 * SECOND, |net| matches!(net.guest(0).rules().flag, Flag::None) && field(net).time() > 15_000);
}

#[test]
fn a_server_without_rules_has_no_judge() {
    let mut net = started(Net::new(Settings { level: Level::Off, ..three_laps() }), CALM);
    net.seats[1].hands.is_backwards = true;
    net.run(6 * SECOND);
    assert!(metres(&net, 1) < -25.0 && field(&net).stewards().is_none() && net.guest(0).board().unwrap().level == Level::Off);
    assert!(net.guest(1).rules() == Rules::NONE && !net.guest(1).is_see_through() && solid(&net) > 0.9);
    net.seats[1].is_mute = true;
    net.run(400);
    assert!(!net.guest(1).is_see_through() && !net.has_note(|note| matches!(note, Note::Stall { .. })));
}

/// Both are slow somewhere in the second lap, the first one that counts, and there Berta is quick beside the road in the
/// third. Both get the same table, although packets get lost.
#[test]
fn a_ruling_reaches_its_player() {
    let mut net = started(Net::new(Settings { level: Level::Penalties, ..three_laps() }), STORM);
    for (until, speed, aside) in [(955.0, 22.0, 0.0), (1_240.0, 10.0, 0.0), (2_010.0, 22.0, 0.0), (2_012.0, 22.0, 9.0)] {
        (net.seats[0].hands.speed, net.seats[1].hands.speed, net.seats[1].hands.aside) = (speed, speed, aside);
        net.run_until(50 * SECOND, |net| metres(net, 1) > until);
    }
    net.run_until(10 * SECOND, |net| net.guest(1).rules().outing == Outing::Off);
    assert!(net.guest(0).rules().outing == Outing::None);
    net.seats[1].hands.aside = 0.0;
    net.run_until(10 * SECOND, |net| matches!(net.guest(1).rules().outing, Outing::Back { .. }));
    net.run_until(20 * SECOND, |net| net.has_note(is_ruling));
    net.run(400);
    let own = |net: &Net, seat: usize, place: usize| net.guest(seat).board().unwrap().player(place).unwrap().ruling;
    let ruling = own(&net, 1, 1).unwrap();
    assert!(own(&net, 0, 1) == Some(ruling) && own(&net, 0, 0).is_none() && ruling.tick >= net.guest(1).joined_at());
    // And what it costs.
    let penalty = race::penalty_for(ruling.gained as f64 * tb_types::DT);
    assert!(penalty > 0 && (0..2).all(|seat| own_row(&net, seat, 1).penalty == penalty && own_row(&net, seat, 0).penalty == 0));
    // The log says how it came about.
    let Some(Note::OffRoad { account, lap, .. }) = net.notes.iter().find(|note| is_ruling(note)) else { panic!() };
    let measure = account.measure.unwrap();
    assert!(ruling.gained % 100 == 0 && (ruling.gained as f64 * tb_types::DT - account.ruled.unwrap()).abs() < 0.051 && (lap - 954.16).abs() < 1.0);
    assert!((measure.time - account.took - account.ruled.unwrap()).abs() < 1e-9 && measure.against == Against::CleanTimes, "{account:?}");
    assert!(account.from > 2_010.0 && account.to > account.from + 100.0 && account.at == ruling.tick - net.host.go_at() + 1);
    assert!(net.notes.iter().filter(|note| is_ruling(note)).count() == 1);
}

/// Their other times off the road would only take room in the log from the players'.
#[test]
fn of_a_computer_driver_only_rulings_are_noted() {
    let is_noted = |is_long: bool, ruled: Option<f64>, is_computer: bool| {
        let account = Account { at: 1, from: 0.0, to: 9.0, took: 1.0, measure: None, is_excused: false, is_long, ruled };
        super::super::phases::is_worth_a_note(&account, is_computer)
    };
    for is_computer in [false, true] {
        assert!(is_noted(true, None, is_computer) != is_computer);
        assert!(!is_noted(false, None, is_computer) && is_noted(false, Some(0.9), is_computer));
    }
}

/// Without the computer's drivers, too. A track that nobody has practised on has no such lap.
#[test]
fn the_first_lap_has_the_reference() {
    for has_line in [true, false] {
        let net = started(if has_line { Net::with_line(three_laps()) } else { Net::new(three_laps()) }, CALM);
        let measure = field(&net).stewards().unwrap().measure(1, 300.0, 500.0);
        assert!(measure.is_some_and(|measure| measure.against == Against::Reference) == has_line);
    }
}

/// Berta's inputs stay out for so long, and then drive on for 3 s.
fn stall(net: &mut Net, time: u64) {
    net.seats[1].is_mute = true;
    net.run(time);
    net.seats[1].is_mute = false;
    net.run(3 * SECOND);
}

fn stalls(net: &Net) -> Vec<u32> {
    let count = |note: &Note| if let Note::Stall { count, .. } = note { Some(*count) } else { None };
    net.notes.iter().filter_map(count).collect()
}

/// Nobody can touch a car that nobody steers.
#[test]
fn a_stalled_player_is_see_through() {
    let mut net = started(Net::new(three_laps()), CALM);
    net.run(2 * SECOND);
    stall(&mut net, 200);
    assert!(stalls(&net).is_empty() && !field(&net).is_see_through(1));
    net.seats[1].is_mute = true;
    net.run(400);
    assert!(field(&net).is_see_through(1) && solid(&net) <= 0.5 && stalls(&net) == [1]);
    net.seats[1].is_mute = false;
    net.run_until(10 * SECOND, |net| !field(net).is_see_through(1));
    // On a way that gets longer at once, all inputs are late until the game's clock has moved.
    net.seats[1].weather = Weather { delay: 150_000, ..CALM };
    net.run(5 * SECOND);
    assert!(stalls(&net) == [1, 2]);
    // Being put back isn't a stall, though the first input takes 300 ms there.
    net.seats[1].guest.put_back();
    net.run(5 * SECOND);
    assert!(stalls(&net) == [1, 2] && net.drives(1));
}

/// Neither stalls nor rulings do. And a car that is see-through at the end stays so while somebody may be inside it.
#[test]
fn nothing_goes_over_into_the_next_race() {
    let mut net = started(Net::new(Settings { race_laps: 1, ..three_laps() }), CALM);
    for seat in &mut net.seats {
        seat.hands.speed = 22.0;
    }
    net.run(2 * SECOND);
    stall(&mut net, 600);
    net.run_until(60 * SECOND, |net| (0..2).all(|place| matches!(field(net).runners()[place].fate(), race::Fate::Finished(_))));
    net.host.players[1].as_mut().unwrap().ruling = Some(wire::Ruling { tick: 5, gained: 700 });
    net.seats[1].is_mute = true;
    net.run_until(10 * SECOND, |net| net.host.phase() == Phase::Results);
    assert!(net.player(1).unwrap().is_apart && !net.player(0).unwrap().is_apart && stalls(&net) == [1]);
    net.seats[1].is_mute = false;
    net.run_until(40 * SECOND, |net| net.host.phase() == Phase::Practice);
    for seat in &mut net.seats {
        seat.guest.set_ready(true);
    }
    net.run_until(30 * SECOND, |net| net.host.phase() == Phase::Race && net.host.tick() > net.host.go_at() + 2_500);
    assert!(net.guest(1).board().unwrap().players.iter().all(|entry| entry.ruling.is_none()));
    stall(&mut net, 600);
    assert!(stalls(&net) == [1, 1]);
}

fn own_row(net: &Net, seat: usize, place: usize) -> &wire::Entry {
    net.guest(seat).board().unwrap().player(place).unwrap()
}

/// Berta drives into the back of Anna's car. Both get the points and hear with whom it was, although packets get lost.
#[test]
fn a_contact_reaches_both() {
    let mut net = started(Net::new(three_laps()), STORM);
    (net.seats[0].hands.speed, net.seats[1].hands.speed) = (6.0, 26.0);
    (net.seats[0].hands.aside, net.seats[1].hands.aside) = (0.0, 0.0);
    let is_contact = |note: &Note| matches!(note, Note::Points { other: Some(_), .. });
    net.run_until(20 * SECOND, |net| net.has_note(is_contact));
    // Until nothing new comes together with it.
    net.seats[1].hands.speed = 3.0;
    net.run(4 * SECOND);
    for seat in 0..2 {
        for place in 0..2 {
            let (row, points) = (own_row(&net, seat, place), field(&net).points().unwrap());
            let contact = row.contact.unwrap();
            assert!(contact.other as usize == 1 - place && contact.points >= 2 && row.points == points.of(place) && row.points >= 2);
            assert!(contact.tick >= net.host.go_at() && contact.tick <= net.host.tick() && row.fate == Fate::Racing);
        }
    }
    let named = |own: &str, whom: &str| {
        net.has_note(|note| matches!(note, Note::Points { name, other: Some(other), limit: 19, .. } if name == own && other == whom))
    };
    assert!(named("Anna", "Berta") && named("Berta", "Anna") && !named("Anna", "Anna"));
}

/// Berta leaves the road again and again.
fn wander(net: &mut Net, is_done: impl Fn(&Net) -> bool) {
    for _ in 0..40 {
        for aside in [9.0, 0.0] {
            net.seats[1].hands.aside = aside;
            net.run(1_700);
            if is_done(net) {
                return;
            }
        }
    }
    panic!("it didn't come to that");
}

/// With too many points, Berta's race is over, and Anna's goes on. With warnings, the points are only counted.
#[test]
fn too_many_points_bring_the_black_flag() {
    for level in [Level::Warnings, Level::Penalties] {
        let mut net = started(Net::new(Settings { race_laps: 1, level, ..three_laps() }), ROUGH);
        (net.seats[0].hands.speed, net.seats[1].hands.speed) = (5.0, 10.0);
        // Not into Anna.
        net.seats[0].hands.aside = -2.0;
        wander(&mut net, |net| field(net).points().unwrap().is_at_limit(1));
        net.run(300);
        let row = |net: &Net, seat: usize| own_row(net, seat, 1).clone();
        assert!((0..2).all(|seat| row(&net, seat).points >= 13));
        let flags = |net: &Net| net.notes.iter().filter(|note| matches!(note, Note::BlackFlag { name, .. } if name == "Berta")).count();
        if level == Level::Warnings {
            assert!(row(&net, 0).fate == Fate::Racing && !field(&net).is_see_through(1) && flags(&net) == 0);
            continue;
        }
        // For 10 s she can get out of the way, and nobody can touch her.
        assert!((0..2).all(|seat| row(&net, seat).fate == Fate::Disqualified) && flags(&net) == 1);
        assert!(net.drives(1) && net.guest(1).is_see_through() && solid(&net) <= 0.5);
        net.seats[1].guest.put_back();
        net.run_until(11 * SECOND, |net| !net.drives(1));
        net.run(500);
        assert!(net.other(0, 1).is_none() && net.drives(0) && net.host.phase() == Phase::Race);
        // Neither does it help to come back.
        net.seats[1].guest.put_back();
        net.seats[1].is_cut = true;
        net.run(8 * SECOND);
        net.seats[1].is_cut = false;
        net.run_until(10 * SECOND, |net| net.is_online(1));
        net.run(SECOND);
        assert!(!net.drives(1) && row(&net, 1).fate == Fate::Disqualified && flags(&net) == 1);
        net.join("Berta again", CALM);
        net.run(SECOND);
        assert!(net.is_online(2) && net.stage(2) == Some(Stage::Watching) && !net.drives(2));
        net.seats[0].hands.speed = 25.0;
        net.run_until(200 * SECOND, |net| net.host.phase() == Phase::Results);
        assert!(net.has_note(|note| matches!(note, Note::Result { position: 1, name, is_disqualified: false, .. } if name == "Anna")));
        assert!(net.has_note(|note| matches!(note, Note::Result { position: 2, name, is_disqualified: true, ticks: None, .. } if name == "Berta")));
        // In the next practice she drives again, and nothing is left of it.
        net.run_until(40 * SECOND, |net| net.host.phase() == Phase::Practice && net.drives(1));
        net.run(400);
        assert!(row(&net, 0).points == 0 && row(&net, 0).fate == Fate::None && row(&net, 0).contact.is_none());
    }
}

/// Two cars lean on each other through the bends, with 150 ms to the server and back. That is no contact that counts, and
/// it isn't harder on the server than for the players.
#[test]
fn leaning_on_each_other_gives_no_points() {
    let far = Weather { delay: 75_000, jitter: 20_000, lost: 50, twice: 20, late: 0 };
    let mut net = started(Net::new(three_laps()), far);
    (net.seats[0].hands.speed, net.seats[1].hands.speed) = (14.0, 22.0);
    (net.seats[0].hands.aside, net.seats[1].hands.aside) = (2.0, -2.0);
    net.run_until(60 * SECOND, |net| metres(net, 1) >= metres(net, 0));
    let mut touching = 0;
    for time in 0..30 * SECOND {
        // Side by side.
        let lead = metres(&net, 0) - metres(&net, 1);
        (net.seats[0].hands.speed, net.seats[1].hands.speed) = (18.0 - 0.5 * lead, 18.0 + 0.5 * lead);
        if time == 5 * SECOND {
            // The cars are 1.74 m wide.
            (net.seats[0].hands.aside, net.seats[1].hands.aside) = (0.75, -0.75);
        }
        net.pass();
        let between = net.host.state(0).unwrap().chassis.position - net.host.state(1).unwrap().chassis.position;
        touching += (between.length() < 1.76) as u64;
    }
    assert!(touching > 10 * SECOND, "{touching}");
    assert!((0..2).all(|place| field(&net).points().unwrap().of(place) == 0));
}

/// Anna is quicker across the grass than any lap, waits before the line, and is home first. But the computer's driver
/// comes within her seconds, so the race waits for him, and he wins. Until then she keeps her car.
#[test]
fn the_results_wait_for_whoever_can_still_win() {
    let mut net = Net::with_opponents(Settings { most_players: 2, race_laps: 1, level: Level::Penalties, ..three_laps() });
    net.join("Anna", CALM);
    net.run(2 * SECOND);
    net.seats[0].guest.set_ready(true);
    net.run_until(30 * SECOND, |net| net.host.phase() == Phase::Race);
    // Both are under way at once. She leaves the bend before the second straight, and he is far behind.
    let under_way = |at: f64, aside: f64, leftwards: f64, speed: f64| {
        let centre = net.world.track.centre(at);
        let forward = (centre.forward + centre.left * leftwards).normalized_or(centre.forward);
        let mut state = sim::standing(net.world.garage.car(), &*net.world.track, centre.position + centre.left * aside, forward);
        state.chassis.velocity = forward * speed;
        state.powertrain.wheel_spin = [speed / 0.306; 4];
        (state, at)
    };
    let cars = [under_way(385.0, 4.8, 0.08, 75.0), under_way(100.0, 0.0, 0.0, 20.0)];
    let running = net.host.running.take().unwrap();
    let began = net.host.tick() - running.race().lights();
    net.host.running = Some(running.under_way(began, &cars));
    net.seats[0].hands.aside = 0.0;
    for (until, speed) in [(480.0, 75.0), (890.0, 22.0)] {
        net.seats[0].hands.speed = speed;
        net.run_until(40 * SECOND, |net| metres(net, 0) > until);
    }
    let penalty = field(&net).runners()[0].penalty();
    assert!(penalty >= 5, "{penalty}");
    net.seats[0].hands.speed = 0.0;
    net.run_until(40 * SECOND, |net| metres(net, 1) > 745.0);
    net.seats[0].hands.speed = 22.0;
    let has_finished = |net: &Net, place: usize| matches!(field(net).runners()[place].fate(), race::Fate::Finished(_));
    net.run_until(20 * SECOND, |net| has_finished(net, 0));
    // She stops, and stands there as long as it is she who drives.
    net.seats[0].hands.speed = -1000.0;
    net.run(3_300);
    assert!(field(&net).are_results_open() && !has_finished(&net, 1) && net.host.phase() == Phase::Race);
    assert!(net.guest(0).rules().can_be_passed && net.drives(0));
    net.run_until(10 * SECOND, |net| net.host.phase() == Phase::Results);
    // Otherwise a driver of the computer would have had her car for the last second.
    let speed = net.host.state(0).unwrap().chassis.velocity.length();
    assert!(speed < 0.2, "{speed}");
    let is_at = |net: &Net, place: usize, whom: &str, seconds: u32| {
        net.has_note(|note| matches!(note, Note::Result { position, name, penalty, ticks: Some(_), .. } if *position == place && name == whom && *penalty == seconds))
    };
    assert!(is_at(&net, 1, "Computer 1", 0) && is_at(&net, 2, "Anna", penalty));
}
