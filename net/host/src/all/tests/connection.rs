//! Every way in and out, for the game and for the server's places.

use guest::{Stage as Online, Why};

use super::*;

#[test]
fn one_joins_and_leaves() {
    let mut net = Net::new(settings());
    assert!(net.host.phase() == Phase::Empty && net.host.due().is_none());
    net.join("Anna", CALM);
    assert!(*net.guest(0).stage() == Online::Asking);
    net.run_until(100, |net| net.is_online(0));
    assert!(net.host.phase() == Phase::Practice && net.stage(0) == Some(Stage::Accepted));
    net.run_until(200, |net| net.drives(0));
    assert!(net.stage(0) == Some(Stage::Present));
    net.run(SECOND);
    let board = net.guest(0).board().unwrap();
    assert!(board.name == "Test server" && board.players.len() == 1 && board.players[0].name == "Anna");
    net.seats[0].guest.leave();
    assert!(net.is_offline(0, Why::Left));
    net.run(20);
    assert!(net.host.phase() == Phase::Empty && net.host.player_count() == 0);
    let tick = net.host.tick();
    net.run(5 * SECOND);
    assert!(net.host.tick() == tick);
    // The next one is there as quickly, although the clock stood.
    net.join("Berta", CALM);
    net.run_until(300, |net| net.drives(1));
    assert!(!net.has_note(|note| matches!(note, Note::Stalled { .. })));
}

/// The way there and back, and not the time that the server keeps a block until its next news, or that the clock runs ahead.
#[test]
fn the_ping_is_the_way_there_and_back() {
    let far = Weather { delay: 120_000, jitter: 10_000, lost: 30, twice: 30, late: 30 };
    for (weather, least, most) in [(Weather { delay: 0, ..CALM }, 0, 4), (CALM, 19, 24), (Weather { delay: 75_000, ..CALM }, 149, 154), (far, 240, 264)] {
        let mut net = Net::new(settings());
        net.join("Anna", weather);
        assert!(net.guest(0).ping().is_none());
        net.run(4 * SECOND);
        // Somebody near doesn't get that of somebody far.
        net.join("Berta", CALM);
        net.run(4 * SECOND);
        let pings = [0, 1].map(|seat| net.guest(seat).ping().unwrap());
        assert!((least..=most).contains(&pings[0]) && (19..=24).contains(&pings[1]), "{pings:?}");
    }
    // It follows the way, and none is shown while nothing comes.
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    net.seats[0].weather.delay = 60_000;
    net.run(4 * SECOND);
    assert!(net.guest(0).ping().is_some_and(|ping| (119..=124).contains(&ping)));
    // The server is still heard, but hears nothing.
    net.seats[0].is_mute = true;
    net.run(3 * SECOND);
    assert!(net.is_online(0) && net.guest(0).ping().is_none());
    net.seats[0].is_mute = false;
    net.run(SECOND);
    assert!(net.guest(0).ping().is_some());
    net.seats[0].is_cut = true;
    net.run(3 * SECOND);
    assert!(net.guest(0).ping().is_none());
    // Nobody tells a caster.
    let caster = net.cast("Tilda", CALM, "");
    net.run(SECOND);
    assert!(net.is_online(caster) && net.guest(caster).ping().is_none());
}

#[test]
fn nobody_answers() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.seats[0].is_cut = true;
    net.run(4900);
    assert!(*net.guest(0).stage() == Online::Asking);
    net.run(200);
    assert!(net.is_offline(0, Why::NoAnswer));
}

#[test]
fn it_can_be_cancelled_in_every_state() {
    for time in [0, 15, 35, 100, 1000] {
        let mut net = Net::new(settings());
        net.join("Anna", CALM);
        net.run(time);
        net.seats[0].guest.leave();
        net.run(6 * SECOND);
        assert!(net.is_offline(0, Why::Left) && net.host.player_count() == 0);
    }
    // And when it is lost.
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(SECOND);
    net.seats[0].is_cut = true;
    net.run(3 * SECOND);
    assert!(*net.guest(0).stage() == Online::Lost);
    net.seats[0].guest.leave();
    net.run(5 * SECOND);
    assert!(net.is_offline(0, Why::Left) && net.host.player_count() == 0);
}

#[test]
fn a_full_server_says_so() {
    let mut net = Net::new(Settings { most_players: 2, ..settings() });
    for name in ["Anna", "Berta", "Clara"] {
        net.join(name, CALM);
        net.run(300);
    }
    assert!(net.is_offline(2, Why::Refused(Refusal::Full)) && net.host.player_count() == 2);
    // One leaves as another one comes.
    net.seats[0].guest.leave();
    net.join("Dora", CALM);
    net.run(300);
    assert!(net.drives(3) && net.host.player_count() == 2);
}

/// An IPv6 household has 64 bits of its own, and in an IPv4 one all share an address.
#[test]
fn a_household_has_so_many_places() {
    let six = |host: u8, port: u16| {
        let mut ip = [0; 16];
        (ip[0], ip[1], ip[7], ip[15]) = (0x20, 0x01, 1, host);
        Address { ip, port }
    };
    for address in [six as fn(u8, u16) -> Address, |_, port| Address { port, ..home(0) }] {
        let mut net = Net::new(Settings { most_per_address: 2, ..settings() });
        for i in 0..3 {
            net.join_with("Anna", CALM, address(i as u8, 4000 + i), [None; 8]);
            net.run(300);
        }
        assert!(net.drives(0) && net.drives(1) && net.is_offline(2, Why::Refused(Refusal::TooManyFromHere)));
        // Somebody from elsewhere is fine.
        net.join("Berta", CALM);
        net.join_with("Clara", CALM, Address { ip: [9; 16], port: 1 }, [None; 8]);
        net.run(300);
        assert!(net.drives(4));
    }
}

#[test]
fn versions_have_to_be_the_same() {
    let mut net = Net::new(settings());
    net.world.version = String::from("other");
    net.join("Anna", CALM);
    net.world.version = String::from("test");
    net.world.content += 1;
    net.join("Berta", CALM);
    net.world.content -= 1;
    // The same files with other names are no reason.
    (net.world.car, net.world.track_name) = (String::from("mine"), String::from("ridge"));
    net.join("Clara", CALM);
    net.run(300);
    assert!(net.is_offline(0, Why::OtherVersion(String::from("test"))));
    let (car, track, content) = (String::from("roadster"), String::from("reference"), net.world.content);
    assert!(net.is_offline(1, Why::Elsewhere { car, track, content }));
    assert!(net.drives(2) && net.host.player_count() == 1);
}

#[test]
fn names_are_told_apart() {
    let mut net = Net::new(settings());
    for name in ["Anna", "Anna", " Anna ", "sixteen letters!", "sixteen letters!", "\u{e4}"] {
        net.join(name, CALM);
        net.run(200);
    }
    let names: Vec<&str> = net.host.players.iter().flatten().map(|player| player.name.as_str()).collect();
    assert!(names == ["Anna", "Anna 2", "Anna 3", "sixteen letters!", "sixteen letter 2"]);
    assert!(net.is_offline(5, Why::Refused(Refusal::Name)));
}

/// Two seconds without a packet, and then they come again.
#[test]
fn a_lost_connection_comes_back() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(5 * SECOND);
    let (connection, epoch) = (net.player(0).unwrap().connection, net.player(0).unwrap().epoch);
    net.seats[0].is_cut = true;
    net.run(1900);
    assert!(net.is_online(0));
    net.run(200);
    assert!(*net.guest(0).stage() == Online::Lost);
    net.run(1500);
    net.seats[0].is_cut = false;
    net.run(100);
    assert!(net.is_online(0) && net.player(0).unwrap().connection == connection);
    net.run(SECOND);
    let corrections = net.guest(0).counts().corrections;
    net.run(3 * SECOND);
    assert!(net.guest(0).counts().corrections == corrections && net.player(0).unwrap().epoch == epoch);
}

/// After five seconds the place is free in practice, and the game asks for a new one by itself.
#[test]
fn after_longer_it_gets_a_new_place() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.join("Berta", CALM);
    net.run(5 * SECOND);
    let connection = net.player(0).unwrap().connection;
    net.seats[0].is_cut = true;
    net.run(4900);
    assert!(net.host.player_count() == 2);
    net.run(200);
    assert!(net.host.player_count() == 1 && net.has_note(|note| matches!(note, Note::Left { why: Leaving::Silent, .. })));
    net.run(30 * SECOND);
    assert!(*net.guest(0).stage() == Online::Asking);
    net.seats[0].is_cut = false;
    net.run_until(1000, |net| net.drives(0));
    assert!(net.player(0).unwrap().connection != connection && net.host.player_count() == 2);
    net.run(SECOND);
    let corrections = net.guest(0).counts().corrections;
    net.seats[1].hands.speed = 0.0;
    net.seats[0].hands.speed = 30.0;
    net.run(8 * SECOND);
    assert!(net.guest(0).counts().corrections >= corrections && net.drives(0));
}

#[test]
fn after_a_minute_it_gives_up() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(SECOND);
    net.seats[0].is_cut = true;
    net.run(64 * SECOND);
    assert!(*net.guest(0).stage() == Online::Asking);
    net.run(2 * SECOND);
    assert!(net.is_offline(0, Why::NoAnswer));
}

/// The server doesn't know anybody any more, and all come back at once.
#[test]
fn a_new_start_of_the_server_brings_all_back() {
    let mut net = Net::new(settings());
    for i in 0..5 {
        net.join("Anna", if i % 2 == 0 { CALM } else { ROUGH });
        net.seats[i].guest.watch(false);
    }
    net.run(4 * SECOND);
    net.start_anew();
    net.run_until(1500, |net| (0..5).all(|seat| net.drives(seat)));
    net.run(3 * SECOND);
    assert!(net.host.player_count() == 5 && (0..5).all(|seat| net.went(seat) > 0.01));
}

/// The answer to a wish to join gets lost, so it is asked for again. That is one place and not two.
#[test]
fn most_packets_can_get_lost() {
    let mut net = Net::new(settings());
    for i in 0..4 {
        net.join("Anna", Weather { lost: 500, ..ROUGH });
        net.seats[i].guest.watch(false);
    }
    net.run_until(5000, |net| (0..4).all(|seat| net.is_online(seat)));
    assert!(net.host.player_count() == 4);
    net.run_until(3000, |net| (0..4).all(|seat| net.drives(seat)));
    // All of them wanted the same livery.
    net.run_until(3000, |net| (0..4).all(|seat| net.guest(seat).board().is_some_and(|board| board.players.len() == 4)));
    assert!((1..4).all(|seat| super::liveries::liveries(&net, seat) == super::liveries::liveries(&net, 0)));
}

/// Somebody closes the game and starts it again before the server has noticed.
#[test]
fn who_starts_again_at_the_same_address_has_one_place() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(SECOND);
    net.seats[0].is_frozen = true;
    net.seats[0].address.port = 1;
    net.join_with("Anna", CALM, home(0), [None; 8]);
    net.run(300);
    assert!(net.drives(1) && net.host.player_count() == 1);
}

/// With another player's number but from elsewhere, and with a number that nobody has.
#[test]
fn a_connection_belongs_to_its_address() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(SECOND);
    let connection = net.player(0).unwrap().connection;
    let leave = |connection: u64| wire::ToServer::Leave { connection }.write();
    net.host.hear(net.now, home(7), &leave(connection));
    net.host.hear(net.now, home(0), &leave(connection ^ 1));
    net.run(100);
    assert!(net.drives(0));
    net.host.hear(net.now, home(0), &leave(connection));
    net.run(20);
    assert!(net.host.player_count() == 0);
}

/// Neither a wrong proof nor an old one, nor one for another address.
#[test]
fn a_proof_is_for_one_address_and_a_short_time() {
    let mut host = Host::new(settings(), world(), [5, 6], 0);
    let ask = |host: &mut Host, now: u64, from: Address| {
        host.hear(now, from, &wire::ToServer::Hello { number: 7, version: String::from("test") }.write());
        let packets = host.take_packets();
        assert!(packets.len() == 1 && packets[0].0 == from && packets[0].1.len() < 200);
        let Some(wire::ToPlayer::Proof(proof)) = wire::ToPlayer::read(&packets[0].1) else { panic!("no proof") };
        proof.proof
    };
    let join = |host: &mut Host, now: u64, from: Address, proof: u64| {
        let role = Role::Driver { setup: [None; 8], livery: 0 };
        let join = wire::ToServer::Join { number: 7, proof, old: 0, name: String::from("Anna"), role };
        host.hear(now, from, &join.write());
        !host.take_packets().is_empty()
    };
    let start = 100_000_000;
    let proof = ask(&mut host, start, home(1));
    assert!(!join(&mut host, start, home(2), proof));
    assert!(!join(&mut host, start, Address { port: 9, ..home(1) }, proof));
    assert!(!join(&mut host, start, home(1), proof ^ 1));
    assert!(!join(&mut host, start + 20_000_000, home(1), proof));
    assert!(host.player_count() == 0);
    let proof = ask(&mut host, start + 20_000_000, home(1));
    assert!(join(&mut host, start + 29_000_000, home(1), proof) && host.player_count() == 1);
    // Again is the same place.
    assert!(join(&mut host, start + 29_000_000, home(1), proof) && host.player_count() == 1);
    // In the next stretch of time it is still good, and then no longer.
    let proof = ask(&mut host, start + 25_000_000, home(2));
    assert!(join(&mut host, start + 39_000_000, home(2), proof));
    let proof = ask(&mut host, start + 45_000_000, home(3));
    assert!(!join(&mut host, start + 60_000_000, home(3), proof));
}

/// Even if it asks for a while: somebody else has got the last place, and leaves again.
#[test]
fn who_comes_back_waits_for_a_place() {
    let mut net = Net::new(Settings { most_players: 2, ..settings() });
    net.join("Anna", CALM);
    net.join("Berta", CALM);
    net.run(SECOND);
    net.seats[0].is_cut = true;
    net.run(6 * SECOND);
    net.join("Clara", CALM);
    net.run(SECOND);
    assert!(net.drives(2) && net.host.player_count() == 2);
    net.seats[0].is_cut = false;
    net.run(5 * SECOND);
    assert!(*net.guest(0).stage() == Online::Asking);
    net.seats[2].guest.leave();
    net.run_until(1000, |net| net.drives(0));
}

/// A name can stand for several addresses, and only the one that let the player in counts from then on.
#[test]
fn only_one_address_is_heard() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(SECOND);
    let unknown = wire::ToPlayer::Unknown { connection: net.player(0).unwrap().connection }.write();
    let now = net.now;
    net.seats[0].guest.hear(now, 1, &unknown);
    assert!(net.is_online(0));
    net.seats[0].guest.hear(now, 0, &unknown);
    assert!(*net.guest(0).stage() == Online::Asking);
}
