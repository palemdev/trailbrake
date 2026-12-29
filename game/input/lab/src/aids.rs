//! What a driver with ABS and traction control does and feels. The other manoeuvres have a car without them.

use crate::bench::{in_this_weather, pedal, Bench, KMH};
use crate::driver::moved;
use crate::report::{Report, name_of};
use crate::road::{weather, TestRoad, GRASS, GRAVEL};
use sim::Car;
use tb_types::{Aids, Source, Surface, DT};

const ABS: Aids = Aids { has_abs: true, has_traction_control: false };
const DAMP: Surface = Surface { grip: 0.75, ..Surface::ASPHALT };

/// A slip ratio that no wheel has which still turns well.
const LOCKS: f64 = -0.45;

struct Stop {
    /// From 100 km/h to rest, in m.
    distance: f64,
    /// The slip ratio that is furthest below 0, above a walking pace.
    drag: f64,
    /// For how long a wheel slipped by more than `LOCKS`, in s.
    locked: f64,
    /// Of the pedal just before the car stood.
    pedal: f64,
    /// The furthest that the pedal moved in one tick, up and down.
    rise: f64,
    fall: f64,
    has_fault: bool,
}

/// The whole pedal at once, whatever it is, with these aids until `switched` seconds and with the others from then on.
fn stop(car: &Car, road: TestRoad, source: Source, first: Aids, switched: f64, second: Aids) -> Stop {
    let mut bench = Bench::on(car, road, source, 100.0 * KMH, 3);
    // Wheels that brake below their limit slip a little, and the control unit takes that for a slower car. After a second
    // of it ABS lets go at 11 km/h, instead of at 7.
    let slowest = if switched > 0.0 { 3.5 } else { 3.0 };
    let mut result = Stop { distance: 0.0, drag: 0.0, locked: 0.0, pedal: 0.0, rise: 0.0, fall: 0.0, has_fault: false };
    while bench.look().speed > 0.1 && bench.seconds() < 20.0 {
        bench.raw.aids = if bench.seconds() < switched { first } else { second };
        bench.raw.brake = if source == Source::Gamepad { moved(bench.raw.brake, 1.0) } else { 1.0 };
        let before = bench.control.brake;
        bench.step();
        let now = bench.look();
        if now.speed > slowest {
            let drag = now.front_drag.min(now.rear_drag);
            result.drag = result.drag.min(drag);
            result.locked += if drag > LOCKS { 0.0 } else { DT };
        }
        result.pedal = bench.control.brake;
        result.rise = result.rise.max(result.pedal - before);
        result.fall = result.fall.max(before - result.pedal);
    }
    result.distance = bench.look().x;
    result.has_fault = bench.has_fault;
    result
}

/// A key and a mouse button with ABS go all the way down, and leave the slip to it.
pub fn keys(car: &Car, report: &mut Report) {
    /// The key takes a quarter of a second to the end of its way, and the trigger a tenth.
    const LONGER: f64 = 1.05;
    report.title("abs: 100 km/h to rest with ABS, with the full trigger, a key and a mouse button");
    report.line("  ground   source    distance m  of the trigger's  lowest slip ratio  pedal at the end");
    for (name, road) in [
        ("asphalt", TestRoad::FLAT),
        ("damp   ", TestRoad::of(DAMP)),
        ("grass  ", TestRoad::of(GRASS)),
        ("gravel ", TestRoad::of(GRAVEL)),
    ] {
        let mut trigger = 0.0;
        for source in [Source::Gamepad, Source::Keyboard, Source::Mouse] {
            let seen = stop(car, road, source, ABS, 0.0, ABS);
            if source == Source::Gamepad {
                trigger = seen.distance;
            }
            let share = seen.distance / trigger;
            report.line(&format!(
                "  {name}  {}  {:10.1}  {share:16.2}  {:17.2}  {:16.2}",
                name_of(source), seen.distance, seen.drag, seen.pedal,
            ));
            let label = format!("{name} {}", name_of(source).trim_end());
            report.check(!seen.has_fault && seen.drag > LOCKS, &format!("{label}: ABS keeps every wheel turning"));
            report.check(share < LONGER && seen.pedal == 1.0, &format!("{label}: all the way down, and stops as well"));
        }
    }
    let with = stop(car, TestRoad::FLAT, Source::Keyboard, ABS, 0.0, ABS);
    let without = stop(car, TestRoad::FLAT, Source::Keyboard, Aids::NONE, 0.0, Aids::NONE);
    report.check(with.distance < 0.95 * without.distance, "a key stops the car sooner with ABS than without");

    report.line("  switched after 1 s, a key  distance m  lowest slip ratio  pedal at the end  most per tick up  down");
    for (name, first, second, last) in [("off", ABS, Aids::NONE, pedal(car, 0.9, 0.0)), ("on ", Aids::NONE, ABS, 1.0)] {
        let seen = stop(car, TestRoad::FLAT, Source::Keyboard, first, 1.0, second);
        report.line(&format!(
            "  {name}  {:33.1}  {:17.2}  {:16.2}  {:16.4}  {:4.4}",
            seen.distance, seen.drag, seen.pedal, seen.rise, seen.fall,
        ));
        // With ABS 4 per s down, and always 6 per s up, which are the rates of a key.
        let is_even = seen.rise < 4.001 * DT && seen.fall < 6.001 * DT;
        report.check(is_even, &format!("ABS switched {}: the pedal doesn't jump", name.trim_end()));
        // Brakes that could lock the wheels twice over do so before the key has come back to where they turn again.
        // In the wet, any brakes could.
        let longest = if weather().is_wet() { 0.25 } else { garage::expected(car, 0.0, 0.25) };
        let ends = (seen.pedal - last).abs() < 0.001 && seen.locked <= longest;
        let label = format!("ABS switched {}: wheels locked for {:.2} s, and the pedal ends at {last:.2}", name.trim_end(), seen.locked);
        report.check(ends, &label);
    }
}

struct Feel {
    name: &'static str,
    road: TestRoad,
    kmh: f64,
    gear: usize,
    stick: f64,
    throttle: f64,
    brake: f64,
    /// Whether the heavy motor has to pulse.
    is_pulsing: bool,
    /// The most that it may do besides the pulses, and what the light one's strongest has to be within.
    between: f64,
    high: (f64, f64),
}

/// The motors with both aids on, seen once a frame as the game does it.
pub fn rumble(car: &Car, report: &mut Report) {
    const BEGIN: f64 = 0.5;
    const END: f64 = 2.0;
    const PULSE: f64 = 0.7;
    // The slower speed in m/s at which ABS lets go, and a little more.
    const NEARLY: f64 = 4.0;
    report.title("aided: the motors with ABS and traction control, by frames per second, from 0.5 to 2 s or the end of a stop");
    report.line("  what                       frames/s  pulses/s  low motor: most between them   high motor: most");
    let row = |name, road, kmh, throttle, brake| {
        let (gear, stick, is_pulsing, between, high) = (3, 0.0, brake > 0.8, 0.0, (0.0, 0.0));
        Feel { name, road, kmh, gear, stick, throttle, brake, is_pulsing, between, high }
    };
    let (flat, damp, gravel) = (TestRoad::FLAT, TestRoad::of(DAMP), TestRoad::of(GRAVEL));
    let rows = [
        row("the full brake         ", flat, 100.0, 0.0, 1.0),
        row("braking below the limit", flat, 100.0, 0.0, pedal(car, 0.8, 100.0 * KMH)),
        row("the brake, damp        ", damp, 100.0, 0.0, 1.0),
        Feel { between: 0.35, high: (0.1, 0.4), ..row("the brake, in gravel   ", gravel, 100.0, 0.0, 1.0) },
        Feel { gear: 1, high: (0.3, 0.35), ..row("driving off, damp      ", damp, 1.0, 1.0, 0.0) },
        Feel { gear: 1, between: 0.65, high: (0.3, 0.4), ..row("driving off, in gravel ", gravel, 1.0, 1.0, 0.0) },
        // On a wet road the tail moves a little, and one feels it.
        Feel { gear: 2, stick: 0.8, between: if weather().is_wet() { 0.1 } else { 0.0 }, high: (0.3, 0.35), ..row("out of a corner        ", flat, in_this_weather(car, 45.0), 1.0, 0.0) },
    ];
    for Feel { name, road, kmh, gear, stick, throttle, brake, is_pulsing, between, high } in rows {
        for frames_per_second in [30.0, 60.0, 144.0, 240.0] {
            let mut bench = Bench::on(car, road, Source::Gamepad, kmh * KMH, gear);
            bench.raw.aids = Aids::ALL;
            let (mut count, mut before, mut rest, mut most_high, mut next) = (0.0, 0.0, 0.0_f64, 0.0_f64, BEGIN);
            while bench.seconds() < END && (brake == 0.0 || bench.look().speed > NEARLY) {
                bench.raw.steering = moved(bench.raw.steering, stick);
                bench.raw.throttle = moved(bench.raw.throttle, throttle);
                bench.raw.brake = moved(bench.raw.brake, brake);
                bench.step();
                if bench.seconds() >= next {
                    next += 1.0 / frames_per_second;
                    let (now_low, now_high) = bench.rumble();
                    if now_low >= PULSE && before < PULSE {
                        count += 1.0;
                    }
                    if now_low < PULSE {
                        rest = rest.max(now_low);
                    }
                    before = now_low;
                    most_high = most_high.max(now_high);
                }
            }
            let pulses = count / (bench.seconds() - BEGIN);
            report.line(&format!("  {name}  {frames_per_second:8.0}  {pulses:8.1}  {rest:28.2}  {most_high:17.2}"));
            let fits = if is_pulsing { pulses > 11.0 && pulses < 13.0 } else { count == 0.0 };
            let is_clear = rest <= between && most_high >= high.0 && most_high <= high.1;
            let label = format!("{} at {frames_per_second} frames per second: the motors are clear", name.trim_end());
            report.check(!bench.has_fault && fits && is_clear, &label);
        }
    }
}
