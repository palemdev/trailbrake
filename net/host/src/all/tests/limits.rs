//! How much anybody gets, and that others get theirs meanwhile.

use wire::{Play, Proof, ToPlayer, ToServer, Wish};

use super::*;

fn stranger(number: u64) -> Address {
    let mut ip = [0; 16];
    ip[..8].copy_from_slice(&(0x2001_0000_0000_0000 + number).to_be_bytes());
    Address { ip, port: number as u16 }
}

fn hello(number: u64) -> Vec<u8> {
    ToServer::Hello { number, version: String::from("test") }.write()
}

/// Gets into a place at once.
fn enter(host: &mut Host, now: u64, from: Address, number: u64, old: u64) -> Option<u64> {
    host.hear(now, from, &hello(number));
    let packets = host.take_packets();
    let proof = packets.iter().find_map(|(_, bytes)| match ToPlayer::read(bytes) {
        Some(ToPlayer::Proof(Proof { proof, .. })) => Some(proof),
        _ => None,
    });
    let join = ToServer::Join { number, proof: proof?, old, name: String::from("Eve"), setup: [None; 8] };
    host.hear(now, from, &join.write());
    host.take_packets().iter().find_map(|(_, bytes)| match ToPlayer::read(bytes) {
        Some(ToPlayer::Accepted { connection, .. }) => Some(connection),
        _ => None,
    })
}

/// More than the server answers, of each kind, while somebody gets in, comes back to a new server, and another one gets in.
#[test]
fn a_flood_keeps_nobody_out() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    for time in 0..20 * SECOND {
        for kind in 0..6 {
            let bytes = match kind {
                0 | 1 => vec![0],
                2 => hello(5),
                3 => ToServer::Leave { connection: 9 }.write(),
                4 => ToServer::Join { number: 5, proof: 6, old: 7, name: String::from("Eve"), setup: [None; 8] }.write(),
                _ => play(9, 0),
            };
            // All from the same two homes.
            net.host.hear(net.now, Address { port: time as u16, ..stranger(kind % 2) }, &bytes);
        }
        if time == 5 * SECOND {
            assert!(net.drives(0));
            net.start_anew();
        }
        if time == 8 * SECOND {
            assert!(net.drives(0));
            net.join("Berta", CALM);
        }
        net.pass();
    }
    assert!(net.drives(0) && net.drives(1) && net.host.player_count() == 2);
}

/// One household asks more often than all together may, and another one gets in within the same second.
#[test]
fn one_household_cant_use_up_all_answers() {
    let mut host = Host::new(settings(), world(), [5, 6], 0);
    for number in 0..6000 {
        host.hear(500_000, Address { port: number as u16, ..stranger(1) }, &hello(number));
    }
    assert!(host.take_packets().len() == 50 && host.take_counts().too_many == 5950);
    assert!(enter(&mut host, 500_001, stranger(2), 1, 0).is_some());
}

fn play(connection: u64, epoch: u32) -> Vec<u8> {
    let mut blocks = [None; wire::BLOCKS];
    blocks[0] = Some([ControlInput::NONE; wire::BLOCK]);
    let inputs = wire::Inputs { first: 1 << 20, blocks };
    ToServer::Play(Play { connection, epoch, board: 0, wants_exact: false, is_ready: false, wish: Wish::None, inputs }).write()
}

/// Whoever writes a player's address on packets doesn't use up what the player may send.
#[test]
fn nobody_speaks_for_another_one() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    let address = net.seats[0].address;
    net.host.take_counts();
    for _ in 0..12 * SECOND {
        net.host.hear(net.now, address, &[0]);
        net.host.hear(net.now, address, &play(9, 0));
        net.host.hear(net.now, address, &hello(3));
        net.pass();
    }
    assert!(net.drives(0) && net.host.take_counts().late == 0 && net.guest(0).counts().corrections == 0);
    assert!(!net.has_note(|note| matches!(note, Note::Left { .. })));
}

#[test]
fn a_player_may_send_so_much() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    let connection = net.player(0).unwrap().connection;
    net.host.take_counts();
    for _ in 0..500 {
        net.host.hear(net.now, net.seats[0].address, &play(connection, 77));
    }
    let count = net.host.take_counts().too_many;
    assert!((300..=370).contains(&count), "{count}");
}

/// A household that comes and goes all the time gets eight places in ten seconds, and others get in meanwhile.
#[test]
fn coming_and_going_has_a_limit() {
    for is_back in [false, true] {
        let mut host = Host::new(settings(), world(), [5, 6], 0);
        let (mut times, mut last) = (0, 0);
        for i in 1..3000_u64 {
            let now = i * 10_000;
            host.advance(now);
            let old = if is_back { last } else { 0 };
            if let Some(connection) = enter(&mut host, now, stranger(1), i, old) {
                (times, last) = (times + 1, connection);
            }
            if i % 1000 == 500 {
                assert!(enter(&mut host, now, stranger(i), i, 0).is_some());
            }
        }
        assert!(times >= 8 && times <= 3 * 8, "{times}");
        let notes = host.take_notes().len();
        assert!(notes < 100, "{notes}");
    }
}

/// Twelve with long setups need a board of several packets, and one of them changes something in every packet.
#[test]
fn a_restless_player_doesnt_hide_the_board() {
    let mut net = Net::new(Settings { practice_minutes: 1, ..settings() });
    let mut random = Random(5);
    let mut setup: Values = [None; 8];
    let car = net.world.garage.car().clone();
    for _ in 0..2000 {
        let near = |i: usize, random: &mut Random| car_file::Value::ALL[i].of(&car) * (0.9 + random.below(200) as f64 / 1000.0);
        let fitted = net.host.fitted(&std::array::from_fn(|i| Some(near(i, &mut random)))).values;
        if fitted.iter().flatten().count() > setup.iter().flatten().count() {
            setup = fitted;
        }
    }
    for i in 0..11 {
        net.join_with("sixteen letters!", CALM, home(i), setup);
        net.seats[i].guest.watch(false);
        net.run(100);
    }
    for player in net.host.players.iter_mut().flatten() {
        player.best = Some(1 << 40);
        player.last = Some(tb_types::LapTime { ticks: 1 << 40, is_valid: true });
    }
    let late = net.join_with("late", CALM, home(20), setup);
    let mut has = None;
    for time in 0..5 * SECOND {
        if time % 16 == 0 {
            net.seats[0].guest.set_ready(time / 32 % 2 == 0);
        }
        net.pass();
        if has.is_none() && net.guest(late).board().is_some() {
            has = Some(time);
        }
    }
    assert!(has.is_some_and(|time| time < SECOND), "{has:?}");
    let board = net.guest(late).board().unwrap();
    assert!(board.players.len() == 12 && wire::Parts::cut(&board.write()).len() > 1);
}

/// What would be old on arrival isn't sent.
#[test]
fn a_server_that_catches_up_sends_only_the_latest() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    let before = net.host.tick();
    net.host.advance(net.now + 900_000);
    assert!(net.host.tick() == before + 900);
    let count = net.host.take_packets().len();
    assert!((1..=4).contains(&count), "{count}");
}
