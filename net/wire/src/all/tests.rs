//! Every packet there and back, and packets that nobody wrote.

mod damage;
mod limits;

use math::vec3;
use sim::{Car, State};
use tb_types::{Aids, ControlInput, Lap, LapTime};
use timing::Splits;

use super::*;

/// Xorshift, so that each run is the same.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: u64) -> u64 {
        (self.next() >> 8) % end
    }

    fn is_heads(&mut self) -> bool {
        self.below(2) == 0
    }

    /// 0 up to 1.
    fn share(&mut self) -> f64 {
        self.below(1 << 40) as f64 / (1u64 << 40) as f64
    }

    fn within(&mut self, most: f64) -> f64 {
        (2.0 * self.share() - 1.0) * most
    }
}

fn car() -> Car {
    car_file::parse_car(include_str!("tests/reference.car")).unwrap()
}

fn input(random: &mut Random) -> ControlInput {
    rounded(&ControlInput {
        steering: random.within(1.0),
        throttle: random.share(),
        brake: random.share(),
        shift_up: random.next() as u32,
        shift_down: random.next() as u32,
        aids: Aids { has_abs: random.is_heads(), has_traction_control: random.is_heads() },
    })
}

/// From smooth to wild.
fn block(random: &mut Random) -> Block {
    let mut now = input(random);
    let kind = random.below(3);
    std::array::from_fn(|_| {
        match kind {
            0 => {}
            1 => {
                now.steering += random.within(0.01);
                now.shift_up = now.shift_up.wrapping_add((random.below(8) == 0) as u32);
            }
            _ => now = input(random),
        }
        now = rounded(&now);
        now
    })
}

fn values(random: &mut Random) -> Values {
    std::array::from_fn(|_| if random.is_heads() { Some(random.within(1e5)) } else { None })
}

fn state(random: &mut Random) -> State {
    let mut state = sim::initial(&car());
    state.tick = random.next();
    state.chassis.position = vec3(random.within(4000.0), random.within(4000.0), random.within(100.0));
    state
}

fn splits(random: &mut Random) -> Splits {
    let ticks: [u64; 8] = std::array::from_fn(|_| random.next() >> 6 >> random.below(58));
    Splits::of(&ticks[..random.below(9) as usize])
}

fn drive(random: &mut Random) -> Drive {
    let timed = Drive::Timed {
        since: random.next(),
        sector: random.next() as u8,
        is_valid: random.is_heads(),
        is_whole: random.is_heads(),
    };
    [Drive::None, Drive::Out, timed][random.below(3) as usize]
}

fn entry(place: u8, random: &mut Random) -> Entry {
    let ticks = random.below(1 << 30);
    Entry {
        place,
        stage: [Stage::Accepted, Stage::Present, Stage::Away, Stage::Watching][random.below(4) as usize],
        name: String::from(["Anna", "B 2", "sixteen letters!"][random.below(3) as usize]),
        livery: random.below(LIVERIES as u64) as u8,
        setup: values(random),
        setup_number: random.next() as u32,
        is_ready: random.is_heads(),
        best: if random.is_heads() { Some(random.below(1 << 30)) } else { None },
        last: if random.is_heads() { Some(LapTime { ticks, is_valid: random.is_heads() }) } else { None },
        drive: drive(random),
        sectors: splits(random),
        last_sectors: splits(random),
        best_sectors: splits(random),
        timed: random.next() as u32,
        ruling: if random.is_heads() { Some(Ruling { tick: random.below(1 << 30), gained: random.next() as u32 }) } else { None },
        fate: [Fate::None, Fate::Racing, Fate::Finished { ticks, laps: 5 }, Fate::Out, Fate::Disqualified][random.below(5) as usize],
        penalty: random.next() as u32,
        points: random.next() as u32,
        contact: random.is_heads().then(|| Contact {
            tick: random.below(1 << 30),
            other: random.below(MOST_PLAYERS as u64) as u8,
            points: random.next() as u8,
        }),
    }
}

fn board(random: &mut Random, count: usize) -> Board {
    let phases = [Phase::Empty, Phase::Practice, Phase::Qualifying, Phase::Countdown, Phase::Race, Phase::Results];
    Board {
        name: String::from("Trailbrake server"),
        phase: phases[random.below(6) as usize],
        ends: if random.is_heads() { Some(random.below(1 << 40)) } else { None },
        go_at: random.below(1 << 40),
        laps: random.below(100) as u32,
        has_contact: random.is_heads(),
        level: [Level::Off, Level::Warnings, Level::Penalties][random.below(3) as usize],
        has_qualifying: random.is_heads(),
        casters: random.below(5) as u8,
        minute: random.below(1440) as u16,
        players: (0..count).map(|place| entry(place as u8, random)).collect(),
    }
}

fn to_server(random: &mut Random) -> ToServer {
    match random.below(8) {
        0 => ToServer::Hello { number: random.next(), version: String::from("d288238 of 2026") },
        1 => ToServer::Join {
            number: random.next(),
            proof: random.next(),
            old: random.next(),
            name: String::from("Anna"),
            role: if random.is_heads() {
                Role::Driver { setup: values(random), livery: random.below(LIVERIES as u64) as u8 }
            } else {
                Role::Caster(String::from(["", "a code", "thirty-two characters, all of it"][random.below(3) as usize]))
            },
        },
        3 => ToServer::Watch { connection: random.next(), board: random.next() as u32 },
        2 => ToServer::Leave { connection: random.next() },
        _ => {
            let count = 1 + random.below(3) as usize;
            let mut blocks = [None; BLOCKS];
            blocks.iter_mut().take(count).for_each(|space| *space = Some(block(random)));
            ToServer::Play(Play {
                connection: random.next(),
                epoch: random.next() as u32,
                board: random.next() as u32,
                wants_exact: random.is_heads(),
                is_ready: random.is_heads(),
                wish: match random.below(4) {
                    0 => Wish::None,
                    1 => Wish::PutBack,
                    2 => Wish::Restart,
                    _ => Wish::Setup { number: random.next() as u32, values: values(random) },
                },
                inputs: Inputs { first: 64 + random.below(1 << 50), blocks },
            })
        }
    }
}

fn rules(random: &mut Random) -> Rules {
    let ticks = random.below(1 << 30);
    Rules {
        flag: [Flag::None, Flag::Blue, Flag::Yellow { ahead: 10.0 * random.below(31) as f64 }][random.below(3) as usize],
        is_wrong_way: random.is_heads(),
        outing: [Outing::None, Outing::Off, Outing::Back { since: ticks }, Outing::Cleared { at: ticks }][random.below(4) as usize],
        can_be_passed: random.is_heads(),
    }
}

fn news(random: &mut Random, others: usize) -> News {
    let tick = random.below(1 << 50);
    let other = |place, random: &mut Random| Other {
        place,
        epoch: random.next() as u8,
        is_apart: random.is_heads(),
        car: car_bytes(&state(random), &input(random)),
    };
    let laps = [
        Lap::None,
        Lap::Out,
        Lap::Timed { ticks: random.below(tick + 1), sector: random.below(3) as u32, is_valid: random.is_heads() },
    ];
    News {
        connection: random.next(),
        tick,
        board: random.next() as u32,
        margin: if random.is_heads() { Some(Margin { first: random.next(), ticks: random.next() as i32 }) } else { None },
        own: if random.is_heads() {
            Some(Own { epoch: random.next() as u32, hash: random.next(), is_apart: random.is_heads() })
        } else {
            None
        },
        lap: laps[random.below(3) as usize],
        rules: rules(random),
        others: (0..others).map(|i| other(i as u8, random)).collect(),
        standings: (0..others).map(|i| (i as u8, random.below(1 << 20) as f64 / 16.0 - 100.0)).collect(),
    }
}

fn to_player(random: &mut Random) -> ToPlayer {
    match random.below(7) {
        0 => ToPlayer::Proof(Proof {
            number: random.next(),
            version: String::from("d288238"),
            content: random.next(),
            car: String::from("roadster"),
            track: String::from("falkenbruch"),
            name: String::from("Anna's server"),
            players: 3,
            most_players: 12,
            proof: random.next(),
            minute: random.below(1440) as u16,
            is_listed: random.is_heads(),
        }),
        1 => ToPlayer::Accepted {
            number: random.next(),
            connection: random.next(),
            place: if random.is_heads() { Some(random.below(12) as u8) } else { None },
            tick: random.next(),
        },
        2 => {
            let all = [
                Refusal::Full,
                Refusal::TooManyFromHere,
                Refusal::Name,
                Refusal::CastersFull,
                Refusal::Code,
                Refusal::TooManyCodes,
            ];
            let why = all[random.below(6) as usize];
            ToPlayer::Refused { number: random.next(), why }
        }
        3 => ToPlayer::Unknown { connection: random.next() },
        4 => {
            let others = random.below(13) as usize;
            ToPlayer::News(news(random, others))
        }
        5 => ToPlayer::Exact(Box::new(Kept {
            connection: random.next(),
            tick: random.next(),
            epoch: random.next() as u32,
            input: input(random),
            state: state(random),
        })),
        _ => ToPlayer::Board {
            connection: random.next(),
            version: random.next() as u32,
            part: random.next() as u8,
            count: random.next() as u8,
            bytes: (0..random.below(1000)).map(|_| random.next() as u8).collect(),
        },
    }
}

#[test]
fn every_packet_comes_back() {
    let mut random = Random(1);
    for _ in 0..20_000 {
        let packet = to_server(&mut random);
        let bytes = packet.write();
        assert!(bytes.len() <= MOST_BYTES);
        assert!(ToServer::read(&bytes) == Some(packet));
        let packet = to_player(&mut random);
        let bytes = packet.write();
        assert!(bytes.len() <= MOST_BYTES);
        assert!(ToPlayer::read(&bytes) == Some(packet));
    }
}

/// With all twelve players, and one more than there can be.
#[test]
fn the_longest_news_fits_into_a_packet() {
    let mut random = Random(2);
    for _ in 0..100 {
        assert!(ToPlayer::News(news(&mut random, 12)).write().len() <= MOST_BYTES);
    }
}

#[test]
fn a_board_comes_back_from_parts_in_any_order() {
    let mut random = Random(3);
    for version in 1..200 {
        let count = random.below(13) as usize;
        let board = board(&mut random, count);
        let bytes = board.write();
        let parts = Parts::cut(&bytes);
        let mut found = Parts::new();
        // Of an earlier version, which goes.
        assert!(found.add(version, 1, 2, &[1, 2, 3]).is_none());
        let mut order: Vec<usize> = (0..parts.len()).collect();
        if random.is_heads() {
            order.reverse();
        }
        let mut whole = None;
        for i in order {
            assert!(whole.is_none());
            // The second time changes nothing.
            for _ in 0..2 {
                whole = found.add(version + 1, i as u8, parts.len() as u8, &parts[i]);
            }
            assert!(found.add(version, 0, 1, &[1]).is_none());
        }
        assert!(Board::read(&whole.unwrap()) == Some(board));
    }
}

#[test]
fn a_car_comes_back_nearly_as_it_was() {
    let car = car();
    let mut random = Random(4);
    for _ in 0..2000 {
        let mut state = state(&mut random);
        let turn = |random: &mut Random| vec3(random.within(1.0), random.within(1.0), random.within(1.0));
        state.chassis.orientation = math::Quat::about(turn(&mut random).normalized_or(math::UP), random.within(3.1));
        state.chassis.velocity = turn(&mut random) * 80.0;
        state.powertrain.gear = random.below(8) as i32 - 1;
        let input = input(&mut random);
        let (found, given) = car_of(&car_bytes(&state, &input), &car, 77);
        assert!((found.chassis.position - state.chassis.position).length() < 0.002);
        assert!((found.chassis.velocity - state.chassis.velocity).length() < 0.004);
        let ahead = |state: &State| state.chassis.orientation.rotate(math::FORWARD);
        assert!((ahead(&found) - ahead(&state)).length() < 1e-4);
        assert!(found.powertrain.gear == state.powertrain.gear && found.tick == 77);
        assert!((given.steering - input.steering).abs() < 1e-4 && (given.brake - input.brake).abs() < 0.003);
        assert!(given.aids == input.aids && given.shift_up == 0);
    }
}

#[test]
fn an_input_is_rounded_once() {
    let mut random = Random(5);
    for _ in 0..10_000 {
        let once = input(&mut random);
        assert!(rounded(&once) == once);
    }
    let wild = ControlInput { steering: f64::NAN, throttle: f64::INFINITY, brake: -5.0, ..ControlInput::NONE };
    let tamed = rounded(&wild);
    assert!(tamed.steering == 0.0 && tamed.throttle == 1.0 && tamed.brake == 0.0);
}

/// Its counts stay, so that no gear moves.
#[test]
fn hands_off_leaves_the_counts() {
    let mut random = Random(6);
    let before = input(&mut random);
    let after = hands_off(&before);
    assert!(after.steering == 0.0 && after.throttle == 0.0 && after.brake == 0.0);
    assert!((after.shift_up, after.shift_down, after.aids) == (before.shift_up, before.shift_down, before.aids));
}

#[test]
fn names_are_cleaned() {
    assert!(clean_name("  An\u{e4}na\n\t #1 ", 16) == "Anna #1");
    assert!(clean_name("\u{1f600}\u{0}", 16).is_empty());
    assert!(clean_name("0123456789abcde fgh", 16) == "0123456789abcde");
}
