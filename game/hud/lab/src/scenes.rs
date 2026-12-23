//! The situations. Most come from driving the simulated car, so that loads and slips are what the game will show.

use play::{Phase, Snapshot};
use s2_math::vec3;
use s2_sim::{Car, ControlInput, Fault, Feedback, Plane, State, DT};

pub struct Scene {
    pub name: &'static str,
    pub snapshot: Snapshot,
    pub phase: Phase,
    pub frames_per_second: f64,
    pub is_bright: bool,
}

const RPM: f64 = 30.0 / std::f64::consts::PI;

fn input(steering: f64, throttle: f64, brake: f64) -> ControlInput {
    ControlInput { steering, throttle, brake, shift_up: 0, shift_down: 0 }
}

/// The car on its way at `speed` m/s in `gear`.
fn rolling(car: &Car, speed: f64, gear: i32) -> State {
    let mut state = s2_sim::initial(car);
    let spin = speed / 0.302;
    state.chassis.velocity = vec3(speed, 0.0, 0.0);
    state.powertrain.wheel_spin = [spin; 4];
    if gear > 0 {
        let ratio = car.powertrain.gear_ratios[gear as usize - 1] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = spin * ratio;
    }
    state.powertrain.gear = gear;
    state.powertrain.next_gear = gear;
    state
}

fn drive(car: &Car, mut state: State, control: ControlInput, seconds: f64) -> Snapshot {
    let plane = Plane { normal: vec3(0.0, 0.0, 1.0), grip: 1.0 };
    let mut feedback = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: vec3(0.0, 0.0, 0.0) };
    for _ in 0..(seconds / DT) as u32 {
        if let Ok(felt) = s2_sim::step(car, &plane, &mut state, &control) {
            feedback = felt;
        }
    }
    let power = &state.powertrain;
    println!(
        "  {:.1} km/h, {:.0} rpm in {}, loads {:.0?}, spin {:.1?}, {:?}",
        state.chassis.velocity.length() * 3.6,
        power.engine_speed * RPM,
        power.gear,
        feedback.loads,
        power.wheel_spin,
        feedback.acceleration,
    );
    Snapshot { state, epoch: 0, wheel_angle: [0.0; 4], control, feedback }
}

pub fn all(car: &Car) -> Vec<Scene> {
    let mut scenes = Vec::new();
    let mut add = |name: &'static str, snapshot: Snapshot, phase: Phase, is_bright: bool| {
        scenes.push(Scene { name, snapshot, phase, frames_per_second: 143.7, is_bright });
    };
    let standing = drive(car, s2_sim::initial(car), input(0.0, 0.0, 0.0), 1.0);
    add("standstill", standing, Phase::Running, false);

    // The task's numbers, which no gear of this car has together, on loads and slips of a real corner.
    let mut corner = drive(car, rolling(car, 33.5, 4), input(0.085, 0.45, 0.0), 1.5);
    corner.state.powertrain.gear = 3;
    corner.state.powertrain.next_gear = 3;
    corner.state.powertrain.engine_speed = 5000.0 / RPM;
    let factor = 120.0 / 3.6 / corner.state.chassis.velocity.length();
    corner.state.chassis.velocity = corner.state.chassis.velocity * factor;
    add("cornering", corner, Phase::Running, false);
    add("cornering-bright", corner, Phase::Running, true);

    add("near-limit", drive(car, rolling(car, 33.5, 4), input(0.2, 0.6, 0.0), 1.2), Phase::Running, false);
    add("limiter", drive(car, rolling(car, 12.0, 1), input(0.0, 1.0, 0.0), 3.0), Phase::Running, false);
    add("shift-hint", drive(car, rolling(car, 23.0, 2), input(-0.02, 1.0, 0.0), 0.25), Phase::Running, true);
    add("locked", drive(car, rolling(car, 35.0, 4), input(0.0, 0.0, 1.0), 0.6), Phase::Running, false);
    add("sliding", drive(car, rolling(car, 22.0, 2), input(-0.5, 1.0, 0.0), 1.0), Phase::Running, false);

    let mut stalled = standing;
    stalled.state.powertrain.is_stalled = true;
    stalled.state.powertrain.engine_speed = 0.0;
    add("stalled", stalled, Phase::Running, false);
    add("paused", corner, Phase::Paused, false);
    let mut faulted = corner;
    faulted.state.fault = Some(Fault::OutOfRange);
    add("faulted", faulted, Phase::Faulted, true);

    let mut strange = standing;
    strange.state.powertrain.gear = -1;
    strange.state.powertrain.next_gear = -1;
    strange.state.chassis.velocity = vec3(f64::NAN, 0.0, 0.0);
    strange.state.powertrain.engine_speed = f64::INFINITY;
    strange.feedback.loads = [f64::NAN, f64::INFINITY, -1.0, 1e300];
    strange.feedback.acceleration = vec3(f64::NAN, 1e300, 0.0);
    strange.control = input(f64::NAN, f64::NAN, 2.0);
    add("strange", strange, Phase::Running, false);
    scenes
}
