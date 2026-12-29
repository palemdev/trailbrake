//! What the sound goes by: a few numbers out of a `Snapshot`, all of them safe, that can glide from one to the next.

use math::{blend, clamp, clamp_finite, divide_or, smooth_step};
use tb_types::{CarInfo, Snapshot, SurfaceKind, Wheel};

/// Ribs of a kerb this high in m make all of their sound, and higher ones up to half as much again.
const RIBS: f64 = 0.008;
/// A tyre on ribs with this share of its load at rest counts as one that stands on them with all of it.
const ON_RIBS: f64 = 0.3;
/// In s. A light wheel leaves the ground between two ribs, and more than one snapshot may see it there. So on ribs a load
/// counts for about this long.
const HOLD: f64 = 0.1;
/// Below this share of their sound, ribs begin or end.
const FEW_RIBS: f64 = 0.02;

/// Beyond what any car does, in rad/s and m/s. The sound stays the same from there on.
const FASTEST_ENGINE: f64 = 2000.0;
const FASTEST: f64 = 150.0;
/// The engine's friction by its peak torque, at rest and what the limiter's speed adds. What it takes to turn the engine
/// is burnt too, so a torque of 0 is still some gas.
const FRICTION: f64 = 0.04;
const FRICTION_BY_SPEED: f64 = 0.21;
/// A car that holds more than this in m/s^2 in a slow turn stands on slicks, so it is a racing car, with a wing
/// or without. The body that the game makes up goes by the same, in the view's `coupe.rs`.
const SLICKS: f64 = 10.8;
/// A racing car with so few cylinders or fewer has a turbo.
const FEW_CYLINDERS: usize = 4;

/// What the sound needs to know of the car for good, in ranges that are safe to divide by.
#[derive(Clone, Copy)]
pub struct Facts {
    pub idle_speed: f64,
    pub speed_limit: f64,
    pub peak_torque: f64,
    pub cylinders: usize,
    /// It has an open exhaust and gears with straight teeth.
    pub is_racing: bool,
    pub has_turbo: bool,
    /// Of the front and the rear wheels.
    radius: [f64; 2],
    load: [f64; 2],
    /// The driven wheels, with which the gears turn.
    driven: [usize; 2],
}

pub const MOST_CYLINDERS: usize = 12;

impl Facts {
    pub fn new(car: &CarInfo) -> Facts {
        let safe = |x: f64, low: f64, high: f64| clamp(clamp_finite(x, low, high), low, high);
        let speed_limit = safe(car.speed_limit, 100.0, FASTEST_ENGINE);
        let cylinders = (car.cylinders as usize).clamp(1, MOST_CYLINDERS);
        let is_racing = car.turning_grip > SLICKS;
        Facts {
            idle_speed: safe(car.idle_speed, 20.0, 0.8 * speed_limit),
            speed_limit,
            peak_torque: safe(car.peak_torque, 1.0, 1e5),
            cylinders,
            is_racing,
            has_turbo: is_racing && cylinders <= FEW_CYLINDERS,
            radius: [safe(car.front.wheel_radius, 0.05, 2.0), safe(car.rear.wheel_radius, 0.05, 2.0)],
            load: [safe(car.front.load_at_rest, 100.0, 1e5), safe(car.rear.load_at_rest, 100.0, 1e5)],
            driven: car.driven_wheels(),
        }
    }
}

/// One tyre. Its shares of the surfaces are 0 or 1, and in between while it goes from one to the next.
#[derive(Clone, Copy, Default)]
pub struct Tyre {
    pub grip_used: f64,
    /// Of the tread over the ground in m/s.
    pub slip_speed: f64,
    /// By the load at rest, up to 2.5. On ribs it swings quicker than there are snapshots, so there it only says whether
    /// the tyre is on the ground.
    pub load: f64,
    /// How far it is locked, from 0 to 1.
    pub lock: f64,
    pub asphalt: f64,
    pub kerb: f64,
    pub grass: f64,
    pub gravel: f64,
    /// How high the ribs of the kerb below it are, by those with all of the sound, up to 1.5.
    pub ribs: f64,
    /// How many it crosses in a second.
    pub rib_rate: f64,
    /// How strong the bumps of the asphalt are, from 0 to 1.
    pub bumps: f64,
}

#[derive(Clone, Copy, Default)]
pub struct Scene {
    /// Of the engine in rad/s.
    pub engine_speed: f64,
    /// How much the engine burns, from 0 for none to 1 for all that it can.
    pub gas: f64,
    pub throttle: f64,
    /// Of the car in m/s.
    pub speed: f64,
    /// Of the driven wheels in rad/s.
    pub wheel_spin: f64,
    /// On the road in mm.
    pub water: f64,
    /// How hard it rains, from 0 to 1.
    pub rain: f64,
    pub tyres: [Tyre; 4],
}

impl Scene {
    pub fn of(snapshot: &Snapshot, facts: &Facts) -> Scene {
        let speed = clamp_finite(snapshot.body.velocity.length(), 0.0, FASTEST);
        let engine_speed = clamp_finite(snapshot.engine_speed, 0.0, FASTEST_ENGINE);
        let torque = clamp_finite(snapshot.engine_torque / facts.peak_torque, -1.0, 1.0);
        let friction = FRICTION + FRICTION_BY_SPEED * engine_speed / facts.speed_limit;
        let [left, right] = facts.driven;
        let spin = 0.5 * (clamp_finite(snapshot.wheels[left].spin, -1000.0, 1000.0) + clamp_finite(snapshot.wheels[right].spin, -1000.0, 1000.0));
        let mut tyres = [Tyre::default(); 4];
        for i in 0..4 {
            tyres[i] = Tyre::of(&snapshot.wheels[i], speed, facts.radius[i / 2], facts.load[i / 2]);
        }
        Scene {
            engine_speed,
            gas: if snapshot.is_stalled { 0.0 } else { clamp((torque + friction) / (1.0 + friction), 0.0, 1.0) },
            throttle: clamp_finite(snapshot.control.throttle, 0.0, 1.0),
            speed,
            wheel_spin: spin.abs(),
            water: 0.0,
            rain: 0.0,
            tyres,
        }
    }

    /// This one, which comes `elapsed` s after another one.
    pub fn after(mut self, before: &Scene, elapsed: f64) -> Scene {
        let kept = (-elapsed / HOLD).exp();
        for i in 0..4 {
            let (tyre, last) = (&mut self.tyres[i], &before.tyres[i]);
            tyre.load = tyre.load.max(kept * last.load.min(1.0) * tyre.ribs.min(1.0));
        }
        self
    }

    /// `share` of the way from this one to another.
    pub fn toward(&self, other: &Scene, share: f64) -> Scene {
        let mut tyres = self.tyres;
        for i in 0..4 {
            tyres[i] = self.tyres[i].toward(&other.tyres[i], share);
        }
        Scene {
            engine_speed: blend(self.engine_speed, other.engine_speed, share),
            gas: blend(self.gas, other.gas, share),
            throttle: blend(self.throttle, other.throttle, share),
            speed: blend(self.speed, other.speed, share),
            wheel_spin: blend(self.wheel_spin, other.wheel_spin, share),
            water: blend(self.water, other.water, share),
            rain: blend(self.rain, other.rain, share),
            tyres,
        }
    }
}

impl Tyre {
    fn of(wheel: &Wheel, speed: f64, radius: f64, load_at_rest: f64) -> Tyre {
        let load = clamp_finite(divide_or(wheel.load, load_at_rest, 0.0), 0.0, 2.5);
        let ribs = clamp_finite(wheel.ribs.height / RIBS, 0.0, 1.5);
        let load = blend(load, clamp(load / ON_RIBS, 0.0, 1.0), ribs.min(1.0));
        let ratio = clamp_finite(wheel.slip_ratio, -100.0, 100.0);
        let sideways = speed * clamp_finite(wheel.slip_tangent, -3.0, 3.0);
        // The slip ratio means little for a car that hardly moves, while its wheels may well spin.
        let forward = clamp_finite(wheel.spin, -1000.0, 1000.0).abs() * radius - speed;
        let is = |kind: SurfaceKind| if wheel.surface == kind { 1.0 } else { 0.0 };
        Tyre {
            grip_used: clamp_finite(wheel.grip_used, 0.0, 10.0),
            slip_speed: clamp((forward * forward + sideways * sideways).sqrt(), 0.0, FASTEST),
            load,
            lock: smooth_step(0.5, 0.95, -ratio) * smooth_step(0.5, 3.0, speed),
            asphalt: is(SurfaceKind::Asphalt) + is(SurfaceKind::RunOff),
            kerb: is(SurfaceKind::Kerb),
            grass: is(SurfaceKind::Grass),
            gravel: is(SurfaceKind::Gravel),
            ribs,
            rib_rate: clamp_finite(wheel.ribs.rate, 0.0, FASTEST / 0.4),
            bumps: clamp_finite(wheel.bumps, 0.0, 1.0),
        }
    }

    fn toward(&self, other: &Tyre, share: f64) -> Tyre {
        // Where ribs end, their rate stays until they have faded, and where they begin, it is there at once. If it came
        // from 0 or went there, each kerb would begin and end with a howl.
        let rib_rate = if other.ribs < FEW_RIBS {
            self.rib_rate
        } else if self.ribs < FEW_RIBS {
            other.rib_rate
        } else {
            blend(self.rib_rate, other.rib_rate, share)
        };
        Tyre {
            grip_used: blend(self.grip_used, other.grip_used, share),
            slip_speed: blend(self.slip_speed, other.slip_speed, share),
            load: blend(self.load, other.load, share),
            lock: blend(self.lock, other.lock, share),
            asphalt: blend(self.asphalt, other.asphalt, share),
            kerb: blend(self.kerb, other.kerb, share),
            grass: blend(self.grass, other.grass, share),
            gravel: blend(self.gravel, other.gravel, share),
            ribs: blend(self.ribs, other.ribs, share),
            bumps: blend(self.bumps, other.bumps, share),
            rib_rate,
        }
    }
}
