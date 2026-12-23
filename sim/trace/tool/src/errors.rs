//! How far a path is from the drive.

use math::{wrap_half, Quat};
use tb_types::{Snapshot, SurfaceKind};
use trace::Sample;

/// The greatest error of one kind, and when it was.
struct Worst {
    name: &'static str,
    unit: &'static str,
    /// In that unit.
    limit: f64,
    value: f64,
    at: u64,
}

impl Worst {
    fn new(name: &'static str, unit: &'static str, limit: f64) -> Worst {
        Worst { name, unit, limit, value: 0.0, at: 0 }
    }

    fn add(&mut self, value: f64, time: u64) {
        // One that isn't a number has to be seen too.
        let value = if value.is_nan() { f64::INFINITY } else { value };
        if value > self.value {
            self.value = value;
            self.at = time;
        }
    }
}

pub struct Errors {
    all: Vec<Worst>,
    /// In how many ticks the count of ticks, the lap or whether the car has hit a wall was wrong.
    held: u64,
    ticks: u64,
    /// Into a wall.
    hits: u64,
    /// With a wheel on a kerb, and with one beside the track.
    on_kerb: u64,
    beside: u64,
    last_blow: Option<u64>,
}

impl Errors {
    pub fn new() -> Errors {
        Errors {
            // For the picture, the first two are what counts. The cockpit camera is fixed to the body, where 0.3 mrad are
            // a quarter of a pixel. The others change within a few ticks if the driver does, or with the wheels on
            // kerbs, and then the blend is late or early by some of the 20 ticks.
            all: vec![
                Worst::new("place", "mm", 1.0),
                Worst::new("turn", "mrad", 0.3),
                Worst::new("velocity", "m/s", 0.25),
                Worst::new("wheel's centre", "mm", 10.0),
                Worst::new("wheel's steer", "mrad", 100.0),
                Worst::new("wheel's lean", "mrad", 10.0),
                Worst::new("wheel's angle", "mrad", 100.0),
                Worst::new("distance", "mm", 10.0),
                Worst::new("engine speed", "rad/s", 30.0),
            ],
            held: 0,
            ticks: 0,
            hits: 0,
            on_kerb: 0,
            beside: 0,
            last_blow: None,
        }
    }

    pub fn add(&mut self, drive: &Sample, path: &Sample, is_jump: bool) {
        let time = drive.time;
        let (a, b) = (&drive.snapshot, &path.snapshot);
        let blow = a.last_blow.map(|blow| blow.tick);
        if blow != self.last_blow && blow.is_some() && !is_jump {
            self.hits += 1;
        }
        self.last_blow = blow;
        self.ticks += 1;
        let is_on = |of: fn(SurfaceKind) -> bool| a.wheels.iter().any(|wheel| wheel.is_touching() && of(wheel.surface));
        if is_on(|kind| kind == SurfaceKind::Kerb) {
            self.on_kerb += 1;
        }
        if is_on(|kind| kind != SurfaceKind::Kerb && kind != SurfaceKind::Asphalt) {
            self.beside += 1;
        }
        if a.tick != b.tick || drive.lap != path.lap || a.last_blow.is_some() != b.last_blow.is_some() {
            self.held += 1;
        }
        let errors = [
            (a.body.position - b.body.position).length() * 1e3,
            angle_between(a.body.orientation, b.body.orientation) * 1e3,
            (a.body.velocity - b.body.velocity).length(),
            wheels(|i| (a.wheels[i].centre - b.wheels[i].centre).length() * 1e3),
            wheels(|i| (a.wheels[i].steer - b.wheels[i].steer).abs() * 1e3),
            wheels(|i| (a.wheels[i].lean - b.wheels[i].lean).abs() * 1e3),
            wheels(|i| wrap_half(a.wheels[i].angle - b.wheels[i].angle).abs() * 1e3),
            distance(a, b) * 1e3,
            (a.engine_speed - b.engine_speed).abs(),
        ];
        for i in 0..errors.len() {
            self.all[i].add(errors[i], time);
        }
    }

    /// Whether all are within their limits.
    pub fn report(&self) -> bool {
        let mut is_good = self.held == 0;
        println!(
            "{} ticks, {} of them on a kerb and {} beside the track, {} hits",
            self.ticks, self.on_kerb, self.beside, self.hits
        );
        println!("ticks, laps and blows are wrong in {} ticks", self.held);
        for worst in &self.all {
            let is_within = worst.value <= worst.limit;
            is_good = is_good && is_within;
            println!(
                "{:4} {:16} {:9.3} {:5} at {:>7}, limit {}",
                if is_within { "ok" } else { "FAIL" },
                worst.name,
                worst.value,
                worst.unit,
                worst.at,
                worst.limit
            );
        }
        is_good
    }
}

fn wheels(of: impl Fn(usize) -> f64) -> f64 {
    of(0).max(of(1)).max(of(2)).max(of(3))
}

fn angle_between(a: Quat, b: Quat) -> f64 {
    let turn = a.inverse().times(b);
    2.0 * math::vec3(turn.x, turn.y, turn.z).length()
}

fn distance(a: &Snapshot, b: &Snapshot) -> f64 {
    match (a.place, b.place) {
        (Some(a), Some(b)) => (a.distance - b.distance).abs(),
        (None, None) => 0.0,
        _ => f64::INFINITY,
    }
}
