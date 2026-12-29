//! What the car can do at each speed, worked out from its data by hand calculations: steady turns, full brakes and full
//! throttle on a level road, with the loads that each of them moves between the wheels.

use math::{clamp, divide_or, Vec3};
use powertrain::PowertrainParams;
use sim::Car;
use tb_types::{Weather, GRAVITY};
use tyre::MagicFormula;

#[cfg(test)]
mod tests;

/// A gear is left for the one below it at this share of the speed at which one shifts up from that.
const SHIFT_DOWN: f64 = 0.9;
/// Between two rows in m/s.
const ROW_STEP: f64 = 1.0;
const ROWS: usize = 111;
/// Steps of the tables of what a turn leaves, and the speed in m/s at which they are worked out.
const SHARES: usize = 40;
const USUAL_SPEED: f64 = 30.0;
/// At their peak the front wheels' side forces point back by about this angle, in rad.
const FRONT_SLIP: f64 = 0.16;
/// The car then points into the bend by this much, so that the engine has to push it to the inside too.
const NOSE_IN: f64 = 0.10;

/// At one speed. All but `resistance` is what the tyres hold, as an acceleration in m/s^2 and never negative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// To the side, with both axles at their best.
    pub turn: f64,
    /// Backwards, with the pedal where the first axle is about to lock.
    pub brake: f64,
    /// Forwards, on the driven wheels.
    pub push: f64,
    /// What the air and the rolling tyres take away, as an acceleration.
    pub resistance: f64,
    /// The downforce by the weight.
    pub downforce: f64,
}

/// One gear, from first on.
#[derive(Clone, Debug)]
pub struct Gear {
    /// The speed in m/s at which to shift up. The top gear has the one where the fuel is cut.
    pub up_speed: f64,
    /// The force of the driven wheels in N with the throttle open and closed, by the speed in m/s, in steps of 1 m/s. The
    /// second is negative.
    pub open: Vec<f64>,
    pub closed: Vec<f64>,
    /// The car's mass in kg with what its turning parts add to it in this gear.
    pub mass: f64,
}

#[derive(Clone, Debug)]
pub struct Limits {
    /// Of the car's outline in m.
    pub length: f64,
    pub width: f64,
    pub mass: f64,
    /// About the vertical axis, with the wheels, in kg m^2.
    pub yaw_inertia: f64,
    /// By the speed in steps of 1 m/s.
    pub rows: Vec<Row>,
    /// What is left of `brake` and of `push` in a turn, by the share of `turn` that it takes, in even steps from 0 to 1.
    pub brake_left: Vec<f64>,
    pub push_left: Vec<f64>,
    pub gears: Vec<Gear>,
    pub shift_time: f64,
    /// The force of all four brakes in N with the pedal down, if no wheel locks.
    pub brake_force: f64,
    /// Friction of the front tyres to the side at the load they have at rest.
    pub front_grip: f64,
}

impl Limits {
    /// On a dry road. `car` has to be valid.
    pub fn of(car: &Car) -> Limits {
        Limits::in_weather(car, Weather::Dry)
    }

    /// The same on a road away from its pools. The car has to be ready for this weather, as `Car::for_weather` makes it.
    pub fn in_weather(car: &Car, weather: Weather) -> Limits {
        let whole = Whole::of(car);
        let share = |speed: f64| car.water.share(weather.water(), speed);
        let usual = whole.with_grip(share(USUAL_SPEED));
        let mut rows = Vec::with_capacity(ROWS);
        for i in 0..ROWS {
            let speed = i as f64 * ROW_STEP;
            rows.push(whole.with_grip(share(speed)).row(speed));
        }
        let parts = &car.powertrain;
        let shift_speeds = parts.shift_speeds();
        let mut gears = Vec::with_capacity(parts.gear_ratios.len());
        for i in 0..parts.gear_ratios.len() {
            let up = if i < shift_speeds.len() { shift_speeds[i] } else { parts.speed_limit };
            gears.push(whole.gear(parts, parts.gear_ratios[i] * parts.final_ratio, up));
        }
        let (front, rear) = (&car.chassis.front, &car.chassis.rear);
        Limits {
            length: car.body.nose - car.body.tail,
            width: car.body.width,
            mass: whole.mass,
            yaw_inertia: car.chassis.inertia.z
                + 2.0 * front.unsprung_mass * (front.position * front.position + 0.25 * front.track * front.track)
                + 2.0 * rear.unsprung_mass * (rear.position * rear.position + 0.25 * rear.track * rear.track),
            rows,
            brake_left: usual.left_in_turn(-1.0),
            push_left: usual.left_in_turn(1.0),
            gears,
            shift_time: parts.shift_time,
            brake_force: parts.brake_torque / whole.rear.radius,
            front_grip: friction(&usual.front.tyre, usual.front.tyre.grip_left, 0.5 * whole.front.load),
        }
    }

    /// Between two rows it blends them, and it ends at the ends.
    pub fn at(&self, speed: f64) -> Row {
        let (low, share) = spot(speed);
        let (a, b) = (&self.rows[low], &self.rows[low + 1]);
        let mix = |x: f64, y: f64| math::blend(x, y, share);
        Row {
            turn: mix(a.turn, b.turn),
            brake: mix(a.brake, b.brake),
            push: mix(a.push, b.push),
            resistance: mix(a.resistance, b.resistance),
            downforce: mix(a.downforce, b.downforce),
        }
    }

    /// How much a surface that isn't level lets the tyres hold, by what they hold on a level one.
    pub(super) fn pressed(&self, slope: &Slope, bend: f64, speed: f64) -> f64 {
        let (_, pressing) = slope.turned(bend, speed);
        let own = self.at(speed).downforce * GRAVITY;
        (pressing + own) / (GRAVITY + own)
    }

    /// What the tyres hold to the side in m/s^2 in this bend at this speed.
    pub(super) fn turn_on(&self, slope: &Slope, bend: f64, speed: f64) -> f64 {
        self.at(speed).turn * self.pressed(slope, bend, speed)
    }

    /// What a turn leaves of the brakes and of the push, if it takes the share `used` of `turn`.
    pub fn left_in_turn(&self, used: f64) -> (f64, f64) {
        let at = clamp(used.abs(), 0.0, 1.0) * SHARES as f64;
        let low = (at as usize).min(SHARES - 1);
        let mix = |table: &[f64]| math::blend(table[low], table[low + 1], at - low as f64);
        (mix(&self.brake_left), mix(&self.push_left))
    }

    /// From 0: the lowest gear that needn't be shifted up at this speed.
    pub fn gear_at(&self, speed: f64) -> usize {
        for i in 0..self.gears.len() {
            if speed < self.gears[i].up_speed {
                return i;
            }
        }
        self.gears.len().max(1) - 1
    }

    /// The gear for this speed after `gear`, both from 0 on. It shifts down later than up, so that the speed that a shift
    /// up costs doesn't bring the old gear back.
    pub fn next_gear(&self, gear: usize, speed: f64) -> usize {
        let last = self.gears.len().max(1) - 1;
        let mut gear = gear.min(last);
        while gear < last && speed >= self.gears[gear].up_speed {
            gear += 1;
        }
        while gear > 0 && speed < SHIFT_DOWN * self.gears[gear - 1].up_speed {
            gear -= 1;
        }
        gear
    }

    /// The force in N of the driven wheels at full throttle and with none, in this gear from 0 on.
    pub fn forces(&self, gear: usize, speed: f64) -> (f64, f64) {
        if gear >= self.gears.len() {
            return (0.0, 0.0);
        }
        let (low, share) = spot(speed);
        let gear = &self.gears[gear];
        (math::blend(gear.open[low], gear.open[low + 1], share), math::blend(gear.closed[low], gear.closed[low + 1], share))
    }
}

/// The row below a speed, and how far it is on the way to the next one.
fn spot(speed: f64) -> (usize, f64) {
    let at = clamp(speed / ROW_STEP, 0.0, (ROWS - 1) as f64);
    let low = (at as usize).min(ROWS - 2);
    (low, at - low as f64)
}

/// Peak friction, which falls with the load.
fn friction(tyre: &MagicFormula, grip: f64, load: f64) -> f64 {
    let excess = divide_or(load, tyre.nominal_load, 1.0) - 1.0;
    grip * clamp(1.0 - tyre.load_sensitivity * excess, 0.2, 2.0)
}

#[derive(Clone, Copy)]
struct Axle {
    tyre: MagicFormula,
    /// Of both wheels at rest in N.
    load: f64,
    downforce: f64,
    radius: f64,
    track: f64,
    /// What the body's lean takes from one wheel to the other, in N for each m/s^2.
    shifted: f64,
}

impl Axle {
    /// How much of its grip the axle uses, 1 being all, with this load on both wheels and these forces along the car and
    /// to the side, all in N. `acceleration` is the car's to the side. The brakes pull at both wheels alike, so then it
    /// is the wheel with less load that counts, which locks first. The differential lets the other one push more.
    fn used(&self, load: f64, acceleration: f64, braked: f64, pushed: f64, across: f64) -> f64 {
        let half = (0.5 * load).max(1.0);
        let moved = (self.shifted * acceleration).min(half);
        let forward = |load: f64| friction(&self.tyre, self.tyre.grip_forward, load) * load;
        let left = |load: f64| friction(&self.tyre, self.tyre.grip_left, load) * load;
        let (outer, inner) = (half + moved, half - moved);
        let along = divide_or(0.5 * braked, forward(inner), 10.0 * braked.min(1.0))
            + pushed / (forward(outer) + forward(inner));
        let aside = across / (left(outer) + left(inner));
        (along * along + aside * aside).sqrt()
    }
}

/// The car as a point with loads on its axles.
#[derive(Clone, Copy)]
struct Whole {
    /// Whether the engine turns the front wheels, and not the rear ones.
    is_front_driven: bool,
    mass: f64,
    height: f64,
    wheelbase: f64,
    front: Axle,
    rear: Axle,
    drag: f64,
    brake_bias: f64,
    brake_torque: f64,
    /// How much the differential turns the car back with, as a force on each axle in N: at rest, and by the driven tyres' push.
    locking: f64,
    locking_by_push: f64,
    /// The same for each N by which one driven wheel pushes more than the other.
    lever: f64,
    /// Of all wheels, as mass.
    turning_mass: f64,
}

impl Whole {
    /// Its tyres with this share of their grip.
    fn with_grip(&self, share: f64) -> Whole {
        let mut whole = *self;
        whole.front.tyre = whole.front.tyre.with_grip(share, 0.0);
        whole.rear.tyre = whole.rear.tyre.with_grip(share, 0.0);
        whole
    }

    fn of(car: &Car) -> Whole {
        let chassis = &car.chassis;
        let (front, rear) = (&chassis.front, &chassis.rear);
        let wheelbase = (front.position - rear.position).max(0.1);
        let body = chassis.sprung_mass;
        let (body_front, body_rear) = (body * -rear.position / wheelbase, body * front.position / wheelbase);
        let (load_front, load_rear) = chassis::loads_at_rest(chassis);
        let wheels = 2.0 * (front.unsprung_mass + rear.unsprung_mass);
        let mass = body + wheels;
        let height = (body * chassis.mass_height
            + 2.0 * front.unsprung_mass * front.tyre_radius
            + 2.0 * rear.unsprung_mass * rear.tyre_radius)
            / mass;

        // The springs and bars resist the body's lean about the line through the roll centres.
        let stiffness = |axle: &chassis::AxleParams| (0.5 * axle.spring + axle.anti_roll) * axle.track * axle.track;
        let (stiff_front, stiff_rear) = (stiffness(front), stiffness(rear));
        let axis = (front.roll_centre * -rear.position + rear.roll_centre * front.position) / wheelbase;
        let arm = chassis.mass_height - axis;
        let leaning = body * arm / (stiff_front + stiff_rear - body * GRAVITY * arm).max(1.0);
        let axle = |params: &chassis::AxleParams, tyre: &MagicFormula, one: f64, body: f64, stiff: f64, lift: f64| {
            let radius = params.tyre_radius - one / params.tyre_stiffness / 3.0;
            let moment = stiff * leaning + body * params.roll_centre + 2.0 * params.unsprung_mass * radius;
            Axle { tyre: *tyre, load: 2.0 * one, downforce: lift, radius, track: params.track, shifted: moment / params.track }
        };
        let front_axle = axle(front, &car.front_tyre, load_front, body_front, stiff_front, chassis.downforce_front);
        let rear_axle = axle(rear, &car.rear_tyre, load_rear, body_rear, stiff_rear, chassis.downforce_rear);
        let parts = &car.powertrain;
        let (driven, driven_track) =
            if parts.is_front_driven { (&front_axle, front.track) } else { (&rear_axle, rear.track) };
        let locking_lever = 0.5 * driven_track / wheelbase;
        Whole {
            is_front_driven: parts.is_front_driven,
            locking: parts.differential_preload / driven.radius * locking_lever,
            locking_by_push: parts.differential_ramp / parts.efficiency * locking_lever,
            lever: locking_lever,
            mass,
            height,
            wheelbase,
            turning_mass: 4.0 * parts.wheel_inertia / (rear_axle.radius * rear_axle.radius),
            front: front_axle,
            rear: rear_axle,
            drag: chassis.drag,
            brake_bias: parts.brake_bias,
            brake_torque: parts.brake_torque,
        }
    }

    fn row(&self, speed: f64) -> Row {
        let pressure = speed * speed;
        let rolling = self.front.tyre.rolling_resistance * self.front.load
            + self.rear.tyre.rolling_resistance * self.rear.load;
        Row {
            turn: self.turn(speed),
            brake: self.brake(speed),
            push: self.push(speed),
            resistance: (self.drag * pressure + rolling) / self.mass,
            downforce: (self.front.downforce + self.rear.downforce) * pressure / (self.mass * GRAVITY),
        }
    }

    /// How much of its grip the axle uses that uses more, with these accelerations to the side and along the car in m/s^2.
    /// The brakes work on all wheels and the engine on the driven ones. Whatever slows the car presses its front down and
    /// lifts its rear, and the differential holds against the turn.
    fn used(&self, speed: f64, sideways: f64, forwards: f64) -> f64 {
        let pressure = speed * speed;
        let force = self.mass * forwards;
        let moved = force * self.height / self.wheelbase;
        let front_load = self.front.load + self.front.downforce * pressure - moved;
        let rear_load = self.rear.load + self.rear.downforce * pressure + moved;
        let (front_side, rear_side) = (self.front.load / GRAVITY * sideways, self.rear.load / GRAVITY * sideways);
        let (sin, cos) = elementary::sin_cos(FRONT_SLIP);
        // Only what the engine pushes with loads the differential fully.
        let push = if force < 0.0 {
            0.0
        } else if self.is_front_driven {
            // The front wheels pull it the way that they point, which is into the bend.
            force + front_side * sin
        } else {
            force + front_side * sin + self.mass * sideways * NOSE_IN
        };
        let is_turning = if sideways > 0.0 { 1.0 } else { 0.0 };
        let locking = is_turning
            * if self.is_front_driven { self.pulled(front_load, sideways, push) } else { self.locking + self.locking_by_push * push };
        let braked = (-force).max(0.0);
        // The outer front wheel's force points back more than the inner one's, which also holds against the turn.
        let back = 2.0 * self.front.shifted * sideways * self.front.tyre.grip_left * sin;
        let held = locking + back * 0.5 * self.front.track / self.wheelbase;
        let (pull, push) = if self.is_front_driven { (push, 0.0) } else { (0.0, push) };
        let front = self.front.used(front_load, sideways, braked * self.brake_bias, pull, (front_side + held - pull * sin).max(0.0) / cos);
        let braked = braked * (1.0 - self.brake_bias);
        front.max(self.rear.used(rear_load, sideways, braked, push, (rear_side - held).max(0.0)))
    }

    /// What driven front wheels turn the car back with, or below 0 into the bend. As they roll, the differential holds the
    /// outer one back. Under power the inner one, with its smaller load, begins to spin, and what it can't push goes to
    /// the outer one, as far as the differential locks.
    fn pulled(&self, load: f64, sideways: f64, push: f64) -> f64 {
        let half = (0.5 * load).max(1.0);
        let moved = (self.front.shifted * sideways).min(half);
        let outer_more = push * moved / half * self.lever;
        (self.locking - outer_more).max(-self.locking - self.locking_by_push * push)
    }

    /// The greatest number up to 2 g for which `used` stays below 1.
    fn most(used: impl Fn(f64) -> f64) -> f64 {
        let (mut low, mut high) = (0.0, 2.0 * GRAVITY);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if used(middle) <= 1.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    }

    fn turn(&self, speed: f64) -> f64 {
        Whole::most(|sideways| self.used(speed, sideways, 0.0))
    }

    fn push(&self, speed: f64) -> f64 {
        Whole::most(|forwards| self.used(speed, 0.0, forwards))
    }

    fn brake(&self, speed: f64) -> f64 {
        let by_tyres = Whole::most(|slowing| self.used(speed, 0.0, -slowing));
        by_tyres.min(self.brake_torque / self.rear.radius / self.mass)
    }

    /// The most acceleration in even steps of the share of the turning grip, by what it is straight ahead. `side` is 1
    /// for the throttle and -1 for the brakes.
    fn left_in_turn(&self, side: f64) -> Vec<f64> {
        let speed = USUAL_SPEED;
        let turn = self.turn(speed);
        let straight = Whole::most(|along| self.used(speed, 0.0, side * along));
        let mut left = Vec::with_capacity(SHARES + 1);
        for i in 0..SHARES + 1 {
            let sideways = turn * i as f64 / SHARES as f64;
            left.push(divide_or(Whole::most(|along| self.used(speed, sideways, side * along)), straight, 0.0));
        }
        left
    }

    /// `ratio` is the engine's speed by that of the wheels, and `up` the engine's speed at which to shift up.
    fn gear(&self, parts: &PowertrainParams, ratio: f64, up: f64) -> Gear {
        let radius = if self.is_front_driven { self.front.radius } else { self.rear.radius };
        let lever = ratio / radius;
        let (mut open, mut closed) = (Vec::with_capacity(ROWS), Vec::with_capacity(ROWS));
        for i in 0..ROWS {
            // The clutch slips below about twice the idling speed.
            let engine = (i as f64 * ROW_STEP * lever).max(2.0 * parts.idle_speed);
            open.push(if engine > parts.speed_limit { 0.0 } else { parts.torque.at(engine) * lever * parts.efficiency });
            closed.push(-parts.engine_braking.at(engine) * lever);
        }
        Gear {
            up_speed: up / lever,
            open,
            closed,
            mass: self.mass + self.turning_mass + parts.engine_inertia * lever * lever * parts.efficiency,
        }
    }
}

/// How the ground lies along the line, as accelerations in m/s^2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slope {
    /// Gravity's pull along the line, negative uphill.
    pub along: f64,
    /// The sine and the cosine of the angle by which the surface leans to the right, seen along the line.
    pub sin: f64,
    pub cos: f64,
    /// Of the height by the distance, twice: positive in a dip, in 1/m.
    pub dip: f64,
}

impl Slope {
    /// Along the unit vector `forward`, on a surface whose direction to the left is `left`.
    pub(super) fn of(forward: Vec3, left: Vec3, dip: f64) -> Slope {
        let sin = clamp(left.z, -0.9, 0.9);
        Slope { along: -GRAVITY * forward.z, sin, cos: (1.0 - sin * sin).sqrt(), dip }
    }

    /// What the tyres have to give to the left for this bend, and what presses the car onto the road, both in m/s^2.
    pub(super) fn turned(&self, bend: f64, speed: f64) -> (f64, f64) {
        let sideways = bend * speed * speed;
        let pressing = GRAVITY * self.cos - sideways * self.sin + self.dip * speed * speed;
        (sideways * self.cos + GRAVITY * self.sin, pressing.max(0.1 * GRAVITY))
    }
}
