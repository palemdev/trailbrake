//! What the car should do, worked out from its data by hand calculations that share no code with the
//! simulation. They treat the car as a point with quasi-static wheel loads.

use s2_chassis::AxleParams;
use s2_math::clamp;
use s2_sim::{Car, DT};
use s2_tyre::MagicFormula;

pub const GRAVITY: f64 = 9.81;
pub const KMH: f64 = 1.0 / 3.6;
/// The test driver shifts up at this share of the speed where the fuel is cut.
pub const SHIFT_POINT: f64 = 0.97;

pub struct Estimate<'a> {
    car: &'a Car,
    pub mass: f64,
    pub wheelbase: f64,
    /// Of the whole car's centre of mass.
    pub mass_height: f64,
    /// Static loads of both wheels of an axle.
    pub front_load: f64,
    pub rear_load: f64,
    /// Of the loaded tyres at rest.
    pub front_radius: f64,
    pub rear_radius: f64,
    /// Slip ratio where the tyre pushes hardest.
    pub front_slip: f64,
    pub rear_slip: f64,
}

pub struct Launch {
    pub seconds: f64,
    pub shifts: u32,
}

impl<'a> Estimate<'a> {
    pub fn of(car: &'a Car) -> Estimate<'a> {
        let chassis = &car.chassis;
        let (front, rear) = (&chassis.front, &chassis.rear);
        let wheelbase = front.position - rear.position;
        let front_wheels = 2.0 * front.unsprung_mass;
        let rear_wheels = 2.0 * rear.unsprung_mass;
        let mass = chassis.sprung_mass + front_wheels + rear_wheels;
        let moment = chassis.sprung_mass * chassis.mass_height
            + front_wheels * front.tyre_radius
            + rear_wheels * rear.tyre_radius;
        let front_load = (chassis.sprung_mass * -rear.position / wheelbase + front_wheels) * GRAVITY;
        let rear_load = (chassis.sprung_mass * front.position / wheelbase + rear_wheels) * GRAVITY;
        Estimate {
            car,
            mass,
            wheelbase,
            mass_height: moment / mass,
            front_load,
            rear_load,
            front_radius: front.tyre_radius - 0.5 * front_load / front.tyre_stiffness,
            rear_radius: rear.tyre_radius - 0.5 * rear_load / rear.tyre_stiffness,
            front_slip: peak_slip(&car.front_tyre),
            rear_slip: peak_slip(&car.rear_tyre),
        }
    }

    pub fn weight(&self) -> f64 {
        self.mass * GRAVITY
    }

    /// Engine speed over wheel speed. The gear is held to those that the car has.
    pub fn ratio(&self, gear: usize) -> f64 {
        let ratios = &self.car.powertrain.gear_ratios;
        if gear == 0 || ratios.is_empty() {
            return 0.0;
        }
        ratios[gear.min(ratios.len()) - 1] * self.car.powertrain.final_ratio
    }

    fn air_and_rolling(&self, speed: f64) -> f64 {
        let rolling = self.car.front_tyre.rolling_resistance * self.front_load
            + self.car.rear_tyre.rolling_resistance * self.rear_load;
        self.car.chassis.drag * speed * speed + rolling
    }

    /// The most that the rear tyres can push, once the load that this moves to them has settled.
    fn traction(&self, speed: f64) -> f64 {
        let at_rest = self.rear_load + self.car.chassis.downforce_rear * speed * speed;
        let mut force = 0.0;
        for _ in 0..30 {
            force = most_forward(&self.car.rear_tyre, at_rest + force * self.mass_height / self.wheelbase);
        }
        force
    }

    /// From rest to `target` in m/s at full throttle, but for what the driver takes back to keep the
    /// rear tyres at their peak. At the start the engine first revs up to twice its idling speed, and the
    /// clutch slips until the gearbox has caught up with that. The factor is a guess at an automatic
    /// clutch. After a shift it passes on its capacity until the flywheel has lost its surplus speed.
    pub fn launch(&self, target: f64) -> Launch {
        let parts = &self.car.powertrain;
        let radius = self.rear_radius;
        let wheel = parts.wheel_inertia / (radius * radius);
        let start_speed = 2.0 * parts.idle_speed;
        let start_torque = parts.torque.at(start_speed);
        let revving_up = parts.engine_inertia * (start_speed - parts.idle_speed) / start_torque.max(1.0);
        let mut launch = Launch { seconds: revving_up, shifts: 0 };
        let (mut speed, mut gear, mut slip, mut engine) = (0.0, 1, 0.0, 0.0);
        while speed < target && launch.seconds < 60.0 {
            let ratio = self.ratio(gear);
            // The car's force for each N m at the clutch.
            let lever = ratio * parts.efficiency / radius;
            let gearbox = speed * (1.0 + slip) / radius * ratio;
            let has_surplus = engine > gearbox;
            let (torque, flywheel) = if has_surplus {
                (parts.clutch_capacity, 0.0)
            } else if gearbox < start_speed {
                (start_torque, 0.0)
            } else {
                (parts.torque.at(gearbox), parts.engine_inertia * lever * ratio / radius)
            };
            let resistance = self.air_and_rolling(speed);
            let grip = self.traction(speed);
            let by_engine = (torque * lever - resistance) / (self.mass + 4.0 * wheel + flywheel);
            let by_grip = (grip - resistance) / (self.mass + 2.0 * wheel);
            let acceleration = by_engine.min(by_grip);
            let force = (self.mass + 2.0 * wheel) * acceleration + resistance;
            // The tyre's curve is close to an ellipse up to its peak.
            let share = clamp(force / grip, 0.0, 1.0);
            slip = self.rear_slip * (1.0 - (1.0 - share * share).max(0.0).sqrt());
            if has_surplus {
                engine += (parts.torque.at(engine) - force / lever) / parts.engine_inertia * DT;
            }
            speed += acceleration * DT;
            launch.seconds += DT;

            if gearbox >= SHIFT_POINT * parts.speed_limit && gear < parts.gear_ratios.len() {
                engine = gearbox - parts.engine_braking.at(gearbox) / parts.engine_inertia * parts.shift_time;
                speed -= self.air_and_rolling(speed) / self.mass * parts.shift_time;
                launch.seconds += parts.shift_time;
                launch.shifts += 1;
                gear += 1;
            }
        }
        launch
    }

    /// The distance from `speed` to rest in neutral, with the pedal where the first axle is about to lock.
    pub fn braking_distance(&self, speed: f64) -> f64 {
        let (mut left, mut distance) = (speed, 0.0);
        while left > 0.0 && distance < 1000.0 {
            distance += left * DT;
            left -= self.deceleration(left).max(0.1) * DT;
        }
        distance
    }

    fn deceleration(&self, speed: f64) -> f64 {
        let (chassis, parts) = (&self.car.chassis, &self.car.powertrain);
        let (front_radius, rear_radius) = (self.front_radius, self.rear_radius);
        let pressure = speed * speed;
        let mut force = 0.0;
        for _ in 0..30 {
            // The wheels' own spin has to be braked too.
            let slowing = force / self.mass;
            let front_spin = 2.0 * parts.wheel_inertia * slowing / front_radius;
            let rear_spin = 2.0 * parts.wheel_inertia * slowing / rear_radius;
            let moved = force * self.mass_height / self.wheelbase;
            let front_load = self.front_load + moved + chassis.downforce_front * pressure;
            let rear_load = self.rear_load - moved + chassis.downforce_rear * pressure;
            let front = most_forward(&self.car.front_tyre, front_load);
            let rear = most_forward(&self.car.rear_tyre, rear_load);
            let torque = parts
                .brake_torque
                .min((front * front_radius + front_spin) / parts.brake_bias.max(0.01))
                .min((rear * rear_radius + rear_spin) / (1.0 - parts.brake_bias).max(0.01));
            let new = (torque * parts.brake_bias - front_spin) / front_radius
                + (torque * (1.0 - parts.brake_bias) - rear_spin) / rear_radius;
            force = 0.5 * (force + new);
        }
        (force + chassis.drag * pressure) / self.mass
    }

    /// Lateral acceleration of a linear bicycle model at a small road-wheel angle, both positive to the left.
    ///
    /// An axle needs a slip angle of `a / g / stiffness`, less what its camber gives, since stiffness goes
    /// by load. Roll changes camber and toe. The tyres' trail and the locking differential turn the car
    /// back, and the axles need more force at the front and less at the rear against that.
    pub fn lateral_acceleration(&self, speed: f64, angle: f64) -> f64 {
        let chassis = &self.car.chassis;
        let (front, rear) = (&chassis.front, &chassis.rear);
        let axis = front.roll_centre + (rear.roll_centre - front.roll_centre) * front.position / self.wheelbase;
        let arm = chassis.sprung_mass * (chassis.mass_height - axis);
        let stiffness = roll_stiffness(front) + roll_stiffness(rear) - arm * GRAVITY;
        let mut acceleration = 0.0;
        for _ in 0..50 {
            let roll = arm * acceleration / stiffness;
            let moved = acceleration * self.mass_height / GRAVITY;
            let front_angle = slip_angle(front, &self.car.front_tyre, acceleration, roll, moved);
            let rear_angle = slip_angle(rear, &self.car.rear_tyre, acceleration, roll, moved);
            let couple = self.turning_back(speed, acceleration) / self.wheelbase;
            let front_more = couple / (self.car.front_tyre.stiffness_left * self.front_load);
            let rear_less = couple / (self.car.rear_tyre.stiffness_left * self.rear_load);
            let turning = angle - (front_angle + front_more) + (rear_angle - rear_less);
            acceleration = 0.5 * (acceleration + turning * speed * speed / self.wheelbase);
        }
        acceleration
    }

    /// The moment in N m against the turn. An axle that turns as one drives its inner wheel and brakes its
    /// outer one, which has the longer path and, with more load on it, the smaller radius. The
    /// differential lets go at its locking torque.
    fn turning_back(&self, speed: f64, acceleration: f64) -> f64 {
        let (parts, track) = (&self.car.powertrain, self.car.chassis.rear.track);
        let trail = (self.car.front_tyre.trail * self.front_load + self.car.rear_tyre.trail * self.rear_load)
            * acceleration
            / GRAVITY;
        let drive_torque = self.air_and_rolling(speed) * self.rear_radius;
        let locking = parts.differential_preload + parts.differential_ramp * drive_torque;
        let moved = self.rear_load * acceleration / GRAVITY * self.mass_height / track;
        let shorter = 2.0 * moved / self.car.chassis.rear.tyre_stiffness / self.rear_radius;
        let slip_difference = track * acceleration / (speed * speed).max(1.0) + shorter;
        let locked = 0.5 * self.rear_load * self.car.rear_tyre.stiffness_forward * slip_difference;
        trail + locked.min(locking / self.rear_radius) * 0.5 * track
    }
}

/// How far the axle has to point past its path to the left, on top of the steering, for its share of
/// `acceleration`. `roll` lowers the right side, and `moved / (track / 2)` is the share of load that goes there.
fn slip_angle(axle: &AxleParams, tyre: &MagicFormula, acceleration: f64, roll: f64, moved: f64) -> f64 {
    let half = 0.5 * axle.track;
    let (right_travel, left_travel) = (roll * half, -roll * half);
    let right = 0.5 * (1.0 + moved / half);
    let left = 1.0 - right;
    let toe = right * axle.toe.at(right_travel) - left * axle.toe.at(left_travel);
    // Positive if the top leans to the left.
    let lean = left * axle.camber.at(left_travel) - right * axle.camber.at(right_travel) - roll;
    (acceleration / GRAVITY - tyre.camber_thrust * lean) / tyre.stiffness_left - toe
}

/// In N m per radian. The bar's rate is a force at each wheel by the difference of their travels.
fn roll_stiffness(axle: &AxleParams) -> f64 {
    (0.5 * axle.spring + axle.anti_roll) * axle.track * axle.track
}

/// The peak force of an axle's two tyres that share `load`.
fn most_forward(tyre: &MagicFormula, load: f64) -> f64 {
    let load = load.max(0.0);
    let excess = 0.5 * load / tyre.nominal_load - 1.0;
    tyre.grip_forward * (1.0 - tyre.load_sensitivity * excess) * load
}

/// Where the Magic Formula `sin(C atan(B x - E (B x - atan(B x))))` is greatest.
fn peak_slip(tyre: &MagicFormula) -> f64 {
    let steepness = tyre.stiffness_forward / (tyre.shape_forward * tyre.grip_forward);
    let wanted = std::f64::consts::FRAC_PI_2 / tyre.shape_forward;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..50 {
        let slip = 0.5 * (low + high);
        let x = steepness * slip;
        if (x - tyre.curvature_forward * (x - x.atan())).atan() < wanted {
            low = slip;
        } else {
            high = slip;
        }
    }
    low
}
