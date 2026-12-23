//! Pairs of drives that have to agree: a drive and its mirror image, and a lap with ticks of two lengths.

use crate::drive::{Driver, Run, speed, yaw_rate};
use crate::estimate::Estimate;
use crate::report::{Report, shown};
use math::{Vec3, clamp, vec3};
use sim::{Car, State};
use std::f64::consts::PI;
use tb_types::{ControlInput, DT, Plane};

/// Two straights along x and two bends to the left, driven from the origin.
const STRAIGHT: f64 = 300.0;
const RADIUS: f64 = 60.0;
const LAP: f64 = 2.0 * (STRAIGHT + PI * RADIUS);
/// 6.7 m/s^2, about seven tenths of what the car can do.
const BEND_SPEED: f64 = 20.0;

/// Where the car is on the oval.
struct Place {
    distance: f64,
    /// Positive to the left.
    offset: f64,
    /// Of the centreline, in the way of driving.
    heading: f64,
    curvature: f64,
}

fn place(position: Vec3) -> Place {
    let (x, y) = (position.x, position.y);
    if x > STRAIGHT {
        return bend(x - STRAIGHT, y - RADIUS, STRAIGHT, 0.0);
    }
    if x < 0.0 {
        return bend(-x, RADIUS - y, 2.0 * STRAIGHT + PI * RADIUS, PI);
    }
    if y < RADIUS {
        return Place { distance: x, offset: y, heading: 0.0, curvature: 0.0 };
    }
    let distance = 2.0 * STRAIGHT + PI * RADIUS - x;
    Place { distance, offset: 2.0 * RADIUS - y, heading: PI, curvature: 0.0 }
}

/// `out` and `up` are from the bend's centre: along the straight that leads into it, and to the left of that.
fn bend(out: f64, up: f64, begins: f64, heading: f64) -> Place {
    let angle = elementary::atan2(out, -up);
    let offset = RADIUS - (out * out + up * up).sqrt();
    Place { distance: begins + angle * RADIUS, offset, heading: heading + angle, curvature: 1.0 / RADIUS }
}

/// Full throttle and firm braking on the straights, and a steady speed in the bends.
fn follow(car: &Car, driver: &mut Driver, state: &State) -> ControlInput {
    let here = place(state.chassis.position);
    let nose = state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
    let heading = elementary::atan2(nose.y, nose.x);
    let mut off = here.heading - heading;
    while off > PI {
        off -= 2.0 * PI;
    }
    let wheelbase = Estimate::of(car).wheelbase;
    let angle = 1.1 * wheelbase * here.curvature + 0.3 * off - 0.02 * here.offset;
    let steering = clamp(angle / car.chassis.steering_lock, -1.0, 1.0);

    let half = 0.5 * LAP;
    let along = here.distance % half;
    let now = speed(state);
    let (throttle, brake) = if along > STRAIGHT {
        (driver.hold(state, BEND_SPEED), 0.0)
    } else if now * now > BEND_SPEED * BEND_SPEED + 2.0 * 7.0 * (STRAIGHT - 10.0 - along) {
        // About 0.8 g, where three quarters of the pedal lock the wheels.
        (0.0, 0.55)
    } else {
        (driver.accelerate(state), 0.0)
    };
    if brake > 0.0 || along > STRAIGHT {
        driver.shift_down_if_due(state);
    } else {
        driver.shift_up_if_due(state);
    }
    driver.input(steering, throttle, brake)
}

/// One round of the oval from a standing start.
struct Lap<'a> {
    run: Run<'a, Plane>,
    driver: Driver,
    way: f64,
    fastest: f64,
    widest: f64,
}

impl<'a> Lap<'a> {
    fn new(car: &'a Car) -> Lap<'a> {
        let run = Run::new(car, Plane::FLAT, sim::initial(car));
        Lap { run, driver: Driver::new(car), way: 0.0, fastest: 0.0, widest: 0.0 }
    }

    /// Takes a step, and says with which input. `None` once the lap is over.
    fn next(&mut self) -> Option<ControlInput> {
        let here = place(self.run.state.chassis.position);
        let is_round = self.way > 0.75 * LAP && here.distance < 0.25 * LAP;
        if is_round || self.run.seconds() > 120.0 {
            return None;
        }
        let input = follow(self.run.car, &mut self.driver, &self.run.state);
        if !self.run.step(&input) {
            return None;
        }
        self.way += self.run.state.chassis.velocity.length() * DT;
        self.fastest = self.fastest.max(speed(&self.run.state));
        self.widest = self.widest.max(here.offset.abs());
        Some(input)
    }

    fn check(&self, report: &mut Report) {
        self.run.check_fault(report);
        let (seconds, fastest, widest) = (self.run.seconds(), shown(self.fastest), shown(self.widest));
        report.note(&format!("{seconds:.3} s, up to {fastest} m/s and {widest} m beside the line"));
        report.within_percent("way driven", self.way, LAP, 2.0, "m");
    }
}

/// The brakes stay off the tyres' peak. A wheel that is held on it goes over or comes back by the last bits of its
/// numbers, which aren't mirrored.
pub fn symmetry(car: &Car, report: &mut Report) {
    report.title(&format!("symmetry: a lap of {LAP:.0} m, and the same with the steering mirrored"));
    let mut lap = Lap::new(car);
    let mut mirrored = Run::new(car, Plane::FLAT, sim::initial(car));
    let (mut apart, mut turned) = (0.0_f64, 0.0_f64);
    while let Some(input) = lap.next() {
        if !mirrored.step(&ControlInput { steering: -input.steering, ..input }) {
            break;
        }
        let (here, there) = (lap.run.state.chassis.position, mirrored.state.chassis.position);
        apart = apart.max((here - vec3(there.x, -there.y, there.z)).length());
        turned = turned.max((yaw_rate(&lap.run.state) + yaw_rate(&mirrored.state)).abs());
    }
    lap.check(report);
    mirrored.check_fault(report);
    report.of("Symmetry").at_most("greatest distance from the mirror image", apart, 0.000_001, "m");
    report.of("Symmetry").at_most("greatest difference in yaw rate", turned, 0.000_001, "rad/s");
}

/// The inputs of a lap go to a second car too, whose ticks are half as long. No driver corrects what that changes, so
/// all of it adds up until the end of the lap.
pub fn timestep(car: &Car, report: &mut Report) {
    report.title(&format!("timestep: a lap of {LAP:.0} m, and its inputs again with two ticks for each"));
    let mut lap = Lap::new(car);
    let mut fine = sim::initial(car);
    let mut fault = None;
    while let Some(input) = lap.next() {
        for _ in 0..2 {
            if let Err(found) = sim::step_by(car, &Plane::FLAT, &mut fine, &input, 0.5 * DT) {
                fault = Some(found);
            }
        }
    }
    lap.check(report);
    report.holds("fault with the short ticks", fault.is_none(), &format!("{fault:?}"), "None");
    let (coarse, fine) = (&lap.run.state.chassis, &fine.chassis);
    let apart = (coarse.position - fine.position).length();
    report.note(&format!("the ends are {} m apart", shown(apart)));
    report.of("Timestep").at_most("distance of the ends, of the lap", 100.0 * apart / LAP, 1.0, "%");
    let faster = (coarse.velocity.length() - fine.velocity.length()).abs() / coarse.velocity.length();
    report.of("Timestep").at_most("difference in speed", 100.0 * faster, 1.0, "%");
    let turn = coarse.orientation.inverse().times(fine.orientation).rotate(vec3(1.0, 0.0, 0.0));
    let turned = elementary::atan2(turn.y, turn.x).abs() / (2.0 * PI);
    report.of("Timestep").at_most("difference in heading, of a full turn", 100.0 * turned, 1.0, "%");
}
