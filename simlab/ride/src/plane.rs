//! Steady manoeuvres on the plane.

use math::{clamp, vec3};
use sim::{Car, State};
use tb_types::{ControlInput, Plane, DT, GRAVITY};

pub fn all(car: &Car) {
    turning(car, 50.0);
    turning(car, 150.0);
    slowing(car);
    pulling(car);
}

/// Rolling straight on without slip, in a gear.
pub fn rolling(car: &Car, speed: f64, gear: i32) -> State {
    let mut state = sim::initial(car);
    let spin = speed / (car.chassis.rear.tyre_radius - 0.004);
    state.chassis.velocity.x = speed;
    state.powertrain.wheel_spin = [spin; 4];
    state.powertrain.gear = gear;
    state.powertrain.next_gear = gear;
    if gear > 0 {
        let ratio = car.powertrain.gear_ratios[gear as usize - 1] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = (spin * ratio).max(car.powertrain.idle_speed);
    }
    state
}

pub fn forward_speed(state: &State) -> f64 {
    state.chassis.orientation.inverse().rotate(state.chassis.velocity).x
}

pub fn hold(state: &State, speed: f64) -> f64 {
    clamp(0.1 + 0.5 * (speed - forward_speed(state)), 0.0, 1.0)
}

/// Around a circle, a little faster every second. The understeer gradient is the slope of the steering by the
/// lateral acceleration from 0.1 to 0.4 g, as the circle's radius stays.
fn turning(car: &Car, radius: f64) {
    let (front, rear) = (&car.chassis.front, &car.chassis.rear);
    let wheelbase = front.position - rear.position;
    let start = (0.05 * GRAVITY * radius).sqrt();
    let mut state = rolling(car, start, if start > 8.0 { 3 } else { 2 });
    let (mut angle, mut time, mut turning) = (wheelbase / radius, 0.0, 0.0);
    // Sums for a straight line through steering, roll and rack force by acceleration.
    let mut sums = [[0.0f64; 4]; 3];
    let (mut count, mut peak, mut rack_peak, mut rack_peak_at) = (0.0, 0.0f64, 0.0f64, 0.0);
    let mut next = 1.0;
    println!("circle of {radius} m: lateral acceleration, steering, roll, rack force");
    while time < 200.0 {
        let input = ControlInput {
            steering: angle / car.chassis.steering_lock,
            throttle: hold(&state, start + 0.1 * time),
            ..ControlInput::NONE
        };
        let Ok(feedback) = sim::step(car, &Plane::FLAT, &mut state, &input) else {
            println!("  fault");
            return;
        };
        time += DT;
        let body = &state.chassis;
        let rate = body.orientation.inverse().rotate(body.angular_velocity).z;
        let speed = forward_speed(&state);
        turning += (speed * rate - turning) * 4.0 * DT;
        angle += 6.0 * wheelbase * (1.0 / radius - rate / speed) * DT;
        if time > 5.0 && rate / speed * radius < 0.97 {
            break;
        }
        let across = turning / GRAVITY;
        let roll = body.orientation.rotate(vec3(0.0, 1.0, 0.0)).z;
        peak = peak.max(turning);
        if feedback.rack_force.abs() > rack_peak && time > 5.0 {
            (rack_peak, rack_peak_at) = (feedback.rack_force.abs(), across);
        }
        if time > 5.0 && across > 0.1 && across < 0.4 {
            count += 1.0;
            for (sum, value) in sums.iter_mut().zip([angle, roll, feedback.rack_force]) {
                sum[0] += across;
                sum[1] += value;
                sum[2] += across * across;
                sum[3] += across * value;
            }
        }
        if across > 0.1 * next {
            println!(
                "  {:.1} g  {:6.3} deg  {:5.2} deg  {:7.0} N", 0.1 * next, angle.to_degrees(), roll.to_degrees(), feedback.rack_force
            );
            next += 1.0;
        }
    }
    let slope = |s: &[f64; 4]| (count * s[3] - s[0] * s[1]) / (count * s[2] - s[0] * s[0]);
    println!("  understeer gradient {:.3} deg/g", slope(&sums[0]).to_degrees());
    println!("  roll {:.3} deg/g", slope(&sums[1]).to_degrees());
    println!("  rack force {:.0} N/g, at most {rack_peak:.0} N at {rack_peak_at:.2} g", slope(&sums[2]));
    println!("  lateral limit {:.3} g", peak / GRAVITY);
}

fn pitch_of(state: &State) -> f64 {
    -state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0)).z
}

/// Straight on until it is steady. Gives the pitch in degrees per g, positive with the nose down.
fn steadily(car: &Car, start: State, wanted: f64, input: impl Fn(f64) -> ControlInput) -> Option<(f64, f64, State)> {
    let mut state = start;
    let mut pedal = 0.3;
    let mut felt = 0.0;
    for _ in 0..(2.5 / DT) as usize {
        let before = forward_speed(&state);
        sim::step(car, &Plane::FLAT, &mut state, &input(pedal)).ok()?;
        felt += ((forward_speed(&state) - before) / DT - felt) * 20.0 * DT;
        pedal = clamp(pedal + (wanted.abs() - felt * wanted.signum()) * 0.5 * DT, 0.0, 1.0);
    }
    Some((pitch_of(&state), felt / GRAVITY, state))
}

fn slowing(car: &Car) {
    for share in [0.3, 0.6, 0.9] {
        let start = rolling(car, 40.0, 0);
        let wanted = -share * GRAVITY;
        if let Some((pitch, felt, end)) = steadily(car, start, wanted, |brake| ControlInput { brake, ..ControlInput::NONE }) {
            let travel = end.chassis.travel;
            println!(
                "braking at {:.2} g: pitch {:.3} deg/g, front {:.1} mm, rear {:.1} mm",
                -felt, pitch.to_degrees() / -felt, 1e3 * travel[0], 1e3 * travel[2]
            );
        }
    }
}

fn pulling(car: &Car) {
    for (share, gear, speed) in [(0.2, 3, 12.0), (0.4, 2, 7.0)] {
        let start = rolling(car, speed, gear);
        let wanted = share * GRAVITY;
        if let Some((pitch, felt, end)) = steadily(car, start, wanted, |throttle| ControlInput { throttle, ..ControlInput::NONE }) {
            let travel = end.chassis.travel;
            println!(
                "pulling at {felt:.2} g: pitch {:.3} deg/g, front {:.1} mm, rear {:.1} mm",
                pitch.to_degrees() / felt, 1e3 * travel[0], 1e3 * travel[2]
            );
        }
    }
}
