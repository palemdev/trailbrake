//! The reference drives. They use as much of the simulation as they can, and `Seen` says whether they still do.

use math::{clamp, vec3, wrap_half, Vec3, LEFT, UP};
use sim::{Car, Observer};
use tb_types::{
    Aids, Barrier, ControlInput, Ground, Lap, LapTimes, Plane, Road, Segment, Snapshot, Surface, SurfaceKind, TrackPoint,
    Under, Weather, DT,
};
use timing::Timer;
use track::Track;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Of what the player gets to see, and not of the state: a new field there changes no lap.
struct Digest {
    value: u64,
    /// Without which laps count.
    driving: u64,
}

fn mixed(value: u64, word: u64) -> u64 {
    (0..8).fold(value, |value, byte| (value ^ ((word >> (8 * byte)) & 0xff)).wrapping_mul(PRIME))
}

impl Digest {
    fn add(&mut self, word: u64) {
        self.add_judged(word, word);
    }

    /// `driving` is the word without what says whether the lap counts.
    fn add_judged(&mut self, word: u64, driving: u64) {
        self.value = mixed(self.value, word);
        self.driving = mixed(self.driving, driving);
    }

    fn add_numbers(&mut self, numbers: &[f64]) {
        for number in numbers {
            self.add(number.to_bits());
        }
    }

    fn add_snapshot(&mut self, now: &Snapshot) {
        let body = &now.body;
        let (at, speed, turn, turning) = (body.position, body.velocity, body.orientation, body.angular_velocity);
        self.add_numbers(&[at.x, at.y, at.z, speed.x, speed.y, speed.z]);
        self.add_numbers(&[turn.w, turn.x, turn.y, turn.z, turning.x, turning.y, turning.z]);
        self.add(now.gear as u64);
        self.add(now.last_blow.map_or(0, |blow| blow.tick + 1));
    }

    fn add_times(&mut self, times: &LapTimes) {
        let (ticks, sector, is_valid) = match times.lap {
            Lap::None => (0, 0, false),
            Lap::Out => (1, 0, false),
            Lap::Timed { ticks, sector, is_valid } => (2 + ticks, sector, is_valid),
        };
        self.add(ticks);
        self.add_judged(sector as u64 * 2 + is_valid as u64, sector as u64);
        self.add_judged(
            times.last.map_or(0, |last| last.ticks * 2 + last.is_valid as u64),
            times.last.map_or(0, |last| last.ticks + 1),
        );
    }
}

/// How many ticks the drives spent on what matters.
#[derive(Default)]
pub struct Seen {
    pub kerb: u32,
    /// Of the whole car, on a valid lap and with a wheel on a kerb but none on asphalt.
    pub only_kerb: u32,
    pub grass: u32,
    pub gravel: u32,
    pub run_off: u32,
    pub backward: u32,
    pub abs: u32,
    pub traction: u32,
    pub blows: u32,
    /// Hits against a wall with a wheel on the asphalt, on a lap that counted until then.
    pub street_blows: u32,
    pub shifts_up: u32,
    pub shifts_down: u32,
    pub valid: u32,
    pub invalid: u32,
    pub faults: u32,
    /// Of the whole car, where the water is clearly deeper than elsewhere.
    pub pool: u32,
}

/// The same car with driven front wheels, and with smaller ones behind, since the free wheels' size counts. The file decides
/// more than the axle by both, so it has to be read again.
pub fn front_driven(text: &str) -> std::result::Result<Car, String> {
    let text = text.replace("[powertrain]", "[powertrain]\ndrive = front");
    let (before, after) = text.rsplit_once("tyre_radius = 0.306").ok_or("its rear wheels have another size")?;
    car_file::parse_car(&format!("{before}tyre_radius = 0.300{after}")).map_err(|error| error.to_string())
}

pub struct Result {
    pub digest: u64,
    /// The same without which laps count, for a change of nothing but the rules for that.
    pub driving: u64,
    /// Lines for people, who can see from them how much has changed.
    pub figures: Vec<String>,
    pub seen: Seen,
    /// Of the drives with driven front wheels alone.
    pub seen_in_front: Seen,
}

/// Whether this program, on this computer, drives as those do that the best laps and the hashes come from.
pub fn are_as_built() -> bool {
    let Ok(car) = car_file::parse_car(include_str!("reference.car")) else { return false };
    let Ok(front) = front_driven(include_str!("reference.car")) else { return false };
    let Ok(track) = track::parse_track(include_str!("reference.track")) else { return false };
    let digest = format!("digest {:016x}", all(&car, &front, &track).digest);
    include_str!("drives.txt").lines().next() == Some(digest.as_str())
}

/// `front` is the car with driven front wheels. It only drives on the slope, since kerbs, grass, walls and laps are the same
/// for it.
pub fn all(car: &Car, front: &Car, track: &Track) -> Result {
    let mut result =
        Result { digest: 0, driving: 0, figures: Vec::new(), seen: Seen::default(), seen_in_front: Seen::default() };
    let mut digest = Digest { value: OFFSET, driving: OFFSET };
    laps(car, track, &DRY, "", &mut digest, &mut result);
    slopes(car, "", &mut digest, &mut result);
    street(car, track, &mut digest, &mut result);
    let seen = std::mem::take(&mut result.seen);
    slopes(front, " with driven front wheels", &mut digest, &mut result);
    result.seen_in_front = std::mem::replace(&mut result.seen, seen);
    (result.digest, result.driving) = (digest.value, digest.driving);
    result
}

/// The same car and track in the damp and in the rain, on rain tyres. They have a digest of their own, so that a change that
/// only the wet notices leaves the laps of the dry as they are.
pub fn wet(car: &Car, track: &Track) -> Result {
    let mut result =
        Result { digest: 0, driving: 0, figures: Vec::new(), seen: Seen::default(), seen_in_front: Seen::default() };
    let mut digest = Digest { value: OFFSET, driving: OFFSET };
    for (weather, pace) in [(Weather::Damp, DAMP), (Weather::Rain, RAIN)] {
        let (car, track) = (car.for_weather(weather), track.clone().in_weather(weather));
        laps(&car, &track, &pace, &format!("{}: ", weather.name()), &mut digest, &mut result);
    }
    let surface = Surface { water: Weather::Rain.water(), ..Surface::ASPHALT };
    let road = Rained(Plane { normal: vec3(0.03, -0.04, 1.0).normalized_or(UP), surface });
    let aids = Aids { has_abs: true, has_traction_control: true };
    slope(&car.for_weather(Weather::Rain), &road, "rain", aids, &mut digest, &mut result);
    (result.digest, result.driving) = (digest.value, digest.driving);
    result
}

/// A plane in the rain, which also cools the tyres.
struct Rained(Plane);

impl Road for Rained {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        self.0.ground(point, near)
    }

    fn weather(&self) -> Weather {
        Weather::Rain
    }
}

fn slopes(car: &Car, what: &str, digest: &mut Digest, result: &mut Result) {
    let normal = vec3(0.06, -0.08, 1.0).normalized_or(UP);
    let road = Plane { normal, surface: Surface { grip: 0.7, ..Surface::ASPHALT } };
    for (aids, name) in [(Aids::NONE, "without aids"), (Aids { has_abs: true, has_traction_control: true }, "with aids")] {
        slope(car, &road, &format!("{name}{what}"), aids, digest, result);
    }
}

fn note(seen: &mut Seen, before: &Snapshot, now: &Snapshot) {
    for wheel in &now.wheels {
        if wheel.is_touching() {
            match wheel.surface {
                SurfaceKind::Asphalt => {}
                SurfaceKind::Kerb => seen.kerb += 1,
                SurfaceKind::Grass => seen.grass += 1,
                SurfaceKind::Gravel => seen.gravel += 1,
                SurfaceKind::RunOff => seen.run_off += 1,
            }
        }
    }
    seen.backward += (now.body.orientation.inverse().rotate(now.body.velocity).x < -1.0) as u32;
    seen.abs += (now.aids.brakes != [1.0; 4]) as u32;
    seen.traction += (now.aids.throttle < 1.0) as u32;
    seen.blows += (now.last_blow.is_some() && now.last_blow != before.last_blow) as u32;
    seen.shifts_up += (now.gear > before.gear && before.gear > 0) as u32;
    seen.shifts_down += (now.gear < before.gear && now.gear > 0) as u32;
}

/// How far to the left of the centreline to drive on each lap, by the distance along it.
fn aim(lap: usize, distance: f64) -> f64 {
    let is_in = |from: f64, to: f64| distance >= from && distance < to;
    match lap {
        // The kerbs on the inside of both bends. In the second one no wheel stays on the asphalt, which is allowed.
        1 if is_in(230.0, 310.0) => 6.3,
        1 if is_in(720.0, 790.0) => 6.9,
        // The run-off and the gravel beside the first bend, the grass on the straight, and the kerb at the exit.
        2 if is_in(190.0, 250.0) => -8.5,
        2 if is_in(250.0, 330.0) => -14.0,
        2 if is_in(420.0, 560.0) => -8.0,
        2 if is_in(820.0, 890.0) => -6.4,
        _ => 0.0,
    }
}

/// How fast to drive.
struct Pace {
    /// In the bends in m/s, and on the lap that leaves the track.
    bend: f64,
    wide_bend: f64,
    /// Before them, in m/s^2.
    slowing: f64,
    /// The lap from which on the aids are on. Without them, a full throttle spins the car in the wet.
    aided_from: usize,
    /// The most throttle. This driver only knows where the road goes, and weaves off a wet one at full power.
    throttle: f64,
}

const DRY: Pace = Pace { bend: 20.5, wide_bend: 15.0, slowing: 7.5, aided_from: 1, throttle: 1.0 };
const DAMP: Pace = Pace { bend: 16.0, wide_bend: 13.0, slowing: 6.0, aided_from: 0, throttle: 0.8 };
const RAIN: Pace = Pace { bend: 14.5, wide_bend: 12.0, slowing: 4.5, aided_from: 0, throttle: 0.5 };

/// In m/s.
fn speed_at(pace: &Pace, lap: usize, distance: f64, length: f64) -> f64 {
    let bend = if lap == 2 { pace.wide_bend } else { pace.bend };
    let mut slowest: f64 = 48.0;
    for (from, to) in [(185.0, 370.0), (660.0, 850.0)] {
        if distance >= from && distance <= to {
            return bend;
        }
        let ahead = if distance < from { from - distance } else { from + length - distance };
        slowest = slowest.min((bend * bend + 2.0 * pace.slowing * ahead).sqrt());
    }
    slowest
}

/// Four laps from rest: near the limit, over the kerbs, beside the track with some spins, and into the wall and on.
/// In the rain the time is up in the third.
fn laps(car: &Car, track: &Track, pace: &Pace, what: &str, digest: &mut Digest, result: &mut Result) {
    let info = track.info();
    let lock = sim::info(car).steering_lock;
    let mut state = sim::standing(car, track, info.start, info.start_facing);
    let mut observer = Observer::new(car);
    let mut timer = Timer::new(info);
    let mut before = observer.begin(car, track, &state);
    let mut last = timer.after(&before);
    let mut lap = 0;
    let mut input = ControlInput::NONE;
    let mut shifted_at = 0;
    let mut near = Segment::UNKNOWN;
    for tick in 0..190_000 {
        let place = before.place.map_or(0.0, |place| place.distance);
        let body = &before.body;
        let own = body.orientation.inverse();
        let speed = own.rotate(body.velocity).x;
        // Towards a point ahead, as one follows a car on a rope.
        let ahead = 6.0 + 0.35 * speed.abs();
        let centre = track.centre(place + ahead);
        let target = centre.position + centre.left * aim(lap, (place + ahead) % info.length);
        let way = own.rotate(target - body.position);
        let bend = 2.0 * way.y / (way.x * way.x + way.y * way.y).max(1.0);
        input.steering = clamp(math::divide_or(bend * 2.6, lock, 0.0), -1.0, 1.0);
        let error = speed_at(pace, lap, place, info.length) - speed;
        input.throttle = clamp(0.6 * error, 0.0, pace.throttle);
        input.brake = clamp(-0.35 * error, 0.0, 1.0);
        // On the last lap it turns off the first straight, and slides along the wall.
        if lap == 3 && (60.0..150.0).contains(&place) {
            input.steering = -0.12;
        }
        input.aids = Aids { has_abs: lap >= pace.aided_from, has_traction_control: lap >= pace.aided_from };
        shift(&mut input, &before, tick, &mut shifted_at, false);

        let Ok(feedback) = sim::step(car, track, &mut state, &input) else {
            result.seen.faults += 1;
            break;
        };
        let now = observer.after(car, track, &state, &input, &feedback);
        note(&mut result.seen, &before, &now);
        let times = timer.after(&now);
        digest.add_snapshot(&now);
        digest.add_times(&times);
        let depth = track.ground(now.body.position, &mut near).surface.water;
        result.seen.pool += (depth > 1.5 * track.weather().water()) as u32;
        let is_on = |kind: SurfaceKind| now.wheels.iter().any(|wheel| wheel.surface == kind);
        let is_valid = matches!(times.lap, Lap::Timed { is_valid: true, .. });
        result.seen.only_kerb += (is_valid && is_on(SurfaceKind::Kerb) && !is_on(SurfaceKind::Asphalt)) as u32;
        if let (Some(done), Lap::Timed { ticks: 0, .. }) = (times.last, times.lap) {
            if last.last != times.last || matches!(last.lap, Lap::Timed { .. }) {
                lap += 1;
                let word = if done.is_valid { "valid" } else { "invalid" };
                *(if done.is_valid { &mut result.seen.valid } else { &mut result.seen.invalid }) += 1;
                result.figures.push(format!("{what}lap {lap}: {:.3} s, {word}", done.ticks as f64 * DT));
            }
        }
        last = times;
        before = now;
    }
    result.figures.push(end_of(&format!("{what}oval"), &before));
}

/// The oval with a wall to the right of its first straight, so close that a car hits it with wheels on the asphalt.
struct Street<'a> {
    track: &'a Track,
}

/// To the right of the centreline in m. The asphalt ends at 6 m.
const WALL: f64 = 5.0;

impl Road for Street<'_> {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        self.track.ground(point, near)
    }

    fn under(&self, point: Vec3, near: &mut Segment) -> Under {
        self.track.under(point, near)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        // The straight goes along x, and all of the oval is to the left of it.
        Some(Barrier { point: vec3(point.x, -WALL, point.z), normal: LEFT, depth: -WALL - point.y })
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        self.track.place(point, near)
    }
}

/// From rest over the line, a light touch of the wall on the first lap, and then a hard hit.
fn street(car: &Car, track: &Track, digest: &mut Digest, result: &mut Result) {
    let info = track.info();
    let lock = sim::info(car).steering_lock;
    let road = Street { track };
    let mut state = sim::standing(car, &road, info.start, info.start_facing);
    let mut observer = Observer::new(car);
    let mut timer = Timer::new(info);
    let mut before = observer.begin(car, &road, &state);
    timer.after(&before);
    let mut input = ControlInput::NONE;
    let mut shifted_at = 0;
    let mut counted = false;
    for tick in 0..12_000 {
        let place = before.place.map_or(0.0, |place| if place.distance > 500.0 { 0.0 } else { place.distance });
        let body = &before.body;
        let own = body.orientation.inverse();
        let aside = if (15.0..60.0).contains(&place) || place >= 110.0 { -7.0 } else { 0.0 };
        let ahead = if place >= 110.0 { 14.0 } else { 40.0 };
        let way = own.rotate(vec3(body.position.x + ahead, aside, 0.0) - body.position);
        let bend = 2.0 * way.y / (way.x * way.x + way.y * way.y).max(1.0);
        input.steering = clamp(math::divide_or(bend * 2.6, lock, 0.0), -1.0, 1.0);
        input.throttle = if place < 110.0 { 1.0 } else { 0.0 };
        shift(&mut input, &before, tick, &mut shifted_at, false);
        let Ok(feedback) = sim::step(car, &road, &mut state, &input) else {
            result.seen.faults += 1;
            break;
        };
        let now = observer.after(car, &road, &state, &input, &feedback);
        note(&mut result.seen, &before, &now);
        let times = timer.after(&now);
        digest.add_snapshot(&now);
        digest.add_times(&times);
        if let (Some(blow), Lap::Timed { is_valid, .. }) = (now.last_blow, times.lap) {
            if now.last_blow != before.last_blow {
                let is_on = now.wheels.iter().any(|wheel| wheel.surface == SurfaceKind::Asphalt);
                // One on a lap that is spoilt already says nothing about the rule.
                result.seen.street_blows += (is_on && counted) as u32;
                let word = if is_valid { "valid" } else { "invalid" };
                result.figures.push(format!("street: hits the wall at {:.2} m/s, and the lap is {word}", blow.speed));
            }
        }
        counted = matches!(times.lap, Lap::Timed { is_valid: true, .. });
        before = now;
    }
    result.figures.push(end_of("street", &before));
}

fn end_of(name: &str, now: &Snapshot) -> String {
    let at = now.body.position;
    format!("{name}: ends at {:.2}, {:.2}, {:.2} m with {:.2} m/s", at.x, at.y, at.z, now.body.velocity.length())
}

/// By the engine's speed, with a third of a second between two shifts.
fn shift(input: &mut ControlInput, now: &Snapshot, tick: u64, shifted_at: &mut u64, wants_reverse: bool) {
    if tick < *shifted_at + 350 {
        return;
    }
    let is_up = if wants_reverse { false } else { now.gear < 1 || (now.engine_speed > 700.0 && now.gear < 6) };
    let is_down = if wants_reverse { now.gear >= 0 } else { now.gear > 1 && now.engine_speed < 330.0 };
    if is_up {
        input.shift_up = input.shift_up.wrapping_add(1);
    } else if is_down {
        input.shift_down = input.shift_down.wrapping_add(1);
    }
    if is_up || is_down {
        *shifted_at = tick;
    }
}

/// What the hands do depends only on the time: full throttle, hard braking and swerves on a slippery slope, and then
/// backward.
fn slope(car: &Car, road: &impl Road, name: &str, aids: Aids, digest: &mut Digest, result: &mut Result) {
    let mut state = sim::standing(car, road, math::ZERO, math::FORWARD);
    let mut observer = Observer::new(car);
    let mut before = observer.begin(car, road, &state);
    let mut input = ControlInput { aids, ..ControlInput::NONE };
    let mut shifted_at = 0;
    for tick in 0..60_000 {
        let time = tick as f64 * DT;
        let (is_back, phase) = (time >= 48.0, time % 12.0);
        (input.throttle, input.brake) = if is_back {
            if time < 51.0 { (0.0, 1.0) } else { (0.5, 0.0) }
        } else if phase < 8.0 {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        // A triangle, whose period has nothing to do with that of the pedals.
        let swing = wrap_half(time * 1.3).abs() / std::f64::consts::PI;
        input.steering = 0.16 * (2.0 * swing - 1.0);
        shift(&mut input, &before, tick, &mut shifted_at, is_back);
        let Ok(feedback) = sim::step(car, road, &mut state, &input) else {
            result.seen.faults += 1;
            break;
        };
        let now = observer.after(car, road, &state, &input, &feedback);
        note(&mut result.seen, &before, &now);
        digest.add_snapshot(&now);
        before = now;
    }
    result.figures.push(end_of(&format!("slope {name}"), &before));
}
