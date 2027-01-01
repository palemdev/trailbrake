//! Whoever knows the address can send anything.

use wire::{Block, Inputs, Kept, News, Other, Own, Play, Proof, ToPlayer, ToServer, Wish, BLOCK, BLOCKS, CAR_BYTES};

use super::*;

/// The packets so far, from one side.
struct Tap {
    packets: Vec<Vec<u8>>,
}

fn wild(random: &mut Random) -> u64 {
    let special = [0, 1, 15, 16, 47, 48, 1 << 31, 1 << 32, (1 << 62) - 1, u64::MAX / 4, u64::MAX / 4 + 1, 1 << 63, u64::MAX];
    match random.below(3) {
        0 => special[random.below(special.len() as u64) as usize],
        1 => random.next(),
        _ => random.below(100_000),
    }
}

fn block(random: &mut Random) -> Block {
    let input = |random: &mut Random| ControlInput {
        steering: random.below(3) as f64 - 1.0,
        throttle: random.below(2) as f64,
        brake: random.below(2) as f64,
        shift_up: random.next() as u32,
        shift_down: random.next() as u32,
        aids: tb_types::Aids::NONE,
    };
    let one = input(random);
    std::array::from_fn(|_| if random.below(4) == 0 { input(random) } else { one })
}

fn values(random: &mut Random) -> Values {
    std::array::from_fn(|_| if random.below(2) == 0 { Some(f64::from_bits(random.next())).filter(|x| x.is_finite()) } else { None })
}

/// Well-formed, by somebody who has a connection and knows how to play.
fn play(random: &mut Random, connection: u64, epoch: u32, now: u64) -> Vec<u8> {
    let mut blocks = [None; BLOCKS];
    let count = 1 + random.below(BLOCKS as u64) as usize;
    blocks.iter_mut().take(count).for_each(|space| *space = Some(block(random)));
    let first = if random.below(2) == 0 { wild(random) } else { now + random.below(400) };
    let wish = match random.below(200) {
        0 => Wish::PutBack,
        1 => Wish::Restart,
        2 => Wish::Setup { number: random.next() as u32, values: values(random) },
        _ => Wish::None,
    };
    let epoch = if random.below(8) == 0 { random.next() as u32 } else { epoch };
    let (wants_exact, is_ready) = (random.below(2) == 0, random.below(2) == 0);
    let inputs = Inputs { first: first.max((count * BLOCK) as u64), blocks };
    ToServer::Play(Play { connection, epoch, board: random.next() as u32, wants_exact, is_ready, wish, inputs }).write()
}

/// Millions of packets that are damaged, made up, old, repeated and in any order, while three people race.
#[test]
fn a_flood_doesnt_disturb_who_drives() {
    let mut net = Net::new(Settings { practice_minutes: 1, race_laps: 2, ..settings() });
    let mut random = Random(77);
    for name in ["Anna", "Berta", "Clara"] {
        net.join(name, CALM);
        net.run(2 * SECOND);
    }
    net.seats[2].guest.watch(false);
    let connection = net.player(0).unwrap().connection;
    let mut tap = Tap { packets: Vec::new() };
    let mut hello = ToServer::Hello { number: 1, version: String::from("test") }.write();
    for seat in &mut net.seats {
        seat.guest.set_ready(true);
    }
    net.run(100);
    assert!(net.host.phase() == Phase::Countdown);
    let (mut sent, mut answers) = (0u64, 0u64);
    net.host.take_counts();
    for time in 0..40 * SECOND {
        for _ in 0..50 {
            let from = Address { ip: std::array::from_fn(|_| random.next() as u8), port: random.next() as u16 };
            let bytes = match random.below(6) {
                0 => {
                    let at = random.below(80) as usize;
                    hello[at] ^= random.next() as u8;
                    let bytes = hello.clone();
                    hello[at] = ToServer::Hello { number: 1, version: String::from("test") }.write()[at];
                    bytes
                }
                1 => (0..random.below(200)).map(|_| random.next() as u8).collect(),
                2 => play(&mut random, connection, 1, net.host.tick()),
                3 => ToServer::Join { number: 1, proof: random.next(), old: connection, name: String::from("Eve"), role: Role::Driver { setup: [None; 8], livery: 0 } }.write(),
                4 => ToServer::Leave { connection }.write(),
                _ => tap.packets.get(random.below(200) as usize).cloned().unwrap_or_default(),
            };
            if tap.packets.len() < 200 {
                tap.packets.push(bytes.clone());
            }
            net.host.hear(net.now, from, &bytes);
            sent += 1;
        }
        let is_stranger = |to: &Address| net.seats.iter().all(|seat| seat.address != *to);
        answers += net.host.packets.iter().filter(|(to, _)| is_stranger(to)).count() as u64;
        if time % SECOND == 0 {
            assert!(net.host.players.iter().flatten().count() == 3);
        }
        net.pass();
    }
    let counts = net.host.take_counts();
    // All of it is dropped but for the hellos that are answered, 5000 a second at the most, and 40 seconds touch 41.
    let dropped = counts.damaged + counts.too_many + counts.strange;
    assert!(sent == 2_000_000 && dropped >= sent - 41 * 5000 && counts.too_many > 0 && counts.late == 0);
    assert!(answers > 0 && answers <= 41 * 2 * 5000, "{answers}");
    assert!((0..3).all(|seat| net.drives(seat)));
    assert!(net.host.phase() == Phase::Race && net.guest(2).own().body.velocity.length() > 5.0);
}

/// Four who have a place send whatever the format allows, as fast as they may, and a fifth one drives.
#[test]
fn players_can_only_spoil_their_own_drive() {
    let mut net = Net::new(Settings { most_per_address: 12, practice_minutes: 1, ..settings() });
    let mut random = Random(78);
    for i in 0..5 {
        net.join("Eve", CALM);
        net.run(500);
        net.seats[i].guest.watch(false);
    }
    let bad: Vec<(Address, u64)> = (0..4).map(|seat| (net.seats[seat].address, net.player(seat).unwrap().connection)).collect();
    for seat in &mut net.seats[..4] {
        seat.is_frozen = true;
    }
    let mut old = Vec::new();
    for _ in 0..150 * SECOND {
        for (from, connection) in &bad {
            // 500 a second, of which 200 count.
            if random.below(2) == 0 {
                let place = net.host.players.iter().position(|player| player.as_ref().is_some_and(|player| player.address == *from));
                let epoch = place.map_or(0, |place| net.host.players[place].as_ref().unwrap().epoch);
                let bytes = play(&mut random, *connection, epoch, net.host.tick());
                net.host.hear(net.now, *from, &bytes);
                if old.len() < 1000 {
                    old.push((*from, bytes));
                } else {
                    let (from, bytes) = &old[random.below(1000) as usize];
                    net.host.hear(net.now, *from, bytes);
                }
            }
        }
        net.pass();
    }
    assert!(net.host.player_count() == 5 && net.drives(4));
    assert!(net.has_note(|note| *note == Note::Phase(Phase::Race)));
    for place in 0..5 {
        let car = &net.host.cars[place];
        assert!(car.is_valid() && net.host.players[place].as_ref().unwrap().setup == net.host.fitted(&net.host.players[place].as_ref().unwrap().setup).values);
    }
}

/// The server's memory doesn't grow, however many strangers knock.
#[test]
fn strangers_leave_nothing_behind() {
    let mut host = Host::new(settings(), world(), [5, 6], 0);
    let hello = ToServer::Hello { number: 7, version: String::from("test") }.write();
    let mut answered = 0;
    for i in 0..300_000_u64 {
        let ip = std::array::from_fn(|k| (i >> (k % 4 * 8)) as u8);
        host.hear(i * 100, Address { ip, port: 1 }, &hello);
        let packets = host.take_packets();
        answered += packets.len();
        assert!(packets.iter().all(|(_, bytes)| bytes.len() < hello.len() / 8));
    }
    // 5000 in each of 30 seconds, but for some whose homes share a limit with many others.
    assert!(answered <= 30 * 5000 && answered > 30 * 4900 && host.player_count() == 0 && host.take_notes().is_empty());
}

/// A bad server, which has let somebody in and then sends anything. The game neither crashes nor hangs.
#[test]
fn a_bad_server_does_the_game_no_harm() {
    let World { version, car, content, garage, track, .. } = world();
    let mut random = Random(79);
    for round in 0..12 {
        let request = guest::Request { name: String::from("Anna"), version: version.clone(), content, role: Role::Driver { setup: [None; 8], livery: 0 } };
        let world = guest::World { garage: garage.clone(), track: track.clone() };
        let mut game = guest::Guest::new(request, world, 5, 0);
        let number = |game: &mut guest::Guest| {
            game.take_packets().iter().find_map(|(_, bytes)| match ToServer::read(bytes) {
                Some(ToServer::Hello { number, .. } | ToServer::Join { number, .. }) => Some(number),
                _ => None,
            })
        };
        let own = number(&mut game).unwrap();
        let proof = Proof { number: own, version: version.clone(), content, car: car.clone(), track: String::new(), name: String::new(), players: 0, most_players: 0, proof: 1, minute: 900, is_listed: false };
        game.hear(1000, 0, &ToPlayer::Proof(proof).write());
        let tick = if round % 3 == 0 { u64::MAX / 4 - 1 } else { wild(&mut random) % (1 << 50) };
        game.hear(2000, 0, &ToPlayer::Accepted { number: own, connection: 9, place: Some(round as u8), tick }.write());
        assert!(*game.stage() == guest::Stage::Online);
        let (mut had_car, mut had_board, mut version) = (false, false, 0);
        let car = garage.car().clone();
        for now in 3..1500 {
            let now = now * 1000;
            for _ in 0..3 {
                // One from far ahead ends it for all that follow, so those come later.
                let tick = if now > 700_000 && random.below(4) == 0 { wild(&mut random) } else { game.tick().saturating_sub(random.below(200)) };
                let tick = tick.min(u64::MAX / 4);
                let mut state = sim::initial(&car);
                if random.below(2) == 0 {
                    state.chassis.position.x = f64::from_bits(random.next() & random.next());
                }
                let epoch = random.below(3) as u32;
                // Now and then the two belong together, as from a good server.
                if random.below(8) == 0 {
                    let kept = Kept { connection: 9, tick, epoch, input: ControlInput::NONE, state };
                    game.hear(now, 0, &ToPlayer::Exact(Box::new(kept)).write());
                    let own = Some(Own { epoch, hash: random.next(), is_apart: false });
                    let news = News { connection: 9, tick, board: 1, margin: None, own, lap: tb_types::Lap::None, rules: wire::Rules::NONE, others: Vec::new(), standings: Vec::new() };
                    game.hear(now, 0, &ToPlayer::News(news).write());
                    continue;
                }
                let packet = match random.below(5) {
                    0 => ToPlayer::Exact(Box::new(Kept { connection: 9, tick, epoch, input: ControlInput::NONE, state })),
                    1 => {
                        let mut bytes = host_board(&mut random).write();
                        if random.below(3) == 0 {
                            let at = random.below(bytes.len() as u64) as usize;
                            bytes[at] = random.next() as u8;
                        }
                        // Newer than the last one, or it isn't looked at.
                        version += 1;
                        let parts = wire::Parts::cut(&bytes);
                        let count = parts.len() as u8;
                        for (part, bytes) in parts.into_iter().enumerate() {
                            game.hear(now, 0, &ToPlayer::Board { connection: 9, version, part: part as u8, count, bytes }.write());
                        }
                        continue;
                    }
                    2 => ToPlayer::Unknown { connection: random.below(9) },
                    _ => ToPlayer::News(News {
                        connection: 9,
                        tick,
                        board: random.next() as u32,
                        margin: Some(wire::Margin { first: random.next(), ticks: random.next() as i32 }),
                        own: if random.below(8) == 0 { None } else { Some(Own { epoch, hash: random.next(), is_apart: false }) },
                        lap: tb_types::Lap::Timed { ticks: tick, sector: 200, is_valid: true },
                        rules: wild_rules(&mut random),
                        others: (0..random.below(13) as u8)
                            .map(|_| Other {
                                place: random.below(12) as u8,
                                epoch: random.below(2) as u8,
                                is_apart: random.below(2) == 0,
                                car: std::array::from_fn::<u8, CAR_BYTES, _>(|_| random.next() as u8),
                            })
                            .collect(),
                        standings: Vec::new(),
                    }),
                };
                game.hear(now, 0, &packet.write());
            }
            for _ in 0..game.pass(now) {
                game.take_jump();
                game.drive(&ControlInput { throttle: 1.0, ..ControlInput::NONE });
            }
            for _ in 0..4 {
                game.work();
            }
            had_car |= game.has_car();
            had_board |= game.board().is_some();
            let body = game.own().body;
            assert!(body.position.is_finite() && body.orientation.is_finite());
            for other in game.others() {
                assert!(other.snapshot.body.position.is_finite() && other.visibility >= 0.0 && other.visibility <= 1.0);
            }
            let _ = (game.laps(), game.standings().len());
            game.take_packets();
        }
        assert!(had_board && (had_car || round % 3 == 0), "round {round}");
    }
}

fn wild_rules(random: &mut Random) -> wire::Rules {
    let outing = wire::Outing::Back { since: wild(random) };
    wire::Rules { flag: wire::Flag::Yellow { ahead: 2550.0 }, is_wrong_way: true, outing, can_be_passed: true }
}

fn host_board(random: &mut Random) -> wire::Board {
    let entry = |place: u8, random: &mut Random| wire::Entry {
        place,
        stage: Stage::Present,
        name: String::from("Eve"),
        livery: random.next() as u8,
        setup: values(random),
        setup_number: random.next() as u32,
        is_ready: false,
        best: Some(random.next() >> 2),
        last: None,
        drive: wire::Drive::Timed { since: wild(random), sector: 255, is_valid: true, is_whole: true },
        sectors: timing::Splits::of(&[wild(random) >> 6; 8]),
        last_sectors: timing::Splits::NONE,
        best_sectors: timing::Splits::NONE,
        timed: random.next() as u32,
        fate: wire::Fate::None,
        ruling: Some(wire::Ruling { tick: wild(random), gained: random.next() as u32 }),
        penalty: random.next() as u32,
        points: random.next() as u32,
        contact: Some(wire::Contact { tick: wild(random), other: random.below(12) as u8, points: random.next() as u8 }),
    };
    wire::Board {
        name: String::from("Bad"),
        phase: Phase::Race,
        ends: Some(wild(random) >> 2),
        go_at: wild(random),
        laps: random.next() as u32,
        has_contact: true,
        level: Level::Warnings,
        has_qualifying: true,
        casters: 0,
        minute: 900,
        players: (0..12).map(|place| entry(place, random)).collect(),
    }
}

/// Exact states and cars with numbers that no car has, just where the game takes them up. Whatever is shown is finite.
#[test]
fn a_bad_server_shows_no_impossible_cars() {
    let World { version, car, content, garage, track, .. } = world();
    let mut random = Random(4242);
    let mut shown = [0; 2];
    for _ in 0..1500 {
        let request = guest::Request { name: String::from("Anna"), version: version.clone(), content, role: Role::Driver { setup: [None; 8], livery: 0 } };
        let mut game = guest::Guest::new(request, guest::World { garage: garage.clone(), track: track.clone() }, 5, 0);
        let packets = game.take_packets();
        let Some(ToServer::Hello { number, .. }) = ToServer::read(&packets[0].1) else { panic!("no hello") };
        let proof = Proof { number, version: version.clone(), content, car: car.clone(), track: String::new(), name: String::new(), players: 0, most_players: 0, proof: 1, minute: 900, is_listed: false };
        game.hear(1000, 0, &ToPlayer::Proof(proof).write());
        game.hear(2000, 0, &ToPlayer::Accepted { number, connection: 9, place: Some(0), tick: 1000 }.write());
        let mut now = 2000;
        for step in 1..5 {
            let tick = game.tick() - random.below(3);
            let state = sim::standing(garage.car(), &tb_types::Plane::FLAT, math::ZERO, math::FORWARD);
            let kept = Kept { connection: 9, tick, epoch: step, input: ControlInput::NONE, state };
            let mut bytes = ToPlayer::Exact(Box::new(kept)).write();
            for _ in 0..random.below(4) {
                // Behind the connection, the tick and the epoch.
                let at = 21 + random.below(bytes.len() as u64 - 29) as usize;
                match random.below(3) {
                    0 => bytes[at] = random.next() as u8,
                    1 => bytes[at..at + 8].fill(0xff),
                    _ => bytes[at..at + 8].copy_from_slice(&random.next().to_le_bytes()),
                }
            }
            game.hear(now, 0, &bytes);
            let others = (1..4)
                .map(|place| {
                    let mut car = wire::car_bytes(&state, &ControlInput::NONE);
                    if random.below(4) == 0 {
                        car = std::array::from_fn(|_| random.next() as u8);
                    }
                    (0..random.below(6)).for_each(|_| car[random.below(CAR_BYTES as u64) as usize] = random.next() as u8);
                    Other { place, epoch: step as u8, is_apart: false, car }
                })
                .collect();
            let own = Some(Own { epoch: step, hash: 1, is_apart: false });
            let lap = tb_types::Lap::None;
            let news = News { connection: 9, tick, board: 0, margin: None, own, lap, rules: wire::Rules::NONE, others, standings: Vec::new() };
            game.hear(now, 0, &ToPlayer::News(news).write());
            for _ in 0..4 {
                for _ in 0..8 {
                    game.work();
                }
                let is_fine = |car: &Snapshot| {
                    let wheels = car.wheels.iter().all(|wheel| wheel.centre.is_finite() && wheel.angle.is_finite());
                    let body = &car.body;
                    let is_there = body.position.is_finite() && body.orientation.is_finite() && body.velocity.is_finite();
                    is_there && wheels && car.engine_speed.is_finite() && car.rack_force.is_finite()
                };
                if game.has_car() {
                    shown[0] += 1;
                    assert!(is_fine(game.own()));
                }
                for other in game.others() {
                    shown[1] += 1;
                    // Faster than the physics allows would be a car that is gone in the next tick.
                    let body = &other.snapshot.body;
                    assert!(is_fine(other.snapshot) && body.velocity.length() <= 200.0 && body.angular_velocity.length() <= 50.0);
                }
                now += 1000;
                for _ in 0..game.pass(now) {
                    game.drive(&ControlInput::NONE);
                }
            }
        }
    }
    assert!(shown[0] > 5000 && shown[1] > 20_000, "{shown:?}");
}
