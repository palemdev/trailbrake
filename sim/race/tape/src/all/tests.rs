//! A short race of two people and two opponents on the oval of `simlab/physics`, and what comes back from its
//! recording.

mod damage;

use std::sync::Arc;

use race::{Dice, Level, Order, Phase, Refusal, Wish};
use racecraft::{Circuit, Contest};
use replay::End;
use tb_types::{Aids, ControlInput, Weather};

use super::*;

const TRACK: &str = include_str!("tests/reference.track");

/// Without its comments, the tests that try every byte are quicker.
fn car_file() -> CarFile {
    let mut text = String::new();
    for line in include_str!("tests/reference.car").lines() {
        let content = line.split('#').next().unwrap_or("").trim();
        if !content.is_empty() {
            text.push_str(content);
            text.push('\n');
        }
    }
    CarFile::new(&text).unwrap()
}

/// Of the second person. It is a little heavier.
fn other_car_file() -> CarFile {
    let mut text = String::new();
    for line in car_file().text().lines() {
        match line.strip_prefix("sprung_mass = ") {
            Some(mass) => text.push_str(&format!("sprung_mass = {}\n", mass.trim().parse::<f64>().unwrap() + 20.0)),
            None => text.push_str(&format!("{line}\n")),
        }
    }
    assert!(text != car_file().text());
    CarFile::new(&text).unwrap()
}

fn files() -> CircuitFiles {
    CircuitFiles { track: TrackFile::new("oval", TRACK, Weather::Dry), line: FileHash(77), car: car_file() }
}

fn circuit() -> Circuit {
    let track = track::parse_track(TRACK).unwrap();
    Circuit::unpractised(Arc::new(track), &car_file::parse_car(car_file().text()).unwrap())
}

fn header() -> Header {
    Header {
        circuit: files(),
        places: vec![
            Place::Person(car_file()),
            Place::Driver(0.9),
            Place::Empty,
            Place::Person(other_car_file()),
            Place::Driver(0.7),
        ],
        grid: vec![3, 1, 0, 4],
        laps: 2,
        tyres: Tyres::Cold,
        seed: 9,
        level: Level::Warnings,
        program: String::from("test 1"),
    }
}

/// What two people do who don't know how to drive: they hold on to something for a while, or move evenly.
struct People {
    dice: Dice,
    orders: [Order; 2],
    steps: [f64; 2],
}

impl People {
    fn new() -> People {
        People { dice: Dice::new(4), orders: [Order::NONE; 2], steps: [0.0; 2] }
    }

    fn next(&mut self) -> [Order; 2] {
        for person in 0..2 {
            let (order, dice) = (&mut self.orders[person], &mut self.dice);
            order.wish = match dice.below(3_000) {
                0 => Wish::PutBack,
                _ => Wish::None,
            };
            let input = &mut order.input;
            match dice.below(300) {
                0 => input.throttle = dice.below(11) as f64 * 0.1,
                1 => input.brake = dice.below(11) as f64 * 0.1,
                2 => self.steps[person] = (dice.below(9) as f64 - 4.0) * 1e-4,
                3 => input.shift_up = input.shift_up.wrapping_add(1),
                4 => input.shift_down = input.shift_down.wrapping_sub(1),
                5 => input.aids = if input.aids == Aids::ALL { Aids::NONE } else { Aids::ALL },
                6 => self.steps[person] = 0.0,
                _ => {}
            }
            input.steering = (input.steering + self.steps[person]).clamp(-0.4, 0.4);
        }
        self.orders
    }
}

/// A recording in its blocks, with the ticks up to each, and the hash after each tick.
struct Made {
    blocks: Vec<(Vec<u8>, u64)>,
    hashes: Vec<u64>,
}

impl Made {
    fn bytes(&self) -> Vec<u8> {
        self.blocks.iter().flat_map(|block| block.0.clone()).collect()
    }
}

fn record(ticks: usize) -> Made {
    let header = header();
    let mut contest = Contest::new(&circuit(), &header.start().unwrap()).unwrap().with_rules().unwrap();
    let mut recorder = Recorder::new(&header);
    let mut people = People::new();
    let mut made = Made { blocks: Vec::new(), hashes: Vec::new() };
    for tick in 0..ticks {
        let mut orders = people.next();
        if tick == ticks - 700 {
            orders[1].wish = Wish::Leave;
        }
        contest.step(&orders);
        made.hashes.push(contest.hash());
        if let Some(block) = recorder.tick(&orders, &contest) {
            made.blocks.push((block.clone(), recorder.ticks()));
            recorder.reuse(block);
        }
    }
    let ticks = recorder.ticks();
    made.blocks.push((recorder.finish(&contest), ticks));
    made
}

/// Plays all there is, and compares each tick that has a check behind it.
fn play(recording: Recording, circuit: &Circuit, hashes: &[u64]) {
    let (ticks, checked) = (recording.ticks(), recording.checked_ticks());
    let mut player = Player::new(recording, &files(), circuit).unwrap();
    while player.advance() {
        if player.ticks() <= checked {
            assert!(player.contest().hash() == hashes[player.ticks() as usize - 1], "in tick {}", player.ticks());
        }
    }
    assert!(player.ticks() == ticks && player.divergence().is_none());
}

#[test]
fn a_race_plays_back() {
    let made = record(25_300);
    let bytes = made.bytes();
    let recording = Recording::open(bytes.clone()).unwrap();
    assert!(recording.end() == End::Finished && recording.len() == bytes.len());
    assert!(recording.ticks() == 25_300 && recording.checked_ticks() == 25_300);
    assert!(*recording.header() == header());
    play(recording, &circuit(), &made.hashes);
    // Two people who fumble take less than 1 kB a second.
    let start = made.blocks[0].0.len();
    assert!((bytes.len() - start) / 25 < 1_000, "{} bytes", bytes.len() - start);
}

/// Before version 2, there was no judge, and no word of one.
#[test]
fn older_recordings_open() {
    let header = Header { level: Level::Off, ..header() };
    let mut bytes = Recorder::new(&header).flush();
    bytes.truncate(bytes.len() - 8);
    // After the magic, the version, and the numbers of the physics and the rules.
    assert!(bytes[4] == 3 && bytes.remove(22) == 0);
    bytes[4] = 1;
    let mut checksum = replay::parts::Checksum::new();
    checksum.add(&bytes);
    bytes.extend(checksum.value().to_le_bytes());
    assert!(*Recording::open(bytes).unwrap().header() == header);
}

/// Version 2 knew no penalties, and is as good as today's otherwise.
#[test]
fn a_race_is_as_strict_as_it_was() {
    for level in [Level::Off, Level::Warnings, Level::Penalties] {
        let bytes = Recorder::new(&Header { level, ..header() }).flush();
        let player = Player::new(Recording::open(bytes.clone()).unwrap(), &files(), &circuit()).unwrap();
        assert!(player.contest().race().level() == level);
        let mut older = bytes[..bytes.len() - 8].to_vec();
        older[4] = 2;
        let mut checksum = replay::parts::Checksum::new();
        checksum.add(&older);
        older.extend(checksum.value().to_le_bytes());
        let opened = Recording::open(older);
        assert!(if level == Level::Penalties { opened.is_err() } else { opened.is_ok_and(|old| old.header().level == level) });
    }
}

/// Any input comes back, also numbers that aren't any.
#[test]
fn odd_inputs_come_back() {
    let header = header();
    let numbers = [f64::NAN, -0.0, f64::INFINITY, 1e-310, -1.0, f64::MAX, 0.0];
    let mut recorder = Recorder::new(&header);
    let mut contest = Contest::new(&circuit(), &header.start().unwrap()).unwrap().with_rules().unwrap();
    let mut bytes = Vec::new();
    let order = |tick: usize, person: usize| {
        let number = |i: usize| numbers[(tick * (person + 3) + i) % 7];
        let input = ControlInput { steering: number(0), throttle: number(1), brake: number(2), ..ControlInput::NONE };
        let input = ControlInput { shift_up: (tick as u32).wrapping_mul(0x9e37_79b9), shift_down: u32::MAX, ..input };
        Order { input, wish: [Wish::None, Wish::PutBack, Wish::None][tick % 3] }
    };
    for tick in 0..3_500 {
        let orders = [order(tick, 0), order(tick, 1)];
        contest.step(&orders);
        bytes.extend(recorder.tick(&orders, &contest).unwrap_or_default());
    }
    bytes.extend(recorder.finish(&contest));
    let mut player = Player::new(Recording::open(bytes).unwrap(), &files(), &circuit()).unwrap();
    let mut tick = 0;
    while player.advance() {
        for (person, &place) in [0, 3].iter().enumerate() {
            let (own, its) = (order(tick, person), player.contest().orders()[place]);
            let bits = |order: &Order| {
                let ControlInput { steering, throttle, brake, shift_up, shift_down, aids } = order.input;
                ([steering, throttle, brake].map(f64::to_bits), shift_up, shift_down, aids, order.wish)
            };
            assert!(bits(&own) == bits(&its), "in tick {tick}");
        }
        tick += 1;
    }
    assert!(tick == 3_500 && player.divergence().is_none());
}

/// A race without people is only its start and the checks.
#[test]
fn opponents_alone_can_be_recorded() {
    let header = Header { places: vec![Place::Driver(0.9), Place::Driver(0.8)], grid: vec![0, 1], ..header() };
    let mut contest = Contest::new(&circuit(), &header.start().unwrap()).unwrap().with_rules().unwrap();
    let mut recorder = Recorder::new(&header);
    let mut bytes = Vec::new();
    for _ in 0..6_500 {
        contest.step(&[]);
        bytes.extend(recorder.tick(&[], &contest).unwrap_or_default());
    }
    bytes.extend(recorder.finish(&contest));
    let mut player = Player::new(Recording::open(bytes).unwrap(), &files(), &circuit()).unwrap();
    while player.advance() {}
    assert!(player.ticks() == 6_500 && player.divergence().is_none() && player.contest().hash() == contest.hash());
    assert!(player.contest().field().phase() == Phase::Racing);
}

/// A different race is noticed at the next check.
#[test]
fn a_different_race_is_noticed() {
    let made = record(5_800);
    let recording = Recording::open(made.bytes()).unwrap();
    // The same files by name, but another car.
    let track = track::parse_track(TRACK).unwrap();
    let other = Circuit::unpractised(Arc::new(track), &car_file::parse_car(other_car_file().text()).unwrap());
    let mut player = Player::new(recording, &files(), &other).unwrap();
    while player.advance() {}
    let divergence = player.divergence().unwrap();
    assert!(divergence.after == 0 && divergence.by == 1_000 && divergence.recorded == made.hashes[999]);
}

#[test]
fn it_plays_only_on_its_own_circuit() {
    let recording = Recording::open(record(1_500).bytes()).unwrap();
    let error = |files: CircuitFiles| Player::new(recording.clone(), &files, &circuit()).err();
    assert!(error(files()).is_none());
    assert!(error(CircuitFiles { track: TrackFile::none(), ..files() }) == Some(PlayError::OtherTrack));
    assert!(error(CircuitFiles { line: FileHash(78), ..files() }) == Some(PlayError::OtherLine));
    assert!(error(CircuitFiles { car: other_car_file(), ..files() }) == Some(PlayError::OtherCar));
    // The car has got rain tyres since the race, which was in the dry.
    let newer = CarFile::new(&format!("{}\n[rain_tyre]\ngrip = 1\n", car_file().text())).unwrap();
    assert!(error(CircuitFiles { car: newer, ..files() }).is_none());
    // Only the hash counts.
    let renamed = TrackFile { name: String::from("other"), ..files().track };
    assert!(error(CircuitFiles { track: renamed, ..files() }).is_none());
    // Somebody made it up.
    let twice = Header { grid: vec![1, 1], ..header() };
    let recording = Recording::open(Recorder::new(&twice).flush()).unwrap();
    assert!(Player::new(recording, &files(), &circuit()).err() == Some(PlayError::Refused(Refusal::Grid)));
}
