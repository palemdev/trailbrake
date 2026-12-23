//! A small session, which drives, resets, faults, recovers and reloads as the real one does, and what comes back from
//! its recording.

mod bytes;
mod damage;
mod parts;

use math::{clamp, FORWARD};
use sim::{Car, Observer, State};
use tb_types::{ControlInput, Fault, Plane, Snapshot, DT};

use super::*;

pub(super) const FLAT: Plane = Plane::FLAT;
pub(super) const CAR: FileHash = FileHash(0x1111);
pub(super) const OTHER_CAR: FileHash = FileHash(0x2222);
pub(super) const TRACK: FileHash = FileHash(0x3333);

/// Xorshift, so that each run is the same.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub(super) fn below(&mut self, end: usize) -> usize {
        ((self.next() >> 8) % end as u64) as usize
    }
}

/// The real one, so that nothing here changes with the parts of a car.
pub(super) fn car() -> Car {
    car_file::parse_car(include_str!("tests/roadster.car")).unwrap()
}

/// 60 kg heavier.
pub(super) fn other_car() -> Car {
    let mut car = car();
    car.chassis.sprung_mass += 60.0;
    car
}

pub(super) fn header() -> Header {
    Header { car: CAR, track: TRACK, program: String::from("test 1") }
}

/// What the session does with a car, with a recorder at each place where the real one needs it.
pub(super) struct Session {
    car: Car,
    pub(super) state: State,
    observer: Observer,
    epochs: u64,
    pub(super) recorder: Recorder,
    pub(super) file: Vec<u8>,
    /// How long the file was, and for how many ticks, whenever a block came.
    pub(super) blocks: Vec<(usize, u64)>,
    /// After each tick and jump, as published.
    pub(super) snapshots: Vec<Snapshot>,
    /// Of the state after each tick.
    pub(super) hashes: Vec<u64>,
    pub(super) faults: usize,
    input: ControlInput,
}

impl Session {
    pub(super) fn new() -> Session {
        let car = car();
        let state = sim::initial(&car);
        let mut observer = Observer::new(&car);
        let first = observer.begin(&car, &FLAT, &state);
        Session {
            car,
            state,
            observer,
            epochs: 0,
            recorder: Recorder::new(&header(), &state),
            file: Vec::new(),
            blocks: Vec::new(),
            snapshots: vec![first],
            hashes: Vec::new(),
            faults: 0,
            input: ControlInput::NONE,
        }
    }

    fn keep(&mut self, block: Option<Vec<u8>>) {
        if let Some(block) = block {
            self.file.extend_from_slice(&block);
            self.blocks.push((self.file.len(), self.recorder.ticks()));
            self.recorder.reuse(block);
        }
    }

    pub(super) fn tick(&mut self, input: &ControlInput) {
        let result = sim::step(&self.car, &FLAT, &mut self.state, input);
        let block = self.recorder.tick(input, &self.state);
        self.keep(block);
        self.hashes.push(sim::hash(&self.state));
        match result {
            Ok(feedback) => {
                let mut next = self.observer.after(&self.car, &FLAT, &self.state, input, &feedback);
                next.epoch += self.epochs;
                self.snapshots.push(next);
            }
            Err(_) => {
                self.faults += 1;
                let last = &self.snapshots[self.snapshots.len() - 1];
                let ahead = last.body.orientation.rotate(FORWARD);
                let mut state = sim::standing(&self.car, &FLAT, last.body.position, ahead);
                state.tick = last.tick;
                self.jump(Jump::Recovery, state);
            }
        }
    }

    pub(super) fn jump(&mut self, why: Jump, state: State) {
        self.state = state;
        let block = self.recorder.jump(why, &state);
        self.keep(block);
        let mut next = self.observer.begin(&self.car, &FLAT, &state);
        next.epoch += self.epochs;
        self.snapshots.push(next);
    }

    pub(super) fn reset(&mut self) {
        self.jump(Jump::Reset, sim::initial(&self.car));
    }

    pub(super) fn reload(&mut self, file: FileHash, car: Car) {
        self.epochs = self.snapshots[self.snapshots.len() - 1].epoch + 1;
        self.observer = Observer::new(&car);
        self.car = car;
        self.jump(Jump::Reload(file), self.state);
    }

    /// So many ticks of moving steering and pedals, or of holding them still.
    pub(super) fn drive(&mut self, ticks: u64, random: &mut Random) {
        let mut goal = ControlInput::NONE;
        for tick in 0..ticks {
            if tick % 400 == 0 {
                let share = |random: &mut Random| random.below(1001) as f64 / 1000.0;
                goal.steering = share(random) - 0.5;
                goal.throttle = share(random);
                goal.brake = if random.below(4) == 0 { share(random) } else { 0.0 };
                self.input.shift_up = self.input.shift_up.wrapping_add(random.below(2) as u32);
                self.input.shift_down = self.input.shift_down.wrapping_sub(random.below(2) as u32);
            }
            let toward = |from: f64, to: f64, rate: f64| from + clamp(to - from, -rate * DT, rate * DT);
            self.input.steering = toward(self.input.steering, goal.steering, 2.0);
            self.input.throttle = toward(self.input.throttle, goal.throttle, 5.0);
            self.input.brake = toward(self.input.brake, goal.brake, 5.0);
            let input = self.input;
            self.tick(&input);
        }
    }

    /// Leaves everything else as it was, for the checks.
    pub(super) fn finish(&mut self) -> Vec<u8> {
        let mut file = self.file.clone();
        file.extend_from_slice(&self.recorder.clone().finish());
        file
    }
}

/// About 11 s with everything in it.
pub(super) fn full_session() -> Session {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut session = Session::new();
    session.drive(2300, &mut random);
    session.reset();
    session.reset();
    session.drive(1700, &mut random);
    session.reload(OTHER_CAR, other_car());
    session.drive(2500, &mut random);
    // Faster than any car. The next step faults.
    let mut wrong = session.state;
    wrong.chassis.velocity.x = 1000.0;
    session.jump(Jump::Reset, wrong);
    session.drive(2000, &mut random);
    session.reload(CAR, car());
    session.drive(1234, &mut random);
    // Hands off, and nothing changes any more.
    for _ in 0..1500 {
        session.tick(&ControlInput::NONE);
    }
    session
}

pub(super) fn player(recording: Recording) -> Player<Plane> {
    Player::new(recording, vec![(OTHER_CAR, other_car()), (CAR, car())], TRACK, FLAT).unwrap()
}

#[test]
fn a_drive_comes_back_bit_for_bit() {
    let mut session = full_session();
    assert!(session.faults == 1);
    let recording = Recording::open(session.finish()).unwrap();
    assert!(recording.end() == End::Finished);
    assert!(*recording.header() == header());
    assert!(recording.ticks() == session.hashes.len() as u64 && recording.checked_ticks() == recording.ticks());
    let mut reloads = recording.reloads();
    assert!(reloads.next() == Some(OTHER_CAR) && reloads.next() == Some(CAR) && reloads.next().is_none());

    let mut player = player(recording);
    let (mut seen, mut ticks, mut jumps, mut faults) = (1, 0, Vec::new(), 0);
    assert!(*player.latest() == session.snapshots[0]);
    while let Some(played) = player.advance() {
        match played {
            Played::Tick(result) => {
                assert!(sim::hash(player.state()) == session.hashes[ticks]);
                ticks += 1;
                if result.is_err() {
                    assert!(result == Err(Fault::OutOfRange));
                    faults += 1;
                    continue;
                }
            }
            Played::Jump(why) => jumps.push(why),
        }
        // With the wheels' angles and the epoch.
        assert!(*player.latest() == session.snapshots[seen]);
        seen += 1;
    }
    assert!(seen == session.snapshots.len() && ticks == session.hashes.len() && faults == 1);
    assert!(player.divergence().is_none());
    assert!(player.advance().is_none());
    let expected =
        [Jump::Reset, Jump::Reset, Jump::Reload(OTHER_CAR), Jump::Reset, Jump::Recovery, Jump::Reload(CAR)];
    assert!(jumps == expected);
}

/// The hash is after every 1000 ticks, so it names the second in which the drives part.
#[test]
fn another_drive_is_noticed_where_it_begins() {
    // The state changes on its own after 1500 ticks, as if this were another machine.
    let mut session = Session::new();
    let mut random = Random(7);
    session.drive(1500, &mut random);
    session.state.chassis.velocity.x += 1e-13;
    session.drive(2500, &mut random);
    let mut player = player(Recording::open(session.finish()).unwrap());
    while player.divergence().is_none() {
        assert!(player.advance().is_some());
    }
    let found = player.divergence().unwrap();
    assert!(player.ticks() == 2000 && found.after == 1000 && found.by == 2000 && found.recorded != found.played);
    assert!(found.recorded == session.hashes[1999]);
    while player.advance().is_some() {}
    assert!(player.divergence() == Some(found));
}

/// A reset doesn't hide a divergence that came just before it.
#[test]
fn a_jump_compares_too() {
    let mut session = Session::new();
    let mut random = Random(7);
    session.drive(1200, &mut random);
    session.state.chassis.velocity.x += 1e-13;
    session.drive(1, &mut random);
    session.reset();
    session.drive(3000, &mut random);
    let mut player = player(Recording::open(session.finish()).unwrap());
    while player.advance().is_some() {}
    let found = player.divergence().unwrap();
    assert!(found.after == 1000 && found.by == 1201);
}

#[test]
fn needs_the_right_files() {
    let mut session = Session::new();
    session.drive(10, &mut Random(1));
    session.reload(OTHER_CAR, other_car());
    let recording = Recording::open(session.finish()).unwrap();
    let play = |cars: Vec<(FileHash, Car)>, track| Player::new(recording.clone(), cars, track, FLAT).err();
    assert!(play(vec![(CAR, car()), (OTHER_CAR, other_car())], TRACK).is_none());
    assert!(play(vec![(CAR, car()), (OTHER_CAR, other_car())], CAR) == Some(PlayError::OtherTrack(TRACK)));
    assert!(play(vec![(OTHER_CAR, other_car())], TRACK) == Some(PlayError::MissingCar(CAR)));
    assert!(play(vec![(CAR, car())], TRACK) == Some(PlayError::MissingCar(OTHER_CAR)));
    let mut broken = other_car();
    broken.chassis.sprung_mass = f64::NAN;
    assert!(play(vec![(CAR, car()), (OTHER_CAR, broken)], TRACK) == Some(PlayError::UnusableCar(OTHER_CAR)));
}
