//! A car that drives, and a microphone.

use audio::{Voice, Volumes};
use math::{vec3, Vec3, UP, ZERO};
use sim::{Car, Observer, State};
use tb_types::{ControlInput, Ground, Plane, Road, Segment, Snapshot, Surface, SurfaceKind, Under, DT, KMH_PER_M_S, RPM_PER_RAD_S};
use std::f64::consts::TAU;

/// The sound of a drive, frame by frame, as the game would make it.
pub struct Take {
    voice: Voice,
    rate: f64,
    /// Between two frames in s.
    frame: f64,
    pub samples: Vec<f32>,
    pub table: String,
    pub has_fault: bool,
}

impl Take {
    pub fn new(car: &Car, rate: u32, frame: f64, volumes: Volumes) -> Take {
        let mut voice = Voice::new(&sim::info(car), rate);
        voice.set_volumes(volumes);
        let table = String::from("s,rpm,torque,throttle,gear,kmh,front left,front right,rear left,rear right\n");
        Take { voice, rate: rate as f64, frame: frame.max(DT), samples: Vec::new(), table, has_fault: false }
    }

    /// From now on.
    pub fn set_wet(&mut self, water: f64, rain: f64) {
        self.voice.set_wet(audio::Wet { water, rain });
    }

    fn seconds(&self) -> f64 {
        self.samples.len() as f64 / self.rate
    }

    /// The next frame's sound, for `seconds`.
    pub fn play(&mut self, snapshot: Option<&Snapshot>, seconds: f64) {
        if let Some(shot) = snapshot {
            let grip = |i: usize| shot.wheels[i].grip_used;
            self.table.push_str(&format!(
                "{:.4},{:.1},{:.1},{:.2},{},{:.1},{:.2},{:.2},{:.2},{:.2}\n",
                self.seconds(),
                shot.engine_speed * RPM_PER_RAD_S,
                shot.engine_torque,
                shot.control.throttle,
                shot.gear,
                shot.body.velocity.length() * KMH_PER_M_S,
                grip(0),
                grip(1),
                grip(2),
                grip(3)
            ));
        }
        let start = self.samples.len();
        let end = ((start as f64 / self.rate + seconds) * self.rate).round() as usize;
        self.samples.resize(end, 0.0);
        self.voice.play(snapshot, &mut self.samples[start..]);
    }

    pub fn pause(&mut self, seconds: f64) {
        let frames = (seconds / self.frame).round() as usize;
        for _ in 0..frames {
            self.play(None, self.frame);
        }
    }
}

/// Asphalt up to `edge` to the left of the x axis, then a kerb of `width`, then something softer.
#[derive(Clone, Copy)]
pub struct Verge {
    pub edge: f64,
    pub width: f64,
    pub beyond: SurfaceKind,
    /// From valley to top in m, every `PITCH` m. 0 is a smooth kerb.
    pub ribs: f64,
}

pub const PITCH: f64 = 0.45;

impl Verge {
    fn has_ribs(&self, y: f64) -> bool {
        self.ribs > 0.0 && y >= self.edge && y < self.edge + self.width
    }
}

impl Road for Verge {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let surface = if point.y < self.edge {
            Surface::ASPHALT
        } else if point.y < self.edge + self.width {
            Surface { kind: SurfaceKind::Kerb, grip: 0.9, rolling_resistance: 0.0, water: 0.0 }
        } else if self.beyond == SurfaceKind::Gravel {
            Surface { kind: SurfaceKind::Gravel, grip: 0.55, rolling_resistance: 0.15, water: 0.0 }
        } else {
            Surface { kind: SurfaceKind::Grass, grip: 0.45, rolling_resistance: 0.04, water: 0.0 }
        };
        if !self.has_ribs(point.y) {
            return Ground::even(vec3(point.x, point.y, 0.0), UP, surface);
        }
        let (sin, cos) = (TAU * point.x / PITCH).sin_cos();
        let slope = 0.5 * self.ribs * TAU / PITCH * sin;
        let normal = vec3(-slope, 0.0, 1.0).normalized_or(UP);
        Ground { point: vec3(point.x, point.y, -0.5 * self.ribs * cos), normal, base: UP, surface }
    }

    fn under(&self, point: Vec3, near: &mut Segment) -> Under {
        let surface = self.ground(point, near).surface;
        if self.has_ribs(point.y) {
            Under { surface, rib_height: self.ribs, ribs: vec3(1.0 / PITCH, 0.0, 0.0), bumps: 0.0 }
        } else {
            Under { surface, rib_height: 0.0, ribs: ZERO, bumps: 0.0 }
        }
    }
}

pub struct Stage<'a, R> {
    pub car: &'a Car,
    pub road: R,
    pub state: State,
    pub control: ControlInput,
    observer: Observer,
    pub latest: Snapshot,
    /// Ticks since the last frame.
    since: f64,
}

pub const FLAT: Plane = Plane::FLAT;

impl<'a, R: Road> Stage<'a, R> {
    /// Rolling straight ahead in a gear, or at rest and idling if the speed is 0.
    pub fn new(car: &'a Car, road: R, speed: f64, gear: usize) -> Stage<'a, R> {
        let spin = speed / 0.302;
        let mut state = sim::initial(car);
        state.chassis.velocity = vec3(speed, 0.0, 0.0);
        state.powertrain.wheel_spin = [spin; 4];
        state.powertrain.gear = gear as i32;
        state.powertrain.next_gear = gear as i32;
        let ratio = if gear > 0 { car.powertrain.gear_ratios[gear - 1] } else { 0.0 };
        state.powertrain.engine_speed = (spin * ratio * car.powertrain.final_ratio).max(car.powertrain.idle_speed);
        let mut observer = Observer::new(car);
        let latest = observer.begin(car, &road, &state);
        Stage { car, road, state, control: ControlInput::NONE, observer, latest, since: 0.0 }
    }

    pub fn speed(&self) -> f64 {
        self.state.chassis.velocity.length()
    }

    pub fn engine_speed(&self) -> f64 {
        self.state.powertrain.engine_speed
    }

    /// Back to where it began, with a new epoch.
    pub fn reset(&mut self, state: State) {
        self.state = state;
        self.latest = self.observer.begin(self.car, &self.road, &self.state);
    }

    pub fn shift(&mut self, direction: i32) {
        if direction > 0 {
            self.control.shift_up = self.control.shift_up.wrapping_add(1);
        } else {
            self.control.shift_down = self.control.shift_down.wrapping_add(1);
        }
    }

    pub fn is_shifting(&self) -> bool {
        self.latest.gear != self.latest.next_gear
    }

    /// Drives on for `seconds`. The driver acts once per tick, and knows how long this stretch has taken so far.
    pub fn run(&mut self, take: &mut Take, seconds: f64, mut driver: impl FnMut(&mut Stage<'a, R>, f64)) {
        let blow = self.latest.last_blow;
        for tick in 0..(seconds / DT).round() as usize {
            driver(self, tick as f64 * DT);
            match sim::step(self.car, &self.road, &mut self.state, &self.control) {
                Ok(feedback) => {
                    self.latest = self.observer.after(self.car, &self.road, &self.state, &self.control, &feedback);
                    if self.latest.last_blow.is_none() {
                        self.latest.last_blow = blow;
                    }
                }
                Err(_) => take.has_fault = true,
            }
            self.since += DT;
            if self.since >= take.frame - 1e-9 {
                take.play(Some(&self.latest), take.frame);
                self.since -= take.frame;
            }
        }
    }

    /// The throttle and brake that hold a speed in m/s.
    pub fn hold(&mut self, speed: f64) {
        let short = speed - self.speed();
        self.control.throttle = math::clamp(0.12 + 0.35 * short, 0.0, 1.0);
        self.control.brake = math::clamp(-0.15 * (short + 1.0), 0.0, 1.0);
    }
}
