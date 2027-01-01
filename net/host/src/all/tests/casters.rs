//! Those who broadcast. Each row of the table for them in `docs/BROADCASTING.md`, and what strangers may try.

use guest::{Stage as Online, Why};
use tb_types::Lap;
use wire::{Drive, Play, Proof, ToPlayer, ToServer, Wish};

use super::*;

fn four() -> Settings {
    Settings { most_casters: 4, ..settings() }
}

fn locked() -> Settings {
    Settings { caster_code: Some(String::from("falken-2026")), ..settings() }
}

/// What the server has of this caster.
fn caster(net: &Net, seat: usize) -> Option<&Caster> {
    net.host.casters.iter().flatten().find(|caster| caster.address == net.seats[seat].address)
}

fn a_play(connection: u64, wish: Wish) -> Vec<u8> {
    let mut blocks = [None; wire::BLOCKS];
    blocks[0] = Some([ControlInput { throttle: 1.0, ..ControlInput::NONE }; wire::BLOCK]);
    let inputs = wire::Inputs { first: 1 << 20, blocks };
    ToServer::Play(Play { connection, epoch: 1, board: 0, wants_exact: true, is_ready: true, wish, inputs }).write()
}

/// Asks from this address, and gives the last answer.
fn ask(host: &mut Host, now: u64, from: Address, number: u64, old: u64, role: Role) -> Option<ToPlayer> {
    host.hear(now, from, &ToServer::Hello { number, version: String::from("test") }.write());
    let proof = host.take_packets().iter().find_map(|(_, bytes)| match ToPlayer::read(bytes) {
        Some(ToPlayer::Proof(Proof { proof, .. })) => Some(proof),
        _ => None,
    })?;
    host.hear(now, from, &ToServer::Join { number, proof, old, name: String::from("Eve"), role }.write());
    host.take_packets().last().and_then(|(_, bytes)| ToPlayer::read(bytes))
}

fn refusal(answer: Option<ToPlayer>) -> Option<Refusal> {
    match answer {
        Some(ToPlayer::Refused { why, .. }) => Some(why),
        _ => None,
    }
}

fn accepted(answer: Option<ToPlayer>) -> Option<(u64, Option<u8>)> {
    match answer {
        Some(ToPlayer::Accepted { connection, place, .. }) => Some((connection, place)),
        _ => None,
    }
}

fn with(code: &str) -> Role {
    Role::Caster(String::from(code))
}

/// All places and the whole household are taken, and four more broadcast from there. A fifth one can't.
#[test]
fn casters_take_no_places_of_drivers() {
    let mut net = Net::new(Settings { most_players: 3, most_per_address: 3, ..four() });
    let here = |port: u16| Address { port, ..home(0) };
    for i in 0..3 {
        net.join_with("Anna", CALM, here(i), [None; 8]);
        net.run(SECOND);
    }
    for i in 3..8 {
        net.ask("Anna", CALM, here(i), with(""));
        net.run(300);
    }
    assert!((3..7).all(|seat| net.is_online(seat) && net.guest(seat).place().is_none()));
    assert!(net.is_offline(7, Why::Refused(Refusal::CastersFull)));
    assert!(net.host.player_count() == 3 && net.host.caster_count() == 4 && (0..3).all(|seat| net.drives(seat)));
    net.run(SECOND);
    for seat in 0..7 {
        let board = net.guest(seat).board().unwrap();
        assert!(board.casters == 4 && board.players.len() == 3);
        assert!(net.guest(seat).others().count() == if seat < 3 { 2 } else { 3 } && net.guest(seat).has_car() == (seat < 3));
    }
    // One leaves, and the next one gets in.
    net.seats[4].guest.leave();
    net.cast("Clara", CALM, "");
    net.run(300);
    assert!(net.is_online(8) && net.host.caster_count() == 4);
    assert!(net.has_note(|note| *note == Note::CasterLeft { name: String::from("Anna"), why: Leaving::Goodbye }));
}

#[test]
fn a_server_without_such_places_says_so() {
    let mut net = Net::new(Settings { most_casters: 0, ..settings() });
    net.cast("Anna", CALM, "");
    net.run(300);
    assert!(net.is_offline(0, Why::Refused(Refusal::CastersFull)) && net.host.caster_count() == 0);
}

/// Each car is where the server has it, whatever the net does, and none of it is taken for old or for the future.
#[test]
fn a_caster_sees_all_cars_where_they_are() {
    for (weather, limit) in [(CALM, 0.03), (ROUGH, 0.15), (Weather { delay: 75_000, ..CALM }, 0.05)] {
        let mut net = Net::new(four());
        for name in ["Anna", "Berta"] {
            net.join(name, CALM);
            net.run(3 * SECOND);
        }
        net.seats.iter_mut().for_each(|seat| seat.guest.watch(false));
        let seat = net.cast("Clara", weather, "");
        net.run(4 * SECOND);
        let place = net.place(1);
        let mut truth: Vec<(u64, math::Vec3)> = Vec::new();
        let mut off = Vec::new();
        for _ in 0..4 * SECOND {
            net.pass();
            truth.push((net.host.tick(), net.host.state(place).unwrap().chassis.position));
            let guest = net.guest(seat);
            assert!(guest.others().count() == 2 && guest.tick() <= net.host.tick() + 5, "{} {}", guest.tick(), net.host.tick());
            // It is behind the server, by the way of the packets and no more than it has to be.
            assert!(guest.tick() + weather.delay / 1000 + 40 > net.host.tick());
            let car = guest.others().find(|car| car.place == place).unwrap();
            assert!(car.visibility == 1.0);
            if let Some((_, at)) = truth.iter().rev().find(|(tick, _)| *tick == guest.tick()) {
                off.push((*at - car.snapshot.body.position).length());
            }
        }
        off.sort_by(f64::total_cmp);
        assert!(off.len() > 3500 && off[off.len() * 99 / 100] < limit, "{}", off[off.len() * 99 / 100]);
    }
}

/// They don't keep the server awake, and hear from it once a second. Then somebody comes to drive, much later.
#[test]
fn the_server_rests_while_only_casters_are_there() {
    let mut net = Net::new(four());
    let seat = net.cast("Clara", CALM, "");
    net.run(SECOND);
    assert!(net.is_online(seat) && net.host.phase() == Phase::Empty && net.host.due().is_none() && net.host.tick() == 0);
    assert!(net.guest(seat).board().is_some_and(|board| board.phase == Phase::Empty && board.casters == 1));
    net.join("Anna", CALM);
    net.run(3 * SECOND);
    assert!(net.guest(seat).others().count() == 1);
    net.seats[1].guest.leave();
    net.run(100);
    assert!(net.host.phase() == Phase::Empty);
    let tick = net.host.tick();
    for _ in 0..200 {
        net.run(SECOND);
        assert!(net.is_online(seat) && net.guest(seat).others().count() == 0);
        assert!(net.guest(seat).board().is_some_and(|board| board.phase == Phase::Empty && board.players.is_empty()));
    }
    assert!(net.host.tick() == tick);
    net.join("Berta", CALM);
    net.run_until(300, |net| net.guest(seat).others().count() == 1);
    net.run(100);
    assert!(net.guest(seat).tick().abs_diff(net.host.tick()) < 60, "{} {}", net.guest(seat).tick(), net.host.tick());
    assert!(!net.has_note(|note| matches!(note, Note::Stalled { .. } | Note::CasterBack { .. })));
}

/// One sign each second for each of them, and not more.
#[test]
fn a_resting_server_says_little() {
    let mut host = Host::new(four(), world(), [5, 6], 0);
    let (connection, _) = accepted(ask(&mut host, 0, home(1), 1, 0, with(""))).unwrap();
    let mut packets = 0;
    for i in 1..1000_u64 {
        let now = i * 20_000;
        host.hear(now, home(1), &ToServer::Watch { connection, board: 1 }.write());
        host.advance(now);
        packets += host.take_packets().len();
    }
    assert!((19..=22).contains(&packets), "{packets}");
}

/// Inputs, readiness, setups and wishes of a caster are nothing, and they aren't a sign of life either.
#[test]
fn a_caster_cant_drive() {
    for wish in [Wish::None, Wish::PutBack, Wish::Restart, Wish::Setup { number: 1, values: [None; 8] }] {
        let mut net = Net::new(Settings { practice_minutes: 1, ..four() });
        net.join("Anna", CALM);
        let seat = net.cast("Clara", CALM, "");
        net.run(SECOND);
        let (address, connection) = (net.seats[seat].address, caster(&net, seat).unwrap().connection);
        net.seats[seat].is_frozen = true;
        net.host.take_counts();
        for _ in 0..49 {
            net.host.hear(net.now, address, &a_play(connection, wish.clone()));
            net.run(100);
        }
        // The server doesn't answer, or else the game would join again.
        assert!(net.host.take_counts().strange == 49 && net.host.player_count() == 1);
        assert!(net.host.players[1..].iter().all(|player| player.is_none()));
        net.run(100);
        assert!(net.host.caster_count() == 0 && net.has_note(|note| matches!(note, Note::CasterLeft { why: Leaving::Silent, .. })));
        assert!(net.host.phase() == Phase::Practice && net.drives(0));
    }
}

/// Nor can a driver keep their place in the way of a caster.
#[test]
fn a_driver_cant_only_watch() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    net.join("Berta", CALM);
    net.run(SECOND);
    let (address, connection) = (net.seats[0].address, net.player(0).unwrap().connection);
    net.seats[0].is_frozen = true;
    net.host.take_counts();
    for _ in 0..51 {
        net.host.hear(net.now, address, &ToServer::Watch { connection, board: 1 }.write());
        net.run(100);
    }
    let counts = net.host.take_counts();
    assert!(net.host.player_count() == 1 && counts.strange >= 49);
}

/// One driver alone and a caster are no race, and the drivers don't wait for a caster to be ready.
#[test]
fn a_race_doesnt_know_casters() {
    let mut net = Net::new(Settings { practice_minutes: 1, race_laps: 1, ..four() });
    net.join("Anna", CALM);
    let seat = net.cast("Clara", CALM, "");
    net.seats[0].guest.set_ready(true);
    net.seats[seat].guest.set_ready(true);
    net.run(62 * SECOND);
    assert!(net.host.phase() == Phase::Practice);
    net.join("Berta", CALM);
    net.seats[2].guest.set_ready(true);
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race);
    // The connection breaks in the race. A driver's place would be kept.
    net.seats[seat].is_cut = true;
    net.run(5100);
    assert!(net.host.caster_count() == 0);
    net.seats[seat].is_cut = false;
    net.run_until(2 * SECOND, |net| net.is_online(seat));
    net.run(SECOND);
    let caster = net.guest(seat);
    assert!(caster.others().count() == 2 && caster.standings().len() == 2 && caster.board().unwrap().phase == Phase::Race);
    // Both drivers leave the race.
    net.seats[0].guest.leave();
    net.seats[2].guest.leave();
    net.run(50);
    assert!(net.host.phase() == Phase::Empty && net.is_online(seat));
}

/// Every car drives to the last bit as if no caster was there.
#[test]
fn drivers_dont_notice_casters() {
    let race = |has_casters: bool| {
        let mut net = Net::new(Settings { practice_minutes: 1, race_laps: 1, ..four() });
        for name in ["Anna", "Berta", "Clara"] {
            net.join(name, CALM);
            net.run(2 * SECOND);
        }
        if has_casters {
            (0..4).for_each(|_| {
                net.cast("Dora", CALM, "");
            });
        }
        for seat in &mut net.seats {
            seat.guest.watch(false);
            seat.guest.set_ready(true);
        }
        net.run(20 * SECOND);
        assert!(net.host.phase() == Phase::Race && net.host.caster_count() == if has_casters { 4 } else { 0 });
        let counts = net.host.take_counts();
        let corrections: Vec<u64> = (0..3).map(|seat| net.guest(seat).counts().corrections).collect();
        let cars: Vec<u64> = (0..3).map(|place| sim::hash(net.host.state(place).unwrap())).collect();
        (net.host.tick(), counts.late, corrections, cars)
    };
    assert!(race(true) == race(false));
}

#[test]
fn a_code_keeps_strangers_out() {
    let mut net = Net::new(locked());
    for code in ["", "falken-2025", "falken-202", "falken-20266", "FALKEN-2026", "falken-2026"] {
        let seat = net.cast("Anna", CALM, code);
        net.run(300);
        if code == "falken-2026" {
            assert!(net.is_online(seat));
        } else {
            assert!(net.is_offline(seat, Why::Refused(Refusal::Code)), "{code}");
        }
    }
    // Drivers need none, and without one any is fine.
    net.join("Berta", CALM);
    net.run(300);
    assert!(net.drives(6));
    let mut net = Net::new(settings());
    net.cast("Anna", CALM, "any");
    net.run(300);
    assert!(net.is_online(0));
}

/// Then even the right one has to wait, but only from there, and only for a while.
#[test]
fn a_household_has_five_guesses() {
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    let start = 100_000_000;
    let mut number = 0;
    let mut answer = |host: &mut Host, time: u64, from: Address, code: &str| {
        number += 1;
        ask(host, start + time, from, number, 0, with(code))
    };
    // Each from another port.
    let here = |port: u16| Address { port, ..home(1) };
    for i in 0..5 {
        assert!(refusal(answer(&mut host, i * 1000, here(i as u16), "wrong")) == Some(Refusal::Code));
    }
    for i in 5..30 {
        let code = if i % 2 == 0 { "falken-2026" } else { "wrong" };
        assert!(refusal(answer(&mut host, i * 300_000, here(i as u16), code)) == Some(Refusal::TooManyCodes));
    }
    assert!(accepted(answer(&mut host, 9_000_000, home(2), "falken-2026")).is_some());
    // Those that weren't looked at don't count, or else a game that keeps asking would never get in.
    assert!(accepted(answer(&mut host, 10_005_000, here(1), "falken-2026")).is_some());
    // Somebody who drives from there has nothing to do with it.
    for i in 0..9 {
        answer(&mut host, 21_000_000, here(100 + i), "wrong");
    }
    assert!(accepted(ask(&mut host, start + 21_000_001, here(9), 999, 0, Role::Driver { setup: [None; 8], livery: 0 })).is_some());
}

/// With the number of the old connection, the place is theirs again, from anywhere and at once. It is no key for
/// anything else.
#[test]
fn a_caster_comes_back() {
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    let driver = Role::Driver { setup: [None; 8], livery: 0 };
    let (old, place) = accepted(ask(&mut host, 0, home(1), 1, 0, with("falken-2026"))).unwrap();
    assert!(place.is_none());
    let (new, _) = accepted(ask(&mut host, 1000, home(2), 2, old, with(""))).unwrap();
    assert!(new != old && host.caster_count() == 1);
    // The number has changed with it.
    assert!(refusal(ask(&mut host, 2000, home(1), 3, old, with(""))) == Some(Refusal::Code));
    // As a driver, it is a driver's place like any other, and the caster stays.
    let (drives, place) = accepted(ask(&mut host, 3000, home(3), 4, new, driver.clone())).unwrap();
    assert!(place == Some(0) && host.caster_count() == 1 && host.player_count() == 1);
    // And a driver's number opens no place of casters.
    assert!(refusal(ask(&mut host, 4000, home(4), 5, drives, with(""))) == Some(Refusal::Code));
    assert!(host.caster_count() == 1 && host.player_count() == 1);
}

/// One address is one game, which either drives or broadcasts. With a wrong code nothing changes.
#[test]
fn one_wants_to_drive_after_all() {
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    let driver = Role::Driver { setup: [None; 8], livery: 0 };
    assert!(accepted(ask(&mut host, 0, home(1), 1, 0, with("falken-2026"))).is_some());
    assert!(accepted(ask(&mut host, 1000, home(1), 2, 0, driver.clone())).is_some_and(|(_, place)| place == Some(0)));
    assert!(host.caster_count() == 0 && host.player_count() == 1);
    assert!(refusal(ask(&mut host, 2000, home(1), 3, 0, with("wrong"))) == Some(Refusal::Code));
    assert!(host.caster_count() == 0 && host.player_count() == 1);
    assert!(accepted(ask(&mut host, 3000, home(1), 4, 0, with("falken-2026"))).is_some());
    assert!(host.caster_count() == 1 && host.player_count() == 0);
    // Where there is no place for them, they keep the one that they have.
    assert!(accepted(ask(&mut host, 4000, home(2), 5, 0, with("falken-2026"))).is_some());
    assert!(accepted(ask(&mut host, 5000, home(3), 6, 0, driver)).is_some());
    assert!(refusal(ask(&mut host, 6000, home(3), 7, 0, with("falken-2026"))) == Some(Refusal::CastersFull));
    assert!(host.caster_count() == 2 && host.player_count() == 1);
}

/// The game itself leaves and joins, in both directions.
#[test]
fn the_game_changes_sides() {
    let mut net = Net::new(settings());
    let seat = net.cast("Anna", CALM, "");
    net.run(SECOND);
    net.seats[seat].guest.leave();
    net.join_with("Anna", CALM, home(9), [None; 8]);
    net.run(500);
    assert!(net.drives(1) && net.host.caster_count() == 0);
}

#[test]
fn a_new_start_of_the_server_brings_casters_back() {
    let mut net = Net::new(locked());
    net.join("Anna", CALM);
    let seat = net.cast("Clara", ROUGH, "falken-2026");
    net.run(4 * SECOND);
    net.start_anew();
    assert!(net.host.caster_count() == 0);
    net.run_until(2 * SECOND, |net| net.host.caster_count() == 1 && net.guest(seat).others().count() == 1);
    // The same while nobody drives.
    net.seats[0].guest.leave();
    net.run(2 * SECOND);
    net.start_anew();
    net.run_until(3 * SECOND, |net| net.host.caster_count() == 1);
    // And with another code.
    net.host.settings.caster_code = Some(String::from("another one"));
    net.start_anew();
    net.run(2 * SECOND);
    assert!(net.is_offline(seat, Why::Refused(Refusal::Code)));
}

#[test]
fn casters_need_the_same_version() {
    let mut net = Net::new(settings());
    net.world.version = String::from("other");
    let seat = net.cast("Clara", CALM, "");
    net.run(300);
    assert!(net.is_offline(seat, Why::OtherVersion(String::from("test"))) && net.host.caster_count() == 0);
}

/// Two seconds without a packet, and then twenty.
#[test]
fn a_lost_line_comes_back() {
    let mut net = Net::new(settings());
    net.join("Anna", CALM);
    let seat = net.cast("Clara", CALM, "");
    net.run(3 * SECOND);
    let connection = caster(&net, seat).unwrap().connection;
    net.seats[seat].is_cut = true;
    net.run(3 * SECOND);
    assert!(*net.guest(seat).stage() == Online::Lost);
    net.seats[seat].is_cut = false;
    net.run(100);
    assert!(net.is_online(seat) && caster(&net, seat).unwrap().connection == connection);
    net.seats[seat].is_cut = true;
    net.run(20 * SECOND);
    assert!(net.host.caster_count() == 0);
    net.seats[seat].is_cut = false;
    net.run_until(SECOND, |net| net.is_online(seat) && net.guest(seat).others().count() == 1);
}

/// A caster whose computer stood still, also for long, shows the present afterwards.
#[test]
fn a_caster_catches_up() {
    for time in [100, 600, 4000] {
        let mut net = Net::new(settings());
        net.join("Anna", CALM);
        let seat = net.cast("Clara", CALM, "");
        net.run(3 * SECOND);
        net.seats[seat].is_frozen = true;
        net.run(time);
        net.seats[seat].is_frozen = false;
        net.run(500);
        let (tick, now) = (net.guest(seat).tick(), net.host.tick());
        assert!(tick <= now && tick + 60 > now && net.guest(seat).others().count() == 1, "{time}: {tick} {now}");
    }
}

/// What the board says of laps and sectors is what the server's own clock has, to the tick.
#[test]
fn the_board_has_the_servers_times() {
    let mut net = Net::new(Settings { practice_minutes: 1, race_laps: 1, ..settings() });
    net.join("Anna", CALM);
    net.join("Berta", CALM);
    let seat = net.cast("Clara", CALM, "");
    for seat in &mut net.seats {
        seat.guest.watch(false);
        seat.guest.set_ready(true);
    }
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race);
    let (mut versions, mut running, mut ended, mut spoilt) = (0, 0, 0, 0);
    let mut last_board = None;
    loop {
        net.pass();
        if net.host.phase() != Phase::Race {
            break;
        }
        let board = net.host.board();
        for entry in &board.players {
            let Some(player) = net.host.players[entry.place as usize].as_ref() else { panic!("they left") };
            let details = player.timer.details();
            assert!(entry.last_sectors == details.last && entry.timed as u64 == details.laps && entry.sectors == details.current);
            match (player.laps.lap, entry.drive) {
                (Lap::Timed { ticks, sector, is_valid }, Drive::Timed { since, sector: s, is_valid: v, .. }) => {
                    assert!(net.host.tick() - since == ticks && s as u32 == sector && v == is_valid);
                    running += 1;
                    spoilt += !is_valid as u32;
                }
                (Lap::Out, Drive::Out) | (Lap::None, Drive::None) => {}
                other => panic!("{other:?}"),
            }
            if entry.timed > 0 {
                assert!(entry.last_sectors.as_slice().iter().sum::<u64>() == entry.last.unwrap().ticks);
                ended += 1;
            }
            if let Some(best) = entry.best {
                assert!(entry.best_sectors.as_slice().iter().sum::<u64>() == best);
            }
        }
        versions += (last_board.as_ref() != Some(&board)) as u32;
        last_board = Some(board);
    }
    assert!(running > 20_000 && ended > 100 && spoilt < running, "{running} {ended} {spoilt}");
    // It changes when something happens, and not with every tick.
    assert!(versions < 60, "{versions}");
    // The caster has the same, and nobody is on a timed lap any more.
    net.run(200);
    let board = net.guest(seat).board().unwrap();
    assert!(board.players == net.host.board().players && board.phase == Phase::Results);
    assert!(board.players.iter().all(|entry| entry.drive == Drive::None && entry.timed >= 1));
    let still = net.host.board();
    net.run(5 * SECOND);
    assert!(net.host.board() == still);
}

/// Who knows a caster's connection, or many of them, sends whatever the format allows, and damaged ones too.
#[test]
fn casters_can_only_spoil_their_own_picture() {
    let mut net = Net::new(Settings { practice_minutes: 1, race_laps: 1, ..four() });
    let mut random = Random(80);
    for name in ["Anna", "Berta"] {
        net.join(name, CALM);
        net.run(2 * SECOND);
        let seat = net.seats.len() - 1;
        net.seats[seat].guest.watch(false);
        net.seats[seat].guest.set_ready(true);
    }
    for _ in 0..4 {
        net.cast("Eve", CALM, "");
        net.run(200);
    }
    let good = net.seats.len() - 1;
    let bad: Vec<(Address, u64)> = (2..good).map(|seat| (net.seats[seat].address, caster(&net, seat).unwrap().connection)).collect();
    for seat in 2..good {
        net.seats[seat].is_frozen = true;
    }
    net.host.take_counts();
    for time in 0..15 * SECOND {
        for (from, connection) in &bad {
            let connection = *connection;
            let mut bytes = match random.below(8) {
                0 => a_play(connection, Wish::Setup { number: random.next() as u32, values: [Some(random.next() as f64); 8] }),
                1 => a_play(connection, Wish::Restart),
                _ => ToServer::Watch { connection, board: random.next() as u32 }.write(),
            };
            if random.below(4) == 0 {
                let at = random.below(bytes.len() as u64) as usize;
                bytes[at] = random.next() as u8;
            }
            net.host.hear(net.now, *from, &bytes);
        }
        net.pass();
        if time % SECOND == 0 {
            assert!(net.host.player_count() == 2);
        }
    }
    let counts = net.host.take_counts();
    assert!(counts.late == 0 && counts.too_many > 0 && counts.strange > 0 && counts.damaged > 0);
    assert!(net.drives(0) && net.drives(1) && net.host.caster_count() == 4 && net.is_online(good));
    assert!(net.guest(good).others().count() == 2 && net.has_note(|note| *note == Note::Phase(Phase::Race)));
}

/// Thousands of households guess at the code, faster than the server answers. One who knows it gets in within the time
/// that a game asks for, none of the others does, and the server's memory doesn't grow.
#[test]
fn guessing_keeps_nobody_out() {
    let mut net = Net::new(locked());
    net.join("Anna", CALM);
    net.run(2 * SECOND);
    let mut random = Random(81);
    // With good proofs, which anybody gets for their own address.
    let from = |i: u64| {
        let mut ip = [0; 16];
        ip[..8].copy_from_slice(&(0x2001_0000_0000_0000 + i).to_be_bytes());
        Address { ip, port: 7 }
    };
    let mut seat = None;
    net.host.take_counts();
    for time in 0..12 * SECOND {
        for _ in 0..3 {
            let from = from(random.below(3000));
            let code = format!("falken-{}", random.below(2000));
            let proof = net.host.keys.proof(&from.words(), net.now / 10_000_000);
            let join = ToServer::Join { number: random.next(), proof, old: random.next(), name: String::from("Eve"), role: with(&code) };
            net.host.hear(net.now, from, &join.write());
        }
        assert!(net.host.caster_count() <= seat.is_some() as usize);
        if time == 8 * SECOND {
            seat = Some(net.cast("Clara", CALM, "falken-2026"));
        }
        net.pass();
    }
    assert!(net.is_online(seat.unwrap()) && net.drives(0) && net.host.take_counts().late == 0);
    assert!(net.host.door.remembered() <= 1024 + 64);
}

/// A household that comes and goes all the time, with the right code or with the old number.
#[test]
fn casters_come_and_go_with_a_limit() {
    for is_back in [false, true] {
        let mut host = Host::new(settings(), world(), [5, 6], 0);
        let (mut times, mut last) = (0, 0);
        for i in 1..3000_u64 {
            let now = i * 10_000;
            host.advance(now);
            let old = if is_back { last } else { 0 };
            if let Some((connection, _)) = accepted(ask(&mut host, now, home(1), i, old, with(""))) {
                (times, last) = (times + 1, connection);
            }
        }
        assert!(times >= 8 && times <= 3 * 8, "{times}");
        // Its driver isn't held up by that.
        assert!(accepted(ask(&mut host, 30_000_001, home(1), 1, 0, Role::Driver { setup: [None; 8], livery: 0 })).is_some());
    }
}

/// A bad server, which lets a caster in and then sends anything, also a car of their own.
#[test]
fn a_bad_server_does_a_caster_no_harm() {
    let World { version, car, content, garage, track, .. } = world();
    let mut random = Random(82);
    for round in 0..12 {
        let request = guest::Request { name: String::from("Clara"), version: version.clone(), content, role: with("") };
        let mut game = guest::Guest::new(request, guest::World { garage: garage.clone(), track: track.clone() }, 5, 0);
        let packets = game.take_packets();
        let Some(ToServer::Hello { number, .. }) = ToServer::read(&packets[0].1) else { panic!("no hello") };
        let proof = Proof { number, version: version.clone(), content, car: car.clone(), track: String::new(), name: String::new(), players: 0, most_players: 0, proof: 1, minute: 900, is_listed: false };
        game.hear(1000, 0, &ToPlayer::Proof(proof).write());
        // A place among the cars is no answer to a caster.
        game.hear(1000, 0, &ToPlayer::Accepted { number, connection: 9, place: Some(3), tick: 0 }.write());
        assert!(*game.stage() == Online::Asking);
        let tick = if round % 3 == 0 { u64::MAX / 4 - 1 } else { random.below(1 << 50) };
        game.hear(2000, 0, &ToPlayer::Accepted { number, connection: 9, place: None, tick }.write());
        assert!(*game.stage() == Online::Online);
        game.take_packets();
        let mut shown = 0;
        // Then it says that nobody is there, and sends cars all the same.
        let is_resting = round % 4 == 1;
        for now in 3..1500 {
            let now = now * 1000;
            for _ in 0..2 {
                let is_wild = now > 700_000 && random.below(4) == 0;
                let tick = if is_wild { random.next() >> random.below(60) } else { (game.tick() + random.below(80)).saturating_sub(40) };
                let tick = tick.min(u64::MAX / 4);
                let state = sim::initial(garage.car());
                let own = Some(wire::Own { epoch: random.below(3) as u32, hash: random.next(), is_apart: false });
                let kept = wire::Kept { connection: 9, tick, epoch: 1, input: ControlInput::NONE, state };
                if random.below(3) == 0 {
                    game.hear(now, 0, &ToPlayer::Exact(Box::new(kept)).write());
                }
                if random.below(8) == 0 {
                    let phase = if is_resting { Phase::Empty } else { Phase::Practice };
                    let mut bytes = wire::Board { phase, ..Host::new(four(), world(), [1, 2], 0).board() }.write();
                    let at = random.below(bytes.len() as u64) as usize;
                    bytes[at] = random.next() as u8;
                    let version = random.next() as u32;
                    game.hear(now, 0, &ToPlayer::Board { connection: 9, version, part: 0, count: 1, bytes }.write());
                }
                let car = |place: u8, random: &mut Random| wire::Other {
                    place,
                    epoch: 1,
                    is_apart: random.below(2) == 0,
                    car: if random.below(4) == 0 {
                        std::array::from_fn(|_| random.next() as u8)
                    } else {
                        wire::car_bytes(&state, &ControlInput::NONE)
                    },
                };
                let others = (0..12).map(|place| car(place, &mut random)).collect();
                let margin = Some(wire::Margin { first: random.next(), ticks: random.next() as i32 });
                let lap = Lap::Timed { ticks: 0, sector: 1, is_valid: true };
                let news = wire::News { connection: 9, tick, board: 1, margin, own, lap, rules: wire::Rules::NONE, others, standings: Vec::new() };
                game.hear(now, 0, &ToPlayer::News(news).write());
            }
            let due = game.pass(now);
            assert!(due <= 500);
            for _ in 0..due {
                game.drive(&ControlInput { throttle: 1.0, ..ControlInput::NONE });
            }
            for _ in 0..4 {
                game.work();
            }
            assert!(!game.has_car() && game.place().is_none());
            for other in game.others() {
                shown += 1;
                assert!(other.snapshot.body.position.is_finite());
            }
            game.take_packets().iter().for_each(|(_, bytes)| {
                assert!(matches!(ToServer::read(bytes), Some(ToServer::Watch { connection: 9, .. })));
            });
        }
        assert!(shown > 100 || is_resting, "round {round}: {shown}");
    }
}

/// Only the connection's number from its own address counts, for staying as well as for leaving.
#[test]
fn a_caster_is_known_by_address_and_number() {
    let mut host = Host::new(four(), world(), [5, 6], 0);
    let (connection, _) = accepted(ask(&mut host, 0, home(1), 1, 0, with(""))).unwrap();
    for (from, number) in [(home(1), connection ^ 1), (home(2), connection), (Address { port: 9, ..home(1) }, connection)] {
        host.hear(3_000_000, from, &ToServer::Watch { connection: number, board: 5 }.write());
        host.hear(3_000_000, from, &ToServer::Leave { connection: number }.write());
        let caster = host.casters.iter().flatten().next().unwrap();
        assert!(caster.heard == 0 && caster.board == 0);
    }
    host.hear(3_000_000, home(1), &ToServer::Watch { connection, board: 0 }.write());
    host.advance(6_000_000);
    assert!(host.caster_count() == 1);
    host.hear(6_000_000, home(1), &ToServer::Leave { connection }.write());
    assert!(host.caster_count() == 0);
}

#[test]
fn a_caster_and_who_wants_to_be_one_may_send_so_much() {
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    let (connection, _) = accepted(ask(&mut host, 0, home(1), 1, 0, with("falken-2026"))).unwrap();
    host.take_counts();
    for _ in 0..300 {
        host.hear(2_000_000, home(1), &ToServer::Watch { connection, board: 0 }.write());
    }
    assert!(host.take_counts().too_many == 100);
    host.take_packets();
    for number in 0..60 {
        let proof = host.keys.proof(&home(2).words(), 0);
        let join = ToServer::Join { number, proof, old: 0, name: String::from("Eve"), role: with("wrong") };
        host.hear(2_000_000, home(2), &join.write());
    }
    assert!(host.take_packets().len() == 50);
}

/// Each address of an IPv6 network is as good as any other, so they have their guesses together.
#[test]
fn a_network_has_its_guesses_together() {
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    let from = |last: u8| {
        let mut ip = [0; 16];
        (ip[0], ip[15]) = (0x20, last);
        Address { ip, port: 7 }
    };
    for i in 0..5 {
        assert!(refusal(ask(&mut host, 0, from(i), i as u64, 0, with("wrong"))) == Some(Refusal::Code));
    }
    assert!(refusal(ask(&mut host, 0, from(5), 5, 0, with("falken-2026"))) == Some(Refusal::TooManyCodes));
    assert!(accepted(ask(&mut host, 0, home(1), 6, 0, with("falken-2026"))).is_some());
}

/// A game repeats its wish until it hears an answer. Another code with the same number is another guess, though.
#[test]
fn a_repeated_code_is_one_guess() {
    let mut net = Net::new(locked());
    let far = Weather { delay: 300_000, ..CALM };
    for _ in 0..4 {
        let seat = net.ask("Anna", far, home(0), with("falken-2025"));
        net.run(2 * SECOND);
        assert!(net.is_offline(seat, Why::Refused(Refusal::Code)));
        net.seats.clear();
    }
    net.ask("Anna", far, home(0), with("falken-2026"));
    net.run(2 * SECOND);
    assert!(net.is_online(0));
    let mut host = Host::new(locked(), world(), [5, 6], 0);
    for i in 0..5 {
        assert!(refusal(ask(&mut host, 0, home(1), 1, 0, with(&format!("guess {i}")))) == Some(Refusal::Code));
    }
    assert!(refusal(ask(&mut host, 0, home(1), 1, 0, with("guess 5"))) == Some(Refusal::TooManyCodes));
}

/// Neither side counts in the other one's limits, nor in what a stranger hears.
#[test]
fn casters_and_drivers_count_apart() {
    let mut host = Host::new(Settings { most_casters: 9, most_players: 4, most_per_address: 4, ..settings() }, world(), [5, 6], 0);
    let here = |port: u16| Address { port, ..home(1) };
    for i in 0..4 {
        assert!(accepted(ask(&mut host, 0, here(i), i as u64, 0, with(""))).is_some());
    }
    assert!(refusal(ask(&mut host, 0, here(4), 4, 0, with(""))) == Some(Refusal::CastersFull), "there are four places");
    host.hear(0, home(2), &ToServer::Hello { number: 1, version: String::from("test") }.write());
    let answer = host.take_packets().last().and_then(|(_, bytes)| ToPlayer::read(bytes));
    assert!(matches!(answer, Some(ToPlayer::Proof(Proof { players: 0, most_players: 4, .. }))));
    let driver = Role::Driver { setup: [None; 8], livery: 0 };
    for i in 5..9 {
        assert!(accepted(ask(&mut host, 0, here(i), i as u64, 0, driver.clone())).is_some());
    }
    // Who can't drive goes on broadcasting.
    assert!(refusal(ask(&mut host, 0, here(0), 9, 0, driver)) == Some(Refusal::Full));
    assert!(host.caster_count() == 4 && host.player_count() == 4);
}

/// The server may rest right after any of the news, so that no later tick says that the car has gone.
#[test]
fn no_car_stays_when_the_server_rests() {
    let mut net = Net::new(four());
    let seat = net.cast("Clara", CALM, "");
    net.run(6 * SECOND);
    for turn in 0..32 {
        let port = turn as u16 + 1;
        let driver = net.ask("Anna", CALM, Address { port, ..home(7) }, Role::Driver { setup: [None; 8], livery: 0 });
        net.run_until(SECOND, |net| net.guest(seat).others().count() == 1);
        net.seats[driver].is_frozen = true;
        // What was under way has arrived by then.
        net.run(40 + turn);
        net.host.players[0].as_mut().unwrap().heard = 0;
        // They come and go too often for one household.
        net.host.gates = super::super::door::Gates::new();
        net.run_until(5, |net| net.host.phase() == Phase::Empty);
        net.run(1200);
        assert!(net.guest(seat).others().count() == 0 && net.guest(seat).standings().is_empty(), "{turn}");
    }
    // Nor does one from news that were under way for longer than the board.
    let car = wire::car_bytes(&sim::initial(net.world.garage.car()), &ControlInput::NONE);
    let late = wire::News {
        connection: caster(&net, seat).unwrap().connection,
        tick: net.host.tick() + 1,
        board: 1,
        margin: None,
        own: None,
        lap: Lap::None,
        rules: wire::Rules::NONE,
        others: vec![wire::Other { place: 0, epoch: 1, is_apart: false, car }],
        standings: vec![(0, 5.0)],
    };
    net.seats[seat].guest.hear(net.now, 0, &ToPlayer::News(late).write());
    net.run(1200);
    assert!(net.guest(seat).others().count() == 0 && net.guest(seat).standings().is_empty());
}

#[test]
fn one_lost_sign_of_life_is_nothing() {
    let mut net = Net::new(settings());
    net.cast("Clara", CALM, "");
    net.run(3 * SECOND);
    net.seats[0].is_cut = true;
    for time in 0..4 * SECOND {
        net.seats[0].is_cut = time < 2 * SECOND;
        net.pass();
        assert!(net.is_online(0), "{time}");
    }
}

#[test]
fn a_caster_waits_while_somebody_near_guesses() {
    let mut net = Net::new(locked());
    net.ask("Clara", CALM, home(0), with("falken-2026"));
    net.run(SECOND);
    net.start_anew();
    for number in 0..5 {
        ask(&mut net.host, net.now, Address { port: 9, ..home(0) }, number, 0, with("wrong"));
    }
    net.run(8 * SECOND);
    assert!(!net.is_online(0) && net.host.caster_count() == 0);
    net.run_until(4 * SECOND, |net| net.is_online(0));
}

/// A slower lap changes nothing of the best one, and a race begins without any.
#[test]
fn the_best_sectors_are_those_of_the_best_lap() {
    let mut net = Net::new(Settings { practice_minutes: 60, ..settings() });
    let anna = net.join("Anna", CALM);
    let entry = |net: &Net| net.host.board().players[0].clone();
    net.run(SECOND);
    net.run_until(90 * SECOND, |net| entry(net).best.is_some());
    let first = entry(&net);
    net.seats[anna].hands.speed = 14.0;
    net.run_until(90 * SECOND, |net| entry(net).timed > first.timed);
    let second = entry(&net);
    assert!(second.last.is_some_and(|last| last.is_valid && Some(last.ticks) > second.best));
    assert!(second.best == first.best && second.best_sectors == first.best_sectors && second.last_sectors != first.last_sectors);
    net.join("Berta", CALM);
    net.seats.iter_mut().for_each(|seat| seat.guest.set_ready(true));
    net.run_until(20 * SECOND, |net| net.host.phase() == Phase::Race);
    let third = entry(&net);
    assert!(third.best.is_none() && third.best_sectors.as_slice().is_empty() && third.timed == 0);
}
