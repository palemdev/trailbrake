//! A small session, which drives, resets, faults, recovers and reloads as the real one does, and what comes back from
//! its recording.

mod bytes;
mod damage;
mod parts;

use math::{clamp, vec3, Vec3, FORWARD, UP};
use sim::{Car, Observer, State};
use tb_types::{Aids, Barrier, ControlInput, Fault, Ground, Plane, Road, Segment, Snapshot, Surface, Weather, DT};

use super::*;

pub(super) const FLAT: Plane = Plane::FLAT;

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

/// The real one, so that nothing here changes with the parts of a car. Without its comments, the tests that try every
/// byte are quicker.
pub(super) fn car_file() -> CarFile {
    let mut text = String::new();
    for line in include_str!("tests/roadster.car").lines() {
        let content = line.split('#').next().unwrap_or("").trim();
        if !content.is_empty() {
            text.push_str(content);
            text.push('\n');
        }
    }
    CarFile::new(&text).unwrap()
}

/// 60 kg heavier.
pub(super) fn other_car_file() -> CarFile {
    let file = car_file();
    let text = file.text().replace("sprung_mass = 880", "sprung_mass = 940");
    assert!(text != file.text());
    CarFile::new(&text).unwrap()
}

pub(super) fn car() -> Car {
    car_file().car().unwrap()
}

pub(super) fn header() -> Header {
    Header { car: car_file(), track: TrackFile::none(), weather: Weather::Dry, program: String::from("test 1") }
}

/// Waves along x, with a wall on the left. It numbers its pieces, so the state's segments are in use.
#[derive(Clone, Copy)]
pub(super) struct Dunes;

const WAVE: f64 = 25.0;
const WALL: f64 = 12.0;

impl Road for Dunes {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        // The car may drive backwards, and one below 0 would be `UNKNOWN`.
        *near = Segment((point.x / WAVE).floor() as i64 as u32 ^ 1 << 31);
        let angle = point.x / WAVE;
        let normal = vec3(-0.5 / WAVE * elementary::cos(angle), 0.0, 1.0).normalized_or(UP);
        let height = 0.5 * elementary::sin(angle);
        Ground::even(vec3(point.x, point.y, height), normal, Surface::ASPHALT)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        if point.y < WALL - 5.0 {
            return None;
        }
        Some(Barrier { point: vec3(point.x, WALL, point.z), normal: vec3(0.0, -1.0, 0.0), depth: point.y - WALL })
    }
}

/// What the session does with a car, with a recorder at each place where the real one needs it.
pub(super) struct Session<R> {
    road: R,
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

impl Session<Plane> {
    pub(super) fn new() -> Session<Plane> {
        Session::on(FLAT, &header())
    }
}

impl<R: Road> Session<R> {
    pub(super) fn on(road: R, header: &Header) -> Session<R> {
        let car = car().for_weather(header.weather);
        let state = sim::initial(&car);
        let mut observer = Observer::new(&car);
        let first = observer.begin(&car, &road, &state);
        Session {
            road,
            car,
            state,
            observer,
            epochs: 0,
            recorder: Recorder::new(header, &state),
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
        let result = sim::step(&self.car, &self.road, &mut self.state, input);
        let block = self.recorder.tick(input, &self.state);
        self.keep(block);
        self.hashes.push(sim::hash(&self.state));
        match result {
            Ok(feedback) => {
                let mut next = self.observer.after(&self.car, &self.road, &self.state, input, &feedback);
                next.epoch += self.epochs;
                self.snapshots.push(next);
            }
            Err(_) => {
                self.faults += 1;
                let last = &self.snapshots[self.snapshots.len() - 1];
                let ahead = last.body.orientation.rotate(FORWARD);
                let mut state = sim::standing(&self.car, &self.road, last.body.position, ahead);
                state.tick = last.tick;
                self.jump(Jump::Recovery, state);
            }
        }
    }

    pub(super) fn jump(&mut self, why: Jump, state: State) {
        self.state = state;
        let block = self.recorder.jump(why, &state);
        self.keep(block);
        let mut next = self.observer.begin(&self.car, &self.road, &state);
        next.epoch += self.epochs;
        self.snapshots.push(next);
    }

    pub(super) fn reset(&mut self) {
        self.jump(Jump::Reset, sim::initial(&self.car));
    }

    pub(super) fn reload(&mut self, file: CarFile) {
        let car = file.car().unwrap().for_weather(self.road.weather());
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
                self.input.aids = Aids { has_abs: tick % 800 == 0, has_traction_control: tick % 1200 != 0 };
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
pub(super) fn full_session() -> Session<Plane> {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut session = Session::new();
    session.drive(2300, &mut random);
    session.reset();
    session.reset();
    session.drive(1700, &mut random);
    session.reload(other_car_file());
    session.drive(2500, &mut random);
    // Faster than any car. The next step faults.
    let mut wrong = session.state;
    wrong.chassis.velocity.x = 1000.0;
    session.jump(Jump::Reset, wrong);
    session.drive(2000, &mut random);
    session.reload(car_file());
    session.drive(1234, &mut random);
    // Hands off, and nothing changes any more.
    for _ in 0..1500 {
        session.tick(&ControlInput::NONE);
    }
    session
}

pub(super) fn player(recording: Recording) -> Player<Plane> {
    Player::new(recording, FileHash::NO_FILE, FLAT).unwrap()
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
    assert!(reloads.next() == Some(other_car_file().hash()) && reloads.next() == Some(car_file().hash()) && reloads.next().is_none());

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
    let (first, second) = (Jump::Reload(other_car_file()), Jump::Reload(car_file()));
    let expected = [Jump::Reset, Jump::Reset, first, Jump::Reset, Jump::Recovery, second];
    assert!(jumps == expected);
}

/// They are switched in every place where the file's entries change, and while they act.
#[test]
fn aids_come_back() {
    let abs = Aids { has_abs: true, has_traction_control: false };
    let traction_control = Aids { has_abs: false, has_traction_control: true };
    let mut session = Session::new();
    let full = |aids| ControlInput { throttle: 1.0, aids, ..ControlInput::NONE };
    let braking = |aids| ControlInput { brake: 1.0, aids, ..ControlInput::NONE };
    // On the first tick, between ticks that are all the same, and on both sides of a check.
    for (aids, ticks) in [(Aids::ALL, 1), (Aids::NONE, 1), (traction_control, 997), (Aids::NONE, 1), (Aids::ALL, 1), (traction_control, 5000)] {
        for _ in 0..ticks {
            session.tick(&full(aids));
        }
    }
    for (aids, ticks) in [(Aids::NONE, 300), (abs, 300), (Aids::NONE, 200), (Aids::ALL, 100)] {
        for _ in 0..ticks {
            session.tick(&braking(aids));
        }
        let acts = session.snapshots[session.snapshots.len() - 1].aids.brakes[0] < 1.0;
        assert!(acts == aids.has_abs);
    }
    // Neither a jump nor another car touches the setting.
    session.reset();
    session.tick(&full(Aids::ALL));
    session.reload(other_car_file());
    session.tick(&full(Aids::ALL));
    let mut player = player(Recording::open(session.finish()).unwrap());
    let mut seen = 1;
    while player.advance().is_some() {
        assert!(*player.latest() == session.snapshots[seen]);
        seen += 1;
    }
    assert!(seen == session.snapshots.len() && player.divergence().is_none());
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

/// The heavier car is nowhere but in the recording.
#[test]
fn the_car_comes_from_the_recording() {
    let mut session = Session::new();
    session.drive(10, &mut Random(1));
    session.reload(other_car_file());
    session.drive(10, &mut Random(2));
    let mut player = player(Recording::open(session.finish()).unwrap());
    assert!(player.car().chassis.sprung_mass == 880.0);
    while player.advance().is_some() {}
    assert!(player.car().chassis.sprung_mass == 940.0 && player.divergence().is_none());
    assert!(player.recording().header().car == car_file());
}

/// On a road with hills, pieces and a wall, and only on that one.
#[test]
fn any_road_will_do() {
    let track = TrackFile::new("dunes.track", "waves and a wall", Weather::Dry);
    let mut session = Session::on(Dunes, &Header { track: track.clone(), ..header() });
    session.drive(3000, &mut Random(8));
    // To the left and into the wall.
    for _ in 0..4000 {
        session.tick(&ControlInput { steering: 0.1, throttle: 0.6, ..ControlInput::NONE });
    }
    assert!(session.state.last_blow.is_some() && session.state.segments[0] != Segment::UNKNOWN);
    let recording = Recording::open(session.finish()).unwrap();
    assert!(recording.header().track == track);

    let mut player = Player::new(recording.clone(), track.hash, Dunes).unwrap();
    while player.advance().is_some() {}
    assert!(player.divergence().is_none() && player.ticks() == 7000);
    assert!(*player.latest() == session.snapshots[session.snapshots.len() - 1]);

    // A changed file, and none at all.
    for given in [FileHash::of(b"waves and a wall."), FileHash::NO_FILE] {
        let error = Player::new(recording.clone(), given, Dunes).err().unwrap();
        assert!(error == PlayError::OtherTrack { recorded: track.clone(), given });
        assert!(format!("{error}").contains("`dunes.track`"));
    }
    // The bytes count, not the name. On another road with that hash, the car drives differently, and it shows.
    let mut wrong = Player::new(recording, track.hash, FLAT).unwrap();
    while wrong.advance().is_some() {}
    assert!(wrong.divergence().unwrap().by == 1000);
}

/// The dunes in the rain.
#[derive(Clone, Copy)]
struct WetDunes;

impl Road for WetDunes {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let mut ground = Dunes.ground(point, near);
        ground.surface.water = Weather::Rain.water();
        ground
    }

    fn weather(&self) -> Weather {
        Weather::Rain
    }
}

/// The recording says that the car has its rain tyres on, also after a reload, and plays only on a road as wet as it was.
#[test]
fn a_drive_in_the_rain_comes_back() {
    let wet = Header { weather: Weather::Rain, ..header() };
    let mut session = Session::on(WetDunes, &wet);
    session.drive(2500, &mut Random(5));
    session.reload(other_car_file());
    session.drive(2500, &mut Random(6));
    let recording = Recording::open(session.finish()).unwrap();
    assert!(*recording.header() == wet);
    let mut player = Player::new(recording.clone(), FileHash::NO_FILE, WetDunes).unwrap();
    let rain_tyres = player.car().rain_tyres.clone().unwrap();
    while player.advance().is_some() {
        assert!(player.car().water == rain_tyres.water);
    }
    assert!(player.divergence().is_none() && player.ticks() == 5000);
    let error = Player::new(recording, FileHash::NO_FILE, Dunes).err().unwrap();
    assert!(error == PlayError::OtherWeather { recorded: Weather::Rain, given: Weather::Dry });
}

/// A car file as it is, with comments, takes what it has in bytes and 12 more.
#[test]
fn a_car_file_has_a_limit() {
    let state = sim::initial(&car());
    let size = |car: CarFile| Recorder::new(&Header { car, ..header() }, &state).finish().len();
    let whole = include_str!("tests/roadster.car");
    let file = CarFile::new(whole).unwrap();
    assert!(file.text() == whole && file.hash() == FileHash::of(whole.as_bytes()));
    assert!(size(file) - size(car_file()) == whole.len() - car_file().text().len());
    let longest = "#".repeat(64 * 1024);
    assert!(CarFile::new(&longest).is_some() && CarFile::new(&format!("{longest}#")).is_none());
    assert!(CarFile::new(&"\n".repeat(2000)).is_some() && CarFile::new(&"\n".repeat(2001)).is_none());
}
