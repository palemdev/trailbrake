//! The reference drives. They use as much of the simulation as they can, and `Seen` says whether they still do.

use math::{clamp, vec3, wrap_half, UP};
use sim::{Car, Observer};
use tb_types::{Aids, ControlInput, Lap, LapTimes, Plane, Snapshot, Surface, SurfaceKind, DT};
use timing::Timer;
use track::Track;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Of what the player gets to see, and not of the state: a new field there changes no lap.
struct Digest {
    value: u64,
}

impl Digest {
    fn add(&mut self, word: u64) {
        for byte in 0..8 {
            self.value = (self.value ^ ((word >> (8 * byte)) & 0xff)).wrapping_mul(PRIME);
        }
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
        self.add(sector as u64 * 2 + is_valid as u64);
        self.add(times.last.map_or(0, |last| last.ticks * 2 + last.is_valid as u64));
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
    pub shifts_up: u32,
    pub shifts_down: u32,
    pub valid: u32,
    pub invalid: u32,
    pub faults: u32,
}

pub struct Result {
    pub digest: u64,
    /// Lines for people, who can see from them how much has changed.
    pub figures: Vec<String>,
    pub seen: Seen,
}

/// Whether this program, on this computer, drives as those do that the best laps and the hashes come from.
pub fn are_as_built() -> bool {
    let Ok(car) = car_file::parse_car(include_str!("reference.car")) else { return false };
    let Ok(track) = track::parse_track(include_str!("reference.track")) else { return false };
    let digest = format!("digest {:016x}", all(&car, &track).digest);
    include_str!("drives.txt").lines().next() == Some(digest.as_str())
}

pub fn all(car: &Car, track: &Track) -> Result {
    let mut result = Result { digest: 0, figures: Vec::new(), seen: Seen::default() };
    let mut digest = Digest { value: OFFSET };
    laps(car, track, &mut digest, &mut result);
    let normal = vec3(0.06, -0.08, 1.0).normalized_or(UP);
    for (name, aids) in [("without aids", Aids::NONE), ("with aids", Aids { has_abs: true, has_traction_control: true })] {
        slope(car, Plane { normal, surface: Surface { grip: 0.7, ..Surface::ASPHALT } }, name, aids, &mut digest, &mut result);
    }
    result.digest = digest.value;
    result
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

/// In m/s.
fn pace(lap: usize, distance: f64, length: f64) -> f64 {
    let bend = if lap == 2 { 15.0 } else { 20.5 };
    let mut slowest: f64 = 48.0;
    for (from, to) in [(185.0, 370.0), (660.0, 850.0)] {
        if distance >= from && distance <= to {
            return bend;
        }
        let ahead = if distance < from { from - distance } else { from + length - distance };
        slowest = slowest.min((bend * bend + 2.0 * 7.5 * ahead).sqrt());
    }
    slowest
}

/// Four laps from rest: near the limit, over the kerbs, beside the track with some spins, and into the wall and on.
fn laps(car: &Car, track: &Track, digest: &mut Digest, result: &mut Result) {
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
        let error = pace(lap, place, info.length) - speed;
        input.throttle = clamp(0.6 * error, 0.0, 1.0);
        input.brake = clamp(-0.35 * error, 0.0, 1.0);
        // On the last lap it turns off the first straight, and slides along the wall.
        if lap == 3 && (60.0..150.0).contains(&place) {
            input.steering = -0.12;
        }
        input.aids = Aids { has_abs: lap >= 1, has_traction_control: lap >= 1 };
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
        let is_on = |kind: SurfaceKind| now.wheels.iter().any(|wheel| wheel.surface == kind);
        let is_valid = matches!(times.lap, Lap::Timed { is_valid: true, .. });
        result.seen.only_kerb += (is_valid && is_on(SurfaceKind::Kerb) && !is_on(SurfaceKind::Asphalt)) as u32;
        if let (Some(done), Lap::Timed { ticks: 0, .. }) = (times.last, times.lap) {
            if last.last != times.last || matches!(last.lap, Lap::Timed { .. }) {
                lap += 1;
                let word = if done.is_valid { "valid" } else { "invalid" };
                *(if done.is_valid { &mut result.seen.valid } else { &mut result.seen.invalid }) += 1;
                result.figures.push(format!("lap {lap}: {:.3} s, {word}", done.ticks as f64 * DT));
            }
        }
        last = times;
        before = now;
    }
    result.figures.push(end_of("oval", &before));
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
fn slope(car: &Car, road: Plane, name: &str, aids: Aids, digest: &mut Digest, result: &mut Result) {
    let mut state = sim::standing(car, &road, math::ZERO, math::FORWARD);
    let mut observer = Observer::new(car);
    let mut before = observer.begin(car, &road, &state);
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
        let Ok(feedback) = sim::step(car, &road, &mut state, &input) else {
            result.seen.faults += 1;
            break;
        };
        let now = observer.after(car, &road, &state, &input, &feedback);
        note(&mut result.seen, &before, &now);
        digest.add_snapshot(&now);
        before = now;
    }
    result.figures.push(end_of(&format!("slope {name}"), &before));
}
