//! Rough ground.

use super::plane::{forward_speed, hold, rolling};
use math::{clamp, smooth_step, vec3, Vec3, UP};
use sim::{Car, State};
use std::fs::File;
use std::io::{BufWriter, Write};
use tb_types::{ControlInput, Ground, Road, Segment, Surface, DT};

/// Ground with a height at every place.
struct Hills {
    height: fn(f64, f64) -> f64,
}

impl Road for Hills {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        // The slope between two points 2 mm apart. Where the ground jumps between them there is no slope.
        let slope = |ahead: f64, back: f64| if (ahead - back).abs() < 0.01 { (ahead - back) / 0.002 } else { 0.0 };
        let at = |x: f64, y: f64| (self.height)(point.x + x, point.y + y);
        let normal = vec3(-slope(at(0.001, 0.0), at(-0.001, 0.0)), -slope(at(0.0, 0.001), at(0.0, -0.001)), 1.0);
        Ground { point: vec3(point.x, point.y, at(0.0, 0.0)), normal: normal.normalized_or(UP), surface: Surface::ASPHALT }
    }
}

fn step(x: f64, _y: f64) -> f64 {
    if x > 30.0 { 0.05 } else { 0.0 }
}

/// 4 cm under the left wheels, with ends that rise over half a metre.
fn kerb(x: f64, y: f64) -> f64 {
    let along = smooth_step(30.0, 30.5, x) * (1.0 - smooth_step(60.0, 60.5, x));
    0.04 * along * smooth_step(0.3, 0.6, y)
}

/// Teeth under the left wheels: up 2.5 cm over 0.4 m, and straight down.
fn teeth(x: f64, y: f64) -> f64 {
    if x > 30.0 && x < 50.0 && y > 0.3 { 0.025 * ((x - 30.0) % 0.4) / 0.4 } else { 0.0 }
}

fn ledge(x: f64, _y: f64) -> f64 {
    if x > 30.0 { -0.2 } else { 0.0 }
}

/// 2 m high and 60 m long. At its top it curves by 1/91 m, which asks for 1.4 g at 35 m/s.
fn crest(x: f64, _y: f64) -> f64 {
    let along = clamp((x - 30.0) / 60.0, 0.0, 1.0);
    1.0 - elementary::cos(std::f64::consts::TAU * along)
}

/// 8% down onto level ground, with a curve of 1/125 m between them: 1.3 g more at 40 m/s.
fn foot(x: f64, _y: f64) -> f64 {
    let rest = 40.0 - x;
    if rest > 10.0 {
        0.08 * (rest - 5.0)
    } else if rest > 0.0 {
        0.004 * rest * rest
    } else {
        0.0
    }
}

fn from_middle(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// A round track that rises outwards at 10 degrees, and is level at 100 m from the origin.
fn bowl(x: f64, y: f64) -> f64 {
    0.176327 * (from_middle(x, y) - 100.0)
}

struct Case {
    name: &'static str,
    height: fn(f64, f64) -> f64,
    speed: f64,
    /// Seconds.
    length: f64,
    /// Over the ground at the start.
    drop: f64,
    /// Around the bowl.
    turns: bool,
}

const CASES: [Case; 8] = [
    Case { name: "step", height: step, speed: 30.0, length: 4.0, drop: 0.0, turns: false },
    Case { name: "kerb", height: kerb, speed: 30.0, length: 4.0, drop: 0.0, turns: false },
    Case { name: "teeth", height: teeth, speed: 30.0, length: 4.0, drop: 0.0, turns: false },
    Case { name: "drop", height: |_, _| 0.0, speed: 0.0, length: 4.0, drop: 0.2, turns: false },
    Case { name: "ledge", height: ledge, speed: 30.0, length: 4.0, drop: 0.0, turns: false },
    Case { name: "crest", height: crest, speed: 35.0, length: 5.0, drop: 0.0, turns: false },
    Case { name: "foot", height: foot, speed: 40.0, length: 4.0, drop: 0.0, turns: false },
    Case { name: "bank", height: bowl, speed: 30.0, length: 20.0, drop: 0.0, turns: true },
];

pub fn all(car: &Car, folder: Option<&str>) -> Result<(), String> {
    println!("case      load N       air ms  travel mm    body mm      rack N       off line  slowed  last 0.5 s: load N, up m/s");
    for case in &CASES {
        run(car, case, folder)?;
    }
    Ok(())
}

/// On the ground there, driving on in fourth gear, or standing or dropped from above.
fn start_of(car: &Car, case: &Case) -> State {
    let place = if case.turns { vec3(0.0, -100.0, 0.0) } else { vec3(0.0, 0.0, 3.0) };
    let mut state = sim::standing(car, &Hills { height: case.height }, place, vec3(1.0, 0.0, 0.0));
    state.chassis.position.z += case.drop;
    if case.speed > 0.0 {
        let moving = rolling(car, case.speed, 4);
        state.chassis.velocity = state.chassis.orientation.rotate(moving.chassis.velocity);
        state.powertrain = moving.powertrain;
    }
    if case.turns {
        state.chassis.angular_velocity.z = case.speed / 100.0;
    }
    state
}

struct Range {
    low: f64,
    high: f64,
}

impl Range {
    fn new() -> Range {
        Range { low: f64::INFINITY, high: f64::NEG_INFINITY }
    }

    fn add(&mut self, value: f64) {
        self.low = self.low.min(value);
        self.high = self.high.max(value);
    }

    fn width(&self) -> f64 {
        self.high - self.low
    }
}

fn run(car: &Car, case: &Case, folder: Option<&str>) -> Result<(), String> {
    let said = |error: std::io::Error| format!("{error}");
    let mut out = match folder {
        Some(folder) => Some(BufWriter::new(File::create(format!("{folder}/{}.csv", case.name)).map_err(said)?)),
        None => None,
    };
    if let Some(out) = &mut out {
        writeln!(out, "time,x,y,z,ground,speed,up,roll,pitch,rack,load_fl,load_fr,load_rl,load_rr,travel_fl,travel_fr,travel_rl,travel_rr").map_err(said)?;
    }
    let road = Hills { height: case.height };
    let mut state = start_of(car, case);
    let (mut loads, mut travel, mut body, mut rack) = (Range::new(), Range::new(), Range::new(), Range::new());
    let (mut last_load, mut last_up) = (Range::new(), Range::new());
    let (mut air, mut off_line) = (0u32, 0.0f64);
    let start = state.chassis.velocity.length();
    let steps = (case.length / DT) as u32;
    for tick in 0..steps {
        let place = state.chassis.position;
        let steering = if case.turns {
            let across = from_middle(place.x, place.y) - 100.0;
            let ahead = state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
            // Out of the circle, from the way that the car points.
            let out = (ahead.x * place.x + ahead.y * place.y) / from_middle(place.x, place.y);
            clamp((0.0235 + 0.02 * across + 0.4 * out) / car.chassis.steering_lock, -1.0, 1.0)
        } else {
            0.0
        };
        let throttle = if case.speed > 0.0 { hold(&state, case.speed) } else { 0.0 };
        let input = ControlInput { steering, throttle, ..ControlInput::NONE };
        let feedback = match sim::step(car, &road, &mut state, &input) {
            Ok(feedback) => feedback,
            Err(fault) => {
                println!("{:<8} {fault:?} after {tick} ms", case.name);
                return Ok(());
            }
        };
        let chassis = &state.chassis;
        let ground = (case.height)(chassis.position.x, chassis.position.y);
        for wheel in 0..4 {
            loads.add(feedback.loads[wheel]);
            travel.add(1e3 * chassis.travel[wheel]);
            if feedback.loads[wheel] <= 0.0 {
                air += 1;
            }
        }
        body.add(1e3 * (chassis.position.z - ground - car.chassis.mass_height));
        rack.add(feedback.rack_force);
        off_line = off_line.max(if case.turns { (from_middle(place.x, place.y) - 100.0).abs() } else { place.y.abs() });
        if tick + 500 >= steps {
            last_load.add(feedback.loads[0]);
            last_up.add(chassis.velocity.z);
        }
        if let Some(out) = &mut out {
            let left = chassis.orientation.rotate(vec3(0.0, 1.0, 0.0)).z;
            let nose = -chassis.orientation.rotate(vec3(1.0, 0.0, 0.0)).z;
            let [a, b, c, d] = feedback.loads;
            let [e, f, g, h] = chassis.travel;
            let (p, up, rack) = (chassis.position, chassis.velocity.z, feedback.rack_force);
            writeln!(
                out,
                "{:.3},{:.4},{:.4},{:.5},{ground:.5},{:.4},{up:.5},{left:.5},{nose:.5},{rack:.2},{a:.2},{b:.2},{c:.2},{d:.2},{e:.6},{f:.6},{g:.6},{h:.6}",
                (tick + 1) as f64 * DT, p.x, p.y, p.z, forward_speed(&state)
            )
            .map_err(said)?;
        }
    }
    println!(
        "{:<8} {:5.0} {:6.0} {:7} {:6.1} {:5.1} {:6.1} {:6.1} {:6.0} {:6.0} {:7.3} m {:7.3} {:9.3} {:9.6}",
        case.name, loads.low, loads.high, air, travel.low, travel.high, body.low, body.high, rack.low, rack.high, off_line,
        start - state.chassis.velocity.length(), last_load.width(), last_up.width()
    );
    match &mut out {
        Some(out) => out.flush().map_err(said),
        None => Ok(()),
    }
}
