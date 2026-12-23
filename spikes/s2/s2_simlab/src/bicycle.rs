//! What the car should do in a turn, by a bicycle model: each axle is one tyre in the middle, whose
//! camber, toe and grip follow from how the body leans. Like `estimate`, it shares no code with the
//! simulation.
//!
//! A textbook bicycle stops there. This car has a locking differential, which turns it back with a
//! nearly constant moment: at its limit it is friction, so no linear model has it. The model here has it
//! as that, so it can be compared with the car as it is.

use crate::estimate::{Estimate, GRAVITY, slip_at, stiffness_scale};
use s2_chassis::AxleParams;
use s2_math::clamp;
use s2_sim::{Car, DT};
use s2_tyre::MagicFormula;

struct Axle<'a> {
    params: &'a AxleParams,
    tyre: &'a MagicFormula,
    /// Of both wheels at rest.
    load: f64,
    /// From the whole car's centre of mass, never negative.
    distance: f64,
    /// Against the body's roll in N m per radian: the suspension's, the tyres', and both in series.
    suspension: f64,
    tyres: f64,
    together: f64,
    /// The overturning moment for each m/s^2 that doesn't lean the body. It comes through the links at
    /// the roll centre, and from the wheels themselves.
    direct: f64,
}

/// How an axle stands at some lateral acceleration.
struct Lean {
    /// The load that goes from the left wheel to the right one.
    moved: f64,
    /// Of the right wheel into bump.
    travel: f64,
    /// Of the body to the right, in rad.
    roll: f64,
}

pub struct Bicycle<'a> {
    car: &'a Car,
    estimate: Estimate<'a>,
    front: Axle<'a>,
    rear: Axle<'a>,
    /// Lean in rad for each m/s^2.
    roll_rate: f64,
    yaw_inertia: f64,
}

/// To a step of the steering at a steady speed.
pub struct Response {
    /// In rad/s, once it is steady.
    pub yaw_rate: f64,
    /// Seconds until the yaw rate first reaches 90% of that.
    pub rise_time: f64,
}

/// What acts along the car at a speed, before it turns.
struct Straight {
    drag: f64,
    rolling: f64,
    front_load: f64,
    rear_load: f64,
}

impl<'a> Bicycle<'a> {
    pub fn of(car: &'a Car) -> Bicycle<'a> {
        let chassis = &car.chassis;
        let estimate = Estimate::of(car);
        let front = axle(car, &estimate, true);
        let rear = axle(car, &estimate, false);
        let (front_height, rear_height) = (chassis.front.roll_centre, chassis.rear.roll_centre);
        let axis = front_height + (rear_height - front_height) * chassis.front.position / estimate.wheelbase;
        let arm = chassis.sprung_mass * (chassis.mass_height - axis);
        // The tyres give to the direct moment too. Gravity pulls on the body once it leans.
        let leaning = arm + front.direct * front.together / front.tyres + rear.direct * rear.together / rear.tyres;
        let roll_rate = leaning / (front.together + rear.together - arm * GRAVITY);
        let yaw_inertia = chassis.inertia.z + wheels_inertia(&front) + wheels_inertia(&rear);
        Bicycle { car, estimate, front, rear, roll_rate, yaw_inertia }
    }

    fn straight(&self, speed: f64) -> Straight {
        let chassis = &self.car.chassis;
        let pressure = speed * speed;
        let drag = chassis.drag * pressure;
        let rolling = self.estimate.air_and_rolling(speed) - drag;
        let backwards = drag * self.estimate.mass_height / self.estimate.wheelbase;
        Straight {
            drag,
            rolling,
            front_load: self.front.load + chassis.downforce_front * pressure - backwards,
            rear_load: self.rear.load + chassis.downforce_rear * pressure + backwards,
        }
    }

    /// The moment in N m that the differential can turn the car back with, when the rear tyres push
    /// with `push`. The shafts differ by the locking torque, so each tyre has half of it more or less.
    fn locking_moment(&self, push: f64) -> f64 {
        let (parts, radius) = (&self.car.powertrain, self.estimate.rear_radius);
        let input = push * radius / parts.efficiency;
        let locking = parts.differential_preload + parts.differential_ramp * input;
        locking / radius * 0.5 * self.rear.params.track
    }

    /// The same if both rear wheels turn alike. The outer one has the longer path and, since it carries
    /// more, a radius that is shorter by a third of what it sinks. So the inner one drives.
    fn locked_moment(&self, speed: f64, yaw_rate: f64, lean: &Lean, load: f64) -> f64 {
        let track = self.rear.params.track;
        let shorter = 2.0 * lean.moved / self.rear.params.tyre_stiffness / 3.0;
        let difference = track * yaw_rate / speed + shorter / self.estimate.rear_radius;
        0.5 * load * self.rear.tyre.stiffness_forward * difference * 0.5 * track
    }

    /// The road wheels turn at once by `angle` in rad, positive to the left. The tyres are linear. Their
    /// force follows their slip over the relaxation length, and the body leans at once.
    pub fn respond(&self, speed: f64, angle: f64) -> Response {
        let straight = self.straight(speed);
        let mass = self.estimate.mass;
        let (mut sideways, mut yaw_rate) = (0.0, 0.0);
        let (mut front_force, mut rear_force) = (0.0, 0.0);
        let mut yaw_rates: Vec<f64> = Vec::new();
        while (yaw_rates.len() as f64) * DT < 6.0 {
            let acceleration = (front_force + rear_force) / mass;
            let (front_lean, rear_lean) = (self.lean(&self.front, acceleration), self.lean(&self.rear, acceleration));
            let front_slip = angle - (sideways + self.front.distance * yaw_rate) / speed;
            let rear_slip = -(sideways - self.rear.distance * yaw_rate) / speed;
            let front_aim = side_force(&self.front, straight.front_load, front_slip, &front_lean);
            let rear_aim = side_force(&self.rear, straight.rear_load, rear_slip, &rear_lean);

            // The side forces point back by the slip angles.
            let push = straight.drag + straight.rolling + front_force * front_slip + rear_force * rear_slip;
            let limit = self.locking_moment(push);
            let locked = self.locked_moment(speed, yaw_rate, &rear_lean, straight.rear_load);
            let trail = self.front.tyre.trail * front_force + self.rear.tyre.trail * rear_force;
            let turning = self.front.distance * front_force
                - self.rear.distance * rear_force
                - trail
                - clamp(locked, -limit, limit);

            front_force += (front_aim - front_force) * speed / self.front.tyre.relaxation_left * DT;
            rear_force += (rear_aim - rear_force) * speed / self.rear.tyre.relaxation_left * DT;
            sideways += (acceleration - speed * yaw_rate) * DT;
            yaw_rate += turning / self.yaw_inertia * DT;
            yaw_rates.push(yaw_rate);
        }
        let steady = yaw_rates[yaw_rates.len() - 1];
        Response { yaw_rate: steady, rise_time: rise_time(&yaw_rates, steady) }
    }

    /// The most lateral acceleration on a circle, from grip and load transfer. An axle that slides sets it.
    ///
    /// The front tyres are at their peak or the rear ones are, which also push the car. Two moments load
    /// the front tyres and relieve the rear ones: that of the differential, and that of the steered front
    /// wheels, whose side forces point back and are greater on the outside. The tyres' trail, most of which
    /// has gone at the peak, is left out.
    pub fn peak(&self, radius: f64) -> f64 {
        let (mass, wheelbase) = (self.estimate.mass, self.estimate.wheelbase);
        let (front, rear) = (&self.front, &self.rear);
        let mut acceleration = 0.5 * GRAVITY;
        // How far the rear axle's path points out from where the car points, and what the axle pushes with.
        let (mut rear_slip, mut push) = (0.0_f64, 0.0);
        for _ in 0..200 {
            let straight = self.straight((acceleration * radius).sqrt());
            // The car points into the circle, so a part of its acceleration is forwards.
            let inwards = rear_slip - rear.distance / radius;
            let (forward_share, sideways_share) = elementary::sin_cos(inwards);
            let forwards = mass * acceleration * forward_share;
            let sideways = mass * acceleration * sideways_share;
            let backwards = forwards * self.estimate.mass_height / wheelbase;
            let front_load = straight.front_load - backwards;
            let rear_load = straight.rear_load + backwards;
            let front_lean = self.lean(front, acceleration);
            let front_most = most_sideways(front, front_load, &front_lean);
            let rear_most = most_sideways(rear, rear_load, &self.lean(rear, acceleration));
            let front_slip = elementary::atan(slip_for(front, front_most / front_load, 1.0));
            let steering = wheelbase / radius + front_slip - rear_slip;
            let (steering_sin, steering_cos) = elementary::sin_cos(steering);
            let surplus = 2.0 * front_lean.moved / front_load * front_most;
            let couple =
                (self.locking_moment(push) + surplus * steering_sin * 0.5 * front.params.track) / wheelbase;

            let by_front =
                (front_most * steering_cos - couple) * wheelbase / (rear.distance * mass * sideways_share);
            let rear_force = sideways * front.distance / wheelbase - couple;
            push = straight.drag + straight.rolling + front_most * steering_sin + forwards;
            let across = rear_force / rear_most;
            let along = push / rear_most * rear.tyre.grip_left / rear.tyre.grip_forward;
            let share = (across * across + along * along).sqrt();
            let slip = slip_for(rear, rear_most / rear_load, share.min(1.0)) * across / share.max(1e-9);
            rear_slip = 0.5 * (rear_slip + elementary::atan(slip));
            let by_rear = acceleration / share.max(1e-9);
            acceleration = 0.8 * acceleration + 0.2 * by_front.min(by_rear);
        }
        acceleration
    }

    fn lean(&self, axle: &Axle, acceleration: f64) -> Lean {
        let roll = self.roll_rate * acceleration;
        let through_springs = axle.together * (roll - axle.direct * acceleration / axle.tyres);
        Lean {
            moved: (through_springs + axle.direct * acceleration) / axle.params.track,
            travel: 0.5 * axle.params.track * through_springs / axle.suspension,
            roll,
        }
    }
}

fn axle<'a>(car: &'a Car, estimate: &Estimate<'a>, is_front: bool) -> Axle<'a> {
    let chassis = &car.chassis;
    let (params, tyre, other) = if is_front {
        (&chassis.front, &car.front_tyre, &chassis.rear)
    } else {
        (&chassis.rear, &car.rear_tyre, &chassis.front)
    };
    let (load, other_load, height) = if is_front {
        (estimate.front_load, estimate.rear_load, estimate.front_height)
    } else {
        (estimate.rear_load, estimate.front_load, estimate.rear_height)
    };
    // The bar's rate is a force at each wheel by the difference of their travels.
    let suspension = (0.5 * params.spring + params.anti_roll) * params.track * params.track;
    let tyres = 0.5 * params.tyre_stiffness * params.track * params.track;
    let sprung = chassis.sprung_mass * other.position.abs() / estimate.wheelbase;
    Axle {
        params,
        tyre,
        load,
        distance: estimate.wheelbase * other_load / estimate.weight(),
        suspension,
        tyres,
        together: suspension * tyres / (suspension + tyres),
        direct: sprung * params.roll_centre + 2.0 * params.unsprung_mass * height,
    }
}

/// About the car's vertical axis.
fn wheels_inertia(axle: &Axle) -> f64 {
    let half = 0.5 * axle.params.track;
    2.0 * axle.params.unsprung_mass * (axle.params.position * axle.params.position + half * half)
}

/// Of an axle with `load` whose slip angle is `slip`, by the slope of its tyres' curves. That slope and
/// the camber's thrust go by load, so the wheel with more of it counts for more.
fn side_force(axle: &Axle, load: f64, slip: f64, lean: &Lean) -> f64 {
    let right = 0.5 + lean.moved / load;
    let left = 1.0 - right;
    let toe = right * axle.params.toe.at(lean.travel) - left * axle.params.toe.at(-lean.travel);
    // Positive if the tops lean to the left.
    let camber = left * axle.params.camber.at(-lean.travel) - right * axle.params.camber.at(lean.travel) - lean.roll;
    load * (axle.tyre.stiffness_left * (slip + toe) + axle.tyre.camber_thrust * camber)
}

/// The peak force of both tyres. The loaded one gains less than the other one loses.
fn most_sideways(axle: &Axle, load: f64, lean: &Lean) -> f64 {
    let mut force = 0.0;
    for side in [-1.0, 1.0] {
        let own = (0.5 * load + side * lean.moved).max(0.0);
        let excess = own / axle.tyre.nominal_load - 1.0;
        force += axle.tyre.grip_left * (1.0 - axle.tyre.load_sensitivity * excess) * own;
    }
    force
}

/// The tangent of the slip angle that gives `share` of the peak, which is `friction` times the load.
fn slip_for(axle: &Axle, friction: f64, share: f64) -> f64 {
    let tyre = axle.tyre;
    let steepness = stiffness_scale(tyre.stiffness_left, tyre.shape_left, friction);
    slip_at(share, steepness, tyre.shape_left, tyre.curvature_left)
}

/// Seconds until the first of these rates, one for each step, that is 90% of the steady one.
pub fn rise_time(yaw_rates: &[f64], steady: f64) -> f64 {
    for i in 0..yaw_rates.len() {
        if yaw_rates[i] / steady >= 0.9 {
            return (i + 1) as f64 * DT;
        }
    }
    f64::INFINITY
}
